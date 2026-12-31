// SPDX-License-Identifier: AGPL-3.0-or-later
//! Radiology: the examination list, ordering during an examination, the
//! modality worklist, performing, the radiologist's report and addenda.
//!
//! An order moves ordered → performed → reported. Its number is also the
//! DICOM accession number, so the modality, the PACS and Rosela speak of
//! the same study. A released report is never changed; an addendum with a
//! reason replaces it and is sent to SATUSEHAT again as corrected.

use super::{audit, audit_for, group_by_id, lookup, validate};
use crate::dto::{
    CancelOrderInput, Exposure, PerformInput, RadiologyExam, RadiologyExamInput, RadiologyOrder,
    RadiologyOrderInput, RadiologyQuery, RadiologyReport, RadiologySettings, ReportInput,
};
use crate::state::Tx;
use crate::usecase::clinical::visit_for_change;
use crate::usecase::visits::age_on;
use crate::{App, AppError, AppResult, RequestMeta};
use rosela_auth::authz::Principal;
use rosela_db::repo::core;
use rosela_db::repo::radiology::{self as repo, ExamRow, ExposureRow, OrderRow, ReportRow};
use rosela_domain::facility::validate_code;
use rosela_domain::ids::FacilityId;
use rosela_domain::lab::{Priority, order_number};
use rosela_domain::patient::Sex;
use rosela_domain::permission::codes;
use rosela_domain::radiology::{DoseUnit, Modality, RadiologyStatus, has_placeholder, viewer_link};
use rust_decimal::Decimal;
use std::collections::HashSet;
use uuid::Uuid;

fn exam_dto(e: ExamRow) -> RadiologyExam {
    RadiologyExam {
        id: e.id,
        code: e.code,
        name: e.name,
        modality: Modality::parse(&e.modality).unwrap_or(Modality::Ot),
        body_part: e.body_part,
        loinc_code: e.loinc_code,
        tariff_id: e.tariff_id,
        is_active: e.is_active,
    }
}

fn fill_exam(row: &mut ExamRow, input: &RadiologyExamInput) -> AppResult<()> {
    row.name = validate::required("name", &input.name, 200)?;
    row.modality = input.modality.as_str().into();
    row.body_part = validate::optional("body_part", input.body_part.as_deref(), 80)?;
    row.loinc_code = validate::optional("loinc_code", input.loinc_code.as_deref(), 20)?;
    row.tariff_id = input.tariff_id;
    row.is_active = input.is_active;
    Ok(())
}

pub async fn list_exams(
    app: &App,
    p: &Principal,
    facility: Uuid,
    all: bool,
) -> AppResult<Vec<RadiologyExam>> {
    if !p.can(FacilityId(facility), codes::RAD_ORDER_CREATE) {
        p.require(FacilityId(facility), codes::RAD_ORDER_READ)?;
    }
    let mut tx = app.facility_tx(facility).await?;
    Ok(repo::list_exams(&mut tx, facility, !all)
        .await?
        .into_iter()
        .map(exam_dto)
        .collect())
}

pub async fn create_exam(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    input: &RadiologyExamInput,
) -> AppResult<RadiologyExam> {
    p.require(FacilityId(facility), codes::RAD_EXAM_MANAGE)?;
    let code = validate::required("code", &input.code, 32)?.to_uppercase();
    validate_code("code", &code)?;
    let mut row = ExamRow {
        id: Uuid::now_v7(),
        facility_id: facility,
        code,
        name: String::new(),
        modality: String::new(),
        body_part: None,
        loinc_code: None,
        tariff_id: None,
        is_active: true,
    };
    fill_exam(&mut row, input)?;
    let mut tx = app.facility_tx(facility).await?;
    lookup::check_tariff(&mut tx, facility, row.tariff_id).await?;
    repo::insert_exam(&mut tx, &row).await?;
    let r = audit_for(
        meta,
        p,
        facility,
        "radiology.exam.create",
        "radiology_exam",
        row.id,
    );
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    tx.commit().await?;
    Ok(exam_dto(row))
}

