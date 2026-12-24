// SPDX-License-Identifier: AGPL-3.0-or-later
//! The operating theatre: theatres, the operation schedule, the WHO
//! Surgical Safety Checklist and the operation report.
//!
//! A booking moves scheduled → in progress → completed, or is cancelled
//! with a reason. It starts only after the sign in and time out phases of
//! the checklist, and is completed with the operation report and the sign
//! out phase. Neither the checklist nor the report is changed afterwards.
//! The operation fee goes on the invoice once the operation is completed.

use super::{audit, validate};
use crate::dto::{
    BookingInput, CancelBookingInput, ChecklistEntry, ChecklistInput, ChecklistItem,
    ChecklistPhaseItems, OperationReport, OperationReportInput, RescheduleInput, SurgeryBooking,
    SurgeryQuery, Theatre, TheatreInput,
};
use crate::state::Tx;
use crate::usecase::clinical::visit_for_change;
use crate::usecase::visits::age_on;
use crate::{App, AppError, AppResult, RequestMeta};
use rosela_auth::authz::Principal;
use rosela_db::repo::core;
use rosela_db::repo::emr;
use rosela_db::repo::surgery::{self as repo, BookingRow, NewBooking, ReportRow};
use rosela_domain::facility::validate_code;
use rosela_domain::ids::FacilityId;
use rosela_domain::patient::Sex;
use rosela_domain::permission::codes;
use rosela_domain::surgery::{
    Anaesthesia, Answer, BookingStatus, ChecklistPhase, Urgency, booking_number, check_answers,
};
use std::collections::BTreeMap;
use time::{Duration, OffsetDateTime};
use uuid::Uuid;

fn theatre_dto(t: repo::TheatreRow) -> Theatre {
    Theatre {
        id: t.id,
        code: t.code,
        name: t.name,
        is_active: t.is_active,
    }
}

pub async fn theatres(app: &App, p: &Principal, facility: Uuid) -> AppResult<Vec<Theatre>> {
    if !p.can(FacilityId(facility), codes::THEATRE_MANAGE) {
        p.require(FacilityId(facility), codes::VISIT_READ)?;
    }
    let mut tx = app.facility_tx(facility).await?;
    Ok(repo::list_theatres(&mut tx, facility)
        .await?
        .into_iter()
        .map(theatre_dto)
        .collect())
}

pub async fn create_theatre(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    input: &TheatreInput,
) -> AppResult<Theatre> {
    p.require(FacilityId(facility), codes::THEATRE_MANAGE)?;
    let code = validate::required("code", &input.code, 16)?.to_uppercase();
    validate_code("code", &code)?;
    let name = validate::required("name", &input.name, 120)?;
    let id = Uuid::now_v7();
    let mut tx = app.facility_tx(facility).await?;
    repo::insert_theatre(&mut tx, facility, id, &code, &name).await?;
    let mut r = audit(
        meta,
        Some(p.user_id.0),
        Some(facility),
        "surgery.theatre.create",
        "theatre",
    );
    r.resource_id = Some(id.to_string());
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    tx.commit().await?;
    Ok(Theatre {
        id,
        code,
        name,
        is_active: true,
    })
}

pub async fn update_theatre(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
    input: &TheatreInput,
) -> AppResult<Theatre> {
    p.require(FacilityId(facility), codes::THEATRE_MANAGE)?;
    let name = validate::required("name", &input.name, 120)?;
    let mut tx = app.facility_tx(facility).await?;
    if !repo::update_theatre(&mut tx, facility, id, &name, input.is_active).await? {
        return Err(AppError::NotFound("surgery.theatre_not_found"));
    }
    let mut r = audit(
        meta,
        Some(p.user_id.0),
        Some(facility),
        "surgery.theatre.update",
        "theatre",
    );
    r.resource_id = Some(id.to_string());
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    let t = repo::list_theatres(&mut tx, facility)
        .await?
        .into_iter()
        .find(|t| t.id == id)
        .ok_or(AppError::NotFound("surgery.theatre_not_found"))?;
    tx.commit().await?;
    Ok(theatre_dto(t))
}

/// The items of each checklist phase, for the forms.
pub fn checklist_items() -> Vec<ChecklistPhaseItems> {
    ChecklistPhase::ALL
        .iter()
        .map(|&phase| ChecklistPhaseItems {
            phase,
            items: phase
                .items()
                .iter()
                .map(|i| ChecklistItem {
                    code: i.code.into(),
                    may_not_apply: i.may_not_apply,
                })
                .collect(),
        })
        .collect()
}

// ----- bookings ---------------------------------------------------------------------