pub async fn update_exam(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
    input: &RadiologyExamInput,
) -> AppResult<RadiologyExam> {
    p.require(FacilityId(facility), codes::RAD_EXAM_MANAGE)?;
    let mut tx = app.facility_tx(facility).await?;
    let mut row = repo::get_exam(&mut tx, facility, id)
        .await?
        .ok_or(AppError::NotFound("radiology.exam_not_found"))?;
    fill_exam(&mut row, input)?;
    lookup::check_tariff(&mut tx, facility, row.tariff_id).await?;
    repo::update_exam(&mut tx, &row).await?;
    let r = audit_for(
        meta,
        p,
        facility,
        "radiology.exam.update",
        "radiology_exam",
        id,
    );
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    tx.commit().await?;
    Ok(exam_dto(row))
}

pub async fn settings(app: &App, p: &Principal, facility: Uuid) -> AppResult<RadiologySettings> {
    p.require(FacilityId(facility), codes::RAD_ORDER_READ)?;
    let mut tx = app.facility_tx(facility).await?;
    Ok(RadiologySettings {
        viewer_url: repo::viewer_url(&mut tx, facility).await?,
    })
}

pub async fn save_settings(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    input: &RadiologySettings,
) -> AppResult<RadiologySettings> {
    p.require(FacilityId(facility), codes::RAD_EXAM_MANAGE)?;
    let url = validate::optional("viewer_url", input.viewer_url.as_deref(), 500)?;
    if let Some(u) = &url {
        // PACS viewers often sit on the hospital network over plain HTTP.
        let ok = (u.starts_with("https://") || u.starts_with("http://"))
            && !u
                .chars()
                .any(|c| c.is_whitespace() || matches!(c, '"' | '\'' | '<' | '>' | '\\'));
        if !ok || !has_placeholder(u) {
            return Err(AppError::invalid(
                "viewer_url",
                "radiology.viewer_url_invalid",
            ));
        }
    }
    let mut tx = app.facility_tx(facility).await?;
    repo::set_viewer_url(&mut tx, facility, url.as_deref(), p.user_id.0).await?;
    let r = audit(
        meta,
        Some(p.user_id.0),
        Some(facility),
        "radiology.setting.update",
        "facility",
    );
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    tx.commit().await?;
    Ok(RadiologySettings { viewer_url: url })
}

// ----- orders ---------------------------------------------------------------------

fn report_dto(r: ReportRow) -> RadiologyReport {
    RadiologyReport {
        findings: r.findings,
        impression: r.impression,
        reporter_name: r.reporter_name,
        reported_at: r.reported_at,
        addendum_reason: r.addendum_reason,
    }
}

/// Orders with their reports and viewer links.
async fn build(tx: &mut Tx, facility: Uuid, rows: Vec<OrderRow>) -> AppResult<Vec<RadiologyOrder>> {
    let viewer = repo::viewer_url(tx, facility).await?;
    let ids: Vec<Uuid> = rows.iter().map(|o| o.id).collect();
    let mut reports = group_by_id(repo::reports_of(tx, facility, &ids).await?, |r| r.order_id);
    Ok(rows
        .into_iter()
        .map(|o| {
            let reports = reports.remove(&o.id).unwrap_or_default();
            order_dto(o, reports, viewer.as_deref())
        })
        .collect())
}

fn order_dto(o: OrderRow, reports: Vec<ReportRow>, viewer: Option<&str>) -> RadiologyOrder {
    let mut reports = reports.into_iter().map(report_dto);
    let report = reports.next();
    RadiologyOrder {
        id: o.id,
        exposure: (o.tube_voltage.is_some()
            || o.tube_charge.is_some()
            || o.exposures.is_some()
            || o.dose.is_some())
        .then(|| Exposure {
            tube_voltage: o.tube_voltage,
            tube_charge: o.tube_charge,
            exposures: o.exposures,
            dose: o.dose,
            dose_unit: o.dose_unit.as_deref().and_then(DoseUnit::parse),
        }),
        viewer_link: viewer
            .filter(|_| o.status == "performed" || o.status == "reported")
            .map(|t| viewer_link(t, &o.number, o.study_instance_uid.as_deref())),
        number: o.number,
        visit_id: o.visit_id,
        patient_id: o.patient_id,
        mrn: o.mrn,
        patient_name: o.patient_name,
        sex: Sex::parse(&o.sex).unwrap_or(Sex::Unknown),
        birth_date: o.birth_date,
        age_years: age_on(o.birth_date, o.visit_date),
        unit_name: o.unit_name,
        exam_name: o.exam_name,
        modality: Modality::parse(&o.modality).unwrap_or(Modality::Ot),
        body_part: o.body_part,
        ordered_by_name: o.ordered_by_name,
        ordered_at: o.ordered_at,
        priority: Priority::parse(&o.priority).unwrap_or(Priority::Routine),
        clinical_note: o.clinical_note,
        status: RadiologyStatus::parse(&o.status).unwrap_or(RadiologyStatus::Ordered),
        performed_at: o.performed_at,
        performed_by_name: o.performed_by_name,
        study_instance_uid: o.study_instance_uid,
        performed_note: o.performed_note,
        cancelled_reason: o.cancelled_reason,
        report,
        earlier_reports: reports.collect(),
    }
}

async fn load(tx: &mut Tx, facility: Uuid, id: Uuid) -> AppResult<RadiologyOrder> {
    let rows = repo::orders(tx, facility, None, None, Some(id), None).await?;
    build(tx, facility, rows)
        .await?
        .pop()
        .ok_or(AppError::NotFound("radiology.order_not_found"))
}

fn order_audit(
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    action: &str,
    id: Uuid,
) -> rosela_audit::AuditRecord {
    audit_for(meta, p, facility, action, "radiology_order", id)
}

/// Orders examinations for a visit; one order, and one accession number,
/// per examination.
pub async fn order(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    visit_id: Uuid,
    input: &RadiologyOrderInput,
) -> AppResult<Vec<RadiologyOrder>> {
    p.require(FacilityId(facility), codes::RAD_ORDER_CREATE)?;
    if input.exam_ids.is_empty() || input.exam_ids.len() > 10 {
        return Err(AppError::invalid("exam_ids", "radiology.exams_required"));
    }
    if input.exam_ids.iter().collect::<HashSet<_>>().len() != input.exam_ids.len() {
        return Err(AppError::invalid("exam_ids", "radiology.duplicate_exam"));
    }
    let note = validate::optional("clinical_note", input.clinical_note.as_deref(), 1000)?;
    let mut tx = app.facility_tx(facility).await?;
    let v = visit_for_change(&mut tx, facility, visit_id).await?;
    let year = core::facility_today(&mut tx, facility).await?.0.year();
    let mut ids = Vec::new();
    for exam_id in &input.exam_ids {
        let exam = repo::get_exam(&mut tx, facility, *exam_id)
            .await?
            .filter(|e| e.is_active)
            .ok_or(AppError::NotFound("radiology.exam_not_found"))?;
        let n = repo::next_number(&mut tx, facility, year).await?;
        let number = order_number("RAD", year, n);
        let id = Uuid::now_v7();
        repo::insert_order(
            &mut tx,
            id,
            facility,
            &number,
            v.id,
            v.patient_id,
            &exam,
            p.user_id.0,
            input.priority.as_str(),
            note.as_deref(),
        )
        .await?;
        let mut r = order_audit(meta, p, facility, "radiology.order.create", id);
        r.details = serde_json::json!({ "number": number, "visit_id": v.id });
        rosela_db::repo::audit::append(&mut tx, &r).await?;
        ids.push(id);
    }
    let mut out = Vec::new();
    for id in ids {
        out.push(load(&mut tx, facility, id).await?);
    }
    tx.commit().await?;
    app.events.billing_changed(facility, v.id).await;
    Ok(out)
}