async fn build(tx: &mut Tx, facility: Uuid, b: BookingRow) -> AppResult<SurgeryBooking> {
    let checklist = repo::checklist_of(tx, facility, b.id)
        .await?
        .into_iter()
        .map(|k| ChecklistEntry {
            phase: ChecklistPhase::parse(&k.phase).unwrap_or(ChecklistPhase::SignIn),
            answers: serde_json::from_value::<BTreeMap<String, Answer>>(k.answers)
                .unwrap_or_default(),
            note: k.note,
            recorded_by_name: k.recorded_by_name,
            recorded_at: k.recorded_at,
        })
        .collect();
    let report = repo::report_of(tx, facility, b.id)
        .await?
        .map(|r| OperationReport {
            preoperative_diagnosis: r.preoperative_diagnosis,
            postoperative_diagnosis: r.postoperative_diagnosis,
            procedure_performed: r.procedure_performed,
            findings: r.findings,
            complications: r.complications,
            blood_loss_ml: r.blood_loss_ml,
            specimen: r.specimen,
            implant: r.implant,
            author_name: r.author_name,
            written_at: r.written_at,
        });
    Ok(SurgeryBooking {
        id: b.id,
        number: b.number,
        visit_id: b.visit_id,
        patient_id: b.patient_id,
        mrn: b.mrn,
        patient_name: b.patient_name,
        sex: Sex::parse(&b.sex).unwrap_or(Sex::Unknown),
        birth_date: b.birth_date,
        age_years: age_on(b.birth_date, b.scheduled_at.date()),
        unit_name: b.unit_name,
        theatre_id: b.theatre_id,
        theatre_name: b.theatre_name,
        scheduled_at: b.scheduled_at,
        expected_minutes: b.expected_minutes,
        urgency: Urgency::parse(&b.urgency).unwrap_or(Urgency::Elective),
        planned_procedure: b.planned_procedure,
        diagnosis: b.diagnosis,
        surgeon_id: b.surgeon_id,
        surgeon_name: b.surgeon_name,
        anaesthetist_id: b.anaesthetist_id,
        anaesthetist_name: b.anaesthetist_name,
        anaesthesia: Anaesthesia::parse(&b.anaesthesia).unwrap_or(Anaesthesia::General),
        asa_class: b.asa_class,
        asa_emergency: b.asa_emergency,
        tariff_id: b.tariff_id,
        tariff_name: b.tariff_name,
        note: b.note,
        status: BookingStatus::parse(&b.status).unwrap_or(BookingStatus::Scheduled),
        started_at: b.started_at,
        ended_at: b.ended_at,
        cancelled_reason: b.cancelled_reason,
        checklist,
        report,
    })
}

async fn load(tx: &mut Tx, facility: Uuid, id: Uuid) -> AppResult<SurgeryBooking> {
    let b = repo::get_booking(tx, facility, id)
        .await?
        .ok_or(AppError::NotFound("surgery.booking_not_found"))?;
    build(tx, facility, b).await
}

fn can_read(p: &Principal, facility: Uuid) -> AppResult<()> {
    if p.can(FacilityId(facility), codes::SURGERY_BOOK)
        || p.can(FacilityId(facility), codes::SURGERY_CHECKLIST)
    {
        return Ok(());
    }
    p.require(FacilityId(facility), codes::VISIT_READ)?;
    Ok(())
}

/// The operations of a day by theatre and time, with any still in
/// progress; or every operation of one visit.
pub async fn schedule(
    app: &App,
    p: &Principal,
    facility: Uuid,
    q: &SurgeryQuery,
) -> AppResult<Vec<SurgeryBooking>> {
    can_read(p, facility)?;
    let mut tx = app.facility_tx(facility).await?;
    let day = match q.date {
        Some(d) => d,
        None => core::facility_today(&mut tx, facility).await?.0,
    };
    let rows = repo::list_bookings(&mut tx, facility, day, q.visit_id).await?;
    let mut out = Vec::with_capacity(rows.len());
    for b in rows {
        out.push(build(&mut tx, facility, b).await?);
    }
    Ok(out)
}

pub async fn get(app: &App, p: &Principal, facility: Uuid, id: Uuid) -> AppResult<SurgeryBooking> {
    can_read(p, facility)?;
    let mut tx = app.facility_tx(facility).await?;
    load(&mut tx, facility, id).await
}

/// A doctor or dentist of the facility, still working there.
async fn check_doctor(
    tx: &mut Tx,
    facility: Uuid,
    id: Uuid,
    field: &'static str,
    code: &'static str,
) -> AppResult<()> {
    let ok = core::get_employee(tx, facility, id)
        .await?
        .filter(|e| e.is_active)
        .is_some_and(|e| {
            matches!(
                e.practitioner_kind.as_deref(),
                Some("doctor" | "specialist" | "dentist")
            )
        });
    if ok {
        Ok(())
    } else {
        Err(AppError::invalid(field, code))
    }
}

async fn check_theatre(tx: &mut Tx, facility: Uuid, id: Uuid) -> AppResult<()> {
    if repo::list_theatres(tx, facility)
        .await?
        .iter()
        .any(|t| t.id == id && t.is_active)
    {
        Ok(())
    } else {
        Err(AppError::invalid("theatre_id", "surgery.theatre_not_found"))
    }
}

fn check_minutes(minutes: i32) -> AppResult<()> {
    if (10..=1440).contains(&minutes) {
        Ok(())
    } else {
        Err(AppError::invalid(
            "expected_minutes",
            "surgery.duration_invalid",
        ))
    }
}

async fn check_free(
    tx: &mut Tx,
    facility: Uuid,
    theatre: Uuid,
    at: OffsetDateTime,
    minutes: i32,
    except: Option<Uuid>,
) -> AppResult<()> {
    let end = at + Duration::minutes(minutes.into());
    if repo::theatre_busy(tx, facility, theatre, at, end, except).await? {
        Err(AppError::Conflict("surgery.theatre_busy"))
    } else {
        Ok(())
    }
}

fn booking_audit(
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    action: &str,
    id: Uuid,
) -> rosela_audit::AuditRecord {
    let mut r = audit(
        meta,
        Some(p.user_id.0),
        Some(facility),
        action,
        "surgery_booking",
    );
    r.resource_id = Some(id.to_string());
    r
}

/// Books an operation for an open visit of the patient.
pub async fn book(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    input: &BookingInput,
) -> AppResult<SurgeryBooking> {
    p.require(FacilityId(facility), codes::SURGERY_BOOK)?;
    let procedure = validate::required("planned_procedure", &input.planned_procedure, 500)?;
    let diagnosis = validate::required("diagnosis", &input.diagnosis, 500)?;
    let note = validate::optional("note", input.note.as_deref(), 1000)?;
    check_minutes(input.expected_minutes)?;
    if input.asa_class.is_some_and(|a| !(1..=6).contains(&a)) {
        return Err(AppError::invalid("asa_class", "surgery.asa_invalid"));
    }
    if input.anaesthesia != Anaesthesia::Local && input.anaesthetist_id.is_none() {
        return Err(AppError::invalid(
            "anaesthetist_id",
            "surgery.anaesthetist_required",
        ));
    }
    let mut tx = app.facility_tx(facility).await?;
    let v = visit_for_change(&mut tx, facility, input.visit_id).await?;
    check_theatre(&mut tx, facility, input.theatre_id).await?;
    check_doctor(
        &mut tx,
        facility,
        input.surgeon_id,
        "surgeon_id",
        "surgery.surgeon_invalid",
    )
    .await?;
    if let Some(a) = input.anaesthetist_id {
        check_doctor(
            &mut tx,
            facility,
            a,
            "anaesthetist_id",
            "surgery.anaesthetist_invalid",
        )
        .await?;
    }
    if let Some(t) = input.tariff_id
        && !core::list_tariffs(&mut tx, facility)
            .await?
            .iter()
            .any(|x| x.id == t && x.is_active)
    {
        return Err(AppError::invalid("tariff_id", "billing.tariff_not_found"));
    }
    check_free(
        &mut tx,
        facility,
        input.theatre_id,
        input.scheduled_at,
        input.expected_minutes,
        None,
    )
    .await?;
    let year = core::facility_today(&mut tx, facility).await?.0.year();
    let n = repo::next_number(&mut tx, facility, year).await?;
    let number = booking_number(year, n);
    let id = Uuid::now_v7();
    repo::insert_booking(
        &mut tx,
        &NewBooking {
            id,
            facility_id: facility,
            number: &number,
            visit_id: input.visit_id,
            patient_id: v.patient_id,
            theatre_id: input.theatre_id,
            scheduled_at: input.scheduled_at,
            expected_minutes: input.expected_minutes,
            urgency: input.urgency.as_str(),
            planned_procedure: &procedure,
            diagnosis: &diagnosis,
            surgeon_id: input.surgeon_id,
            anaesthetist_id: input.anaesthetist_id,
            anaesthesia: input.anaesthesia.as_str(),
            asa_class: input.asa_class,
            asa_emergency: input.asa_emergency,
            tariff_id: input.tariff_id,
            note: note.as_deref(),
            created_by: p.user_id.0,
        },
    )
    .await?;
    rosela_db::repo::audit::append(
        &mut tx,
        &booking_audit(meta, p, facility, "surgery.booking.create", id),
    )
    .await?;
    let out = load(&mut tx, facility, id).await?;
    tx.commit().await?;
    Ok(out)
}