/// Orders of a day, newest first; the modality worklist is the open ones.
pub async fn work_list(
    app: &App,
    p: &Principal,
    facility: Uuid,
    q: &RadiologyQuery,
) -> AppResult<Vec<RadiologyOrder>> {
    p.require(FacilityId(facility), codes::RAD_ORDER_READ)?;
    let mut tx = app.facility_tx(facility).await?;
    let day = lookup::day_or_today(&mut tx, facility, q.date).await?;
    let mut rows = repo::orders(
        &mut tx,
        facility,
        Some(day),
        None,
        None,
        q.status.map(|s| s.as_str()),
    )
    .await?;
    rows.retain(|o| q.modality.is_none_or(|m| m.as_str() == o.modality));
    build(&mut tx, facility, rows).await
}

/// The radiology orders of a visit. Reports show once released.
pub async fn of_visit(
    app: &App,
    p: &Principal,
    facility: Uuid,
    visit_id: Uuid,
) -> AppResult<Vec<RadiologyOrder>> {
    p.require(FacilityId(facility), codes::RAD_ORDER_READ)?;
    let mut tx = app.facility_tx(facility).await?;
    let rows = repo::orders(&mut tx, facility, None, Some(visit_id), None, None).await?;
    build(&mut tx, facility, rows).await
}

pub async fn get(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
) -> AppResult<RadiologyOrder> {
    p.require(FacilityId(facility), codes::RAD_ORDER_READ)?;
    let mut tx = app.facility_tx(facility).await?;
    let out = load(&mut tx, facility, id).await?;
    let r = order_audit(meta, p, facility, "radiology.order.read", id);
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    tx.commit().await?;
    Ok(out)
}

async fn locked(tx: &mut Tx, facility: Uuid, id: Uuid) -> AppResult<RadiologyStatus> {
    let s = repo::lock_status(tx, facility, id)
        .await?
        .ok_or(AppError::NotFound("radiology.order_not_found"))?;
    Ok(RadiologyStatus::parse(&s).unwrap_or(RadiologyStatus::Cancelled))
}

/// The radiographer took the images.
fn exposure_row(x: Option<&Exposure>) -> AppResult<ExposureRow<'static>> {
    let Some(x) = x else {
        return Ok(ExposureRow::default());
    };
    // The least value is the last decimal the database keeps.
    for (field, v, decimals, most) in [
        ("exposure.tube_voltage", x.tube_voltage, 1, 1000),
        ("exposure.tube_charge", x.tube_charge, 2, 100_000),
        (
            "exposure.exposures",
            x.exposures.map(Decimal::from),
            0,
            1000,
        ),
        ("exposure.dose", x.dose, 4, 10_000_000),
    ] {
        if v.is_some_and(|v| v < Decimal::new(1, decimals) || v > Decimal::from(most)) {
            return Err(AppError::invalid(field, "radiology.dose_range"));
        }
    }
    if x.dose.is_some() != x.dose_unit.is_some() {
        return Err(AppError::invalid(
            "exposure.dose_unit",
            "radiology.dose_unit",
        ));
    }
    Ok(ExposureRow {
        tube_voltage: x.tube_voltage,
        tube_charge: x.tube_charge,
        exposures: x.exposures,
        dose: x.dose,
        dose_unit: x.dose_unit.map(DoseUnit::as_str),
    })
}