async fn status_of(tx: &mut Tx, facility: Uuid, id: Uuid) -> AppResult<BookingRow> {
    repo::get_booking(tx, facility, id)
        .await?
        .ok_or(AppError::NotFound("surgery.booking_not_found"))
}

/// Moves a scheduled operation to another time or theatre.
pub async fn reschedule(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
    input: &RescheduleInput,
) -> AppResult<SurgeryBooking> {
    p.require(FacilityId(facility), codes::SURGERY_BOOK)?;
    check_minutes(input.expected_minutes)?;
    let mut tx = app.facility_tx(facility).await?;
    let b = status_of(&mut tx, facility, id).await?;
    if b.status != "scheduled" {
        return Err(AppError::Conflict("surgery.status_changed"));
    }
    check_theatre(&mut tx, facility, input.theatre_id).await?;
    check_free(
        &mut tx,
        facility,
        input.theatre_id,
        input.scheduled_at,
        input.expected_minutes,
        Some(id),
    )
    .await?;
    if !repo::reschedule(
        &mut tx,
        facility,
        id,
        input.theatre_id,
        input.scheduled_at,
        input.expected_minutes,
    )
    .await?
    {
        return Err(AppError::Conflict("surgery.status_changed"));
    }
    rosela_db::repo::audit::append(
        &mut tx,
        &booking_audit(meta, p, facility, "surgery.booking.reschedule", id),
    )
    .await?;
    let out = load(&mut tx, facility, id).await?;
    tx.commit().await?;
    Ok(out)
}

/// Records one phase of the surgical safety checklist, in order: sign in
/// and time out before the operation starts, sign out while it is in
/// progress.
pub async fn record_checklist(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
    input: &ChecklistInput,
) -> AppResult<SurgeryBooking> {
    p.require(FacilityId(facility), codes::SURGERY_CHECKLIST)?;
    check_answers(input.phase, &input.answers)?;
    let note = validate::optional("note", input.note.as_deref(), 1000)?;
    let mut tx = app.facility_tx(facility).await?;
    let b = status_of(&mut tx, facility, id).await?;
    let wanted = match input.phase {
        ChecklistPhase::SignIn | ChecklistPhase::TimeOut => "scheduled",
        ChecklistPhase::SignOut => "in_progress",
    };
    if b.status != wanted {
        return Err(AppError::Conflict("surgery.checklist_wrong_time"));
    }
    let done = repo::checklist_of(&mut tx, facility, id).await?;
    if done.iter().any(|k| k.phase == input.phase.as_str()) {
        return Err(AppError::Conflict("surgery.checklist_recorded"));
    }
    if let Some(before) = input.phase.before()
        && !done.iter().any(|k| k.phase == before.as_str())
    {
        return Err(AppError::Conflict("surgery.checklist_out_of_order"));
    }
    let answers = serde_json::to_value(&input.answers).map_err(|e| AppError::Internal(e.into()))?;
    repo::insert_checklist(
        &mut tx,
        facility,
        id,
        input.phase.as_str(),
        &answers,
        note.as_deref(),
        p.user_id.0,
    )
    .await?;
    let mut r = booking_audit(meta, p, facility, "surgery.checklist.record", id);
    r.details = serde_json::json!({ "phase": input.phase.as_str() });
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    let out = load(&mut tx, facility, id).await?;
    tx.commit().await?;
    Ok(out)
}

/// Starts the operation once sign in and time out are recorded.
pub async fn start(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
) -> AppResult<SurgeryBooking> {
    p.require(FacilityId(facility), codes::SURGERY_BOOK)?;
    let mut tx = app.facility_tx(facility).await?;
    let b = status_of(&mut tx, facility, id).await?;
    visit_for_change(&mut tx, facility, b.visit_id).await?;
    let done = repo::checklist_of(&mut tx, facility, id).await?;
    if !done.iter().any(|k| k.phase == "time_out") {
        return Err(AppError::Conflict("surgery.time_out_required"));
    }
    if !repo::set_status(&mut tx, facility, id, "scheduled", "in_progress", None).await? {
        return Err(AppError::Conflict("surgery.status_changed"));
    }
    rosela_db::repo::audit::append(
        &mut tx,
        &booking_audit(meta, p, facility, "surgery.booking.start", id),
    )
    .await?;
    let out = load(&mut tx, facility, id).await?;
    tx.commit().await?;
    Ok(out)
}

/// Writes the operation report while the operation is in progress.
pub async fn write_report(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
    input: &OperationReportInput,
) -> AppResult<SurgeryBooking> {
    p.require(FacilityId(facility), codes::SURGERY_REPORT)?;
    let row_author = p.user_id.0;
    let mut tx = app.facility_tx(facility).await?;
    let b = status_of(&mut tx, facility, id).await?;
    if b.status != "in_progress" {
        return Err(AppError::Conflict("surgery.not_in_progress"));
    }
    if repo::report_of(&mut tx, facility, id).await?.is_some() {
        return Err(AppError::Conflict("surgery.report_written"));
    }
    if input
        .blood_loss_ml
        .is_some_and(|ml| !(0..=50_000).contains(&ml))
    {
        return Err(AppError::invalid(
            "blood_loss_ml",
            "surgery.blood_loss_invalid",
        ));
    }
    let (author_name, _) = emr::author_of(&mut tx, facility, row_author).await?;
    let report = ReportRow {
        preoperative_diagnosis: validate::required(
            "preoperative_diagnosis",
            &input.preoperative_diagnosis,
            500,
        )?,
        postoperative_diagnosis: validate::required(
            "postoperative_diagnosis",
            &input.postoperative_diagnosis,
            500,
        )?,
        procedure_performed: validate::required(
            "procedure_performed",
            &input.procedure_performed,
            2000,
        )?,
        findings: validate::optional("findings", input.findings.as_deref(), 4000)?,
        complications: validate::optional("complications", input.complications.as_deref(), 2000)?,
        blood_loss_ml: input.blood_loss_ml,
        specimen: validate::optional("specimen", input.specimen.as_deref(), 1000)?,
        implant: validate::optional("implant", input.implant.as_deref(), 1000)?,
        author_name,
        written_at: OffsetDateTime::now_utc(),
    };
    repo::insert_report(&mut tx, facility, id, &report, row_author).await?;
    rosela_db::repo::audit::append(
        &mut tx,
        &booking_audit(meta, p, facility, "surgery.report.write", id),
    )
    .await?;
    let out = load(&mut tx, facility, id).await?;
    tx.commit().await?;
    Ok(out)
}

/// Completes the operation once the report and sign out are recorded.
pub async fn complete(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
) -> AppResult<SurgeryBooking> {
    p.require(FacilityId(facility), codes::SURGERY_BOOK)?;
    let mut tx = app.facility_tx(facility).await?;
    status_of(&mut tx, facility, id).await?;
    if repo::report_of(&mut tx, facility, id).await?.is_none() {
        return Err(AppError::Conflict("surgery.report_required"));
    }
    if !repo::checklist_of(&mut tx, facility, id)
        .await?
        .iter()
        .any(|k| k.phase == "sign_out")
    {
        return Err(AppError::Conflict("surgery.sign_out_required"));
    }
    if !repo::set_status(&mut tx, facility, id, "in_progress", "completed", None).await? {
        return Err(AppError::Conflict("surgery.status_changed"));
    }
    rosela_db::repo::audit::append(
        &mut tx,
        &booking_audit(meta, p, facility, "surgery.booking.complete", id),
    )
    .await?;
    let out = load(&mut tx, facility, id).await?;
    tx.commit().await?;
    Ok(out)
}

/// Cancels a scheduled operation with a reason.
pub async fn cancel(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
    input: &CancelBookingInput,
) -> AppResult<SurgeryBooking> {
    p.require(FacilityId(facility), codes::SURGERY_BOOK)?;
    let reason = validate::required("reason", &input.reason, 500)?;
    let mut tx = app.facility_tx(facility).await?;
    status_of(&mut tx, facility, id).await?;
    if !repo::set_status(
        &mut tx,
        facility,
        id,
        "scheduled",
        "cancelled",
        Some(&reason),
    )
    .await?
    {
        return Err(AppError::Conflict("surgery.status_changed"));
    }
    rosela_db::repo::audit::append(
        &mut tx,
        &booking_audit(meta, p, facility, "surgery.booking.cancel", id),
    )
    .await?;
    let out = load(&mut tx, facility, id).await?;
    tx.commit().await?;
    Ok(out)
}

/// Refuses to close a visit while one of its operations is booked or in
/// progress.
pub(crate) async fn check_none_open(tx: &mut Tx, facility: Uuid, visit_id: Uuid) -> AppResult<()> {
    if repo::has_open_booking(tx, facility, visit_id).await? {
        Err(AppError::Conflict("surgery.booking_open"))
    } else {
        Ok(())
    }
}