pub async fn perform(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
    input: &PerformInput,
) -> AppResult<RadiologyOrder> {
    p.require(FacilityId(facility), codes::RAD_PERFORM)?;
    let uid = validate::optional(
        "study_instance_uid",
        input.study_instance_uid.as_deref(),
        64,
    )?;
    if let Some(u) = &uid
        && !u
            .split('.')
            .all(|part| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit()))
    {
        return Err(AppError::invalid(
            "study_instance_uid",
            "radiology.uid_invalid",
        ));
    }
    let note = validate::optional("note", input.note.as_deref(), 1000)?;
    let exposure = exposure_row(input.exposure.as_ref())?;
    let mut tx = app.facility_tx(facility).await?;
    if locked(&mut tx, facility, id).await? != RadiologyStatus::Ordered {
        return Err(AppError::Conflict("radiology.status_changed"));
    }
    repo::set_performed(
        &mut tx,
        facility,
        id,
        p.user_id.0,
        uid.as_deref(),
        note.as_deref(),
        &exposure,
    )
    .await?;
    let r = order_audit(meta, p, facility, "radiology.order.perform", id);
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    let out = load(&mut tx, facility, id).await?;
    tx.commit().await?;
    Ok(out)
}

/// Writes the report, or an addendum to a released one.
pub async fn report(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
    input: &ReportInput,
) -> AppResult<RadiologyOrder> {
    p.require(FacilityId(facility), codes::RAD_REPORT_WRITE)?;
    let findings = validate::required("findings", &input.findings, 8000)?;
    let impression = validate::required("impression", &input.impression, 2000)?;
    let reason = validate::optional("addendum_reason", input.addendum_reason.as_deref(), 500)?;
    let mut tx = app.facility_tx(facility).await?;
    let addendum = match locked(&mut tx, facility, id).await? {
        RadiologyStatus::Performed => false,
        RadiologyStatus::Reported => true,
        RadiologyStatus::Ordered => return Err(AppError::Conflict("radiology.not_performed")),
        RadiologyStatus::Cancelled => return Err(AppError::Conflict("radiology.status_changed")),
    };
    if addendum && reason.is_none() {
        return Err(AppError::invalid(
            "addendum_reason",
            "radiology.addendum_reason_required",
        ));
    }
    repo::insert_report(
        &mut tx,
        facility,
        id,
        &findings,
        &impression,
        p.user_id.0,
        if addendum { reason.as_deref() } else { None },
    )
    .await?;
    if !addendum {
        repo::set_reported(&mut tx, facility, id).await?;
    }
    let r = order_audit(
        meta,
        p,
        facility,
        if addendum {
            "radiology.report.addendum"
        } else {
            "radiology.report.write"
        },
        id,
    );
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    let out = load(&mut tx, facility, id).await?;
    crate::usecase::satusehat::queue_report(
        &mut tx,
        facility,
        "radiology",
        id,
        out.visit_id,
        addendum,
    )
    .await?;
    tx.commit().await?;
    Ok(out)
}

/// Cancels an order that was not reported, with a reason; it is then not
/// charged.
pub async fn cancel(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
    input: &CancelOrderInput,
) -> AppResult<RadiologyOrder> {
    let reason = validate::required("reason", &input.reason, 500)?;
    let mut tx = app.facility_tx(facility).await?;
    let o = repo::orders(&mut tx, facility, None, None, Some(id), None)
        .await?
        .into_iter()
        .next()
        .ok_or(AppError::NotFound("radiology.order_not_found"))?;
    if o.ordered_by == p.user_id.0 {
        p.require(FacilityId(facility), codes::RAD_ORDER_CREATE)?;
    } else {
        p.require(FacilityId(facility), codes::RAD_PERFORM)?;
    }
    match locked(&mut tx, facility, id).await? {
        RadiologyStatus::Reported => return Err(AppError::Conflict("radiology.already_reported")),
        RadiologyStatus::Cancelled => return Err(AppError::Conflict("radiology.status_changed")),
        _ => {}
    }
    repo::set_cancelled(&mut tx, facility, id, p.user_id.0, &reason).await?;
    let r = order_audit(meta, p, facility, "radiology.order.cancel", id);
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    let out = load(&mut tx, facility, id).await?;
    tx.commit().await?;
    app.events.billing_changed(facility, o.visit_id).await;
    Ok(out)
}
