// SPDX-License-Identifier: AGPL-3.0-or-later
//! Anatomical pathology and microbiology: one specimen, one report.
//!
//! A study moves ordered → received → reported. Laboratory staff write the
//! report as a draft; whoever may validate results releases it. A released
//! report is only replaced by a new one with a reason, and the earlier one
//! is kept. Isolates of the reports in force make the antibiogram.

use super::{audit_for, lookup, validate};
use crate::dto::{
    Antibiogram, AntibiogramEntry, AntibiogramOrganism, AntibiogramQuery, CancelOrderInput,
    MicrobiologyTerms, ReceiveInput, Study, StudyExam, StudyExamInput, StudyInput, StudyQuery,
    StudyReport, StudyReportInput,
};
use crate::state::Tx;
use crate::usecase::clinical::visit_for_change;
use crate::usecase::visits::age_on;
use crate::{App, AppError, AppResult, RequestMeta};
use anyhow::Context;
use rosela_auth::authz::Principal;
use rosela_db::repo::core;
use rosela_db::repo::lab_study::{
    self as repo, ExamRow, NewStudy, ReportRow, ReportText, StudyFilter, StudyRow,
};
use rosela_domain::facility::validate_code;
use rosela_domain::ids::FacilityId;
use rosela_domain::lab::{Priority, order_number};
use rosela_domain::lab_study::{
    ANTIBIOGRAM_MIN_ISOLATES, AntibioticResult, Findings, Growth, Isolate, StudyKind, StudyStatus,
};
use rosela_domain::patient::Sex;
use rosela_domain::permission::codes;
use std::collections::HashSet;
use uuid::Uuid;

/// Longest period of a list or an antibiogram, in days.
const MAX_DAYS: i64 = 366;

fn exam_dto(e: ExamRow) -> StudyExam {
    StudyExam {
        id: e.id,
        kind: StudyKind::parse(&e.kind).unwrap_or(StudyKind::Pathology),
        code: e.code,
        name: e.name,
        tariff_id: e.tariff_id,
        is_active: e.is_active,
    }
}

pub async fn list_exams(
    app: &App,
    p: &Principal,
    facility: Uuid,
    all: bool,
) -> AppResult<Vec<StudyExam>> {
    if !p.can(FacilityId(facility), codes::LAB_ORDER_CREATE) {
        p.require(FacilityId(facility), codes::LAB_ORDER_READ)?;
    }
    let mut tx = app.facility_tx(facility).await?;
    Ok(repo::list_exams(&mut tx, facility, !all)
        .await?
        .into_iter()
        .map(exam_dto)
        .collect())
}

/// Adds an examination, or changes the one with this id.
pub async fn save_exam(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Option<Uuid>,
    input: &StudyExamInput,
) -> AppResult<StudyExam> {
    p.require(FacilityId(facility), codes::LAB_TEST_MANAGE)?;
    let name = validate::required("name", &input.name, 200)?;
    let mut tx = app.facility_tx(facility).await?;
    lookup::check_tariff(&mut tx, facility, input.tariff_id).await?;
    let (row, action) = if let Some(id) = id {
        let old = repo::list_exams(&mut tx, facility, false)
            .await?
            .into_iter()
            .find(|e| e.id == id)
            .ok_or(AppError::NotFound("lab.exam_not_found"))?;
        let row = ExamRow {
            name,
            tariff_id: input.tariff_id,
            is_active: input.is_active,
            ..old
        };
        repo::update_exam(&mut tx, &row).await?;
        (row, "lab.exam.update")
    } else {
        let code = validate::required("code", &input.code, 32)?.to_uppercase();
        validate_code("code", &code)?;
        let row = ExamRow {
            id: Uuid::now_v7(),
            facility_id: facility,
            kind: input.kind.as_str().into(),
            code,
            name,
            tariff_id: input.tariff_id,
            is_active: input.is_active,
        };
        repo::insert_exam(&mut tx, &row).await?;
        (row, "lab.exam.create")
    };
    let r = audit_for(meta, p, facility, action, "lab_study_exam", row.id);
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    tx.commit().await?;
    Ok(exam_dto(row))
}

// ----- studies --------------------------------------------------------------------

fn report_dto(r: ReportRow) -> AppResult<StudyReport> {
    Ok(StudyReport {
        findings: serde_json::from_value(r.findings).context("stored findings of a study")?,
        conclusion: r.conclusion,
        suggestion: r.suggestion,
        written_by_name: r.written_by_name,
        written_at: r.written_at,
        released_by_name: r.released_by_name,
        released_at: r.released_at,
        correction_reason: r.correction_reason,
    })
}

/// Studies with their reports. Drafts are for the laboratory only.
async fn build(
    tx: &mut Tx,
    p: &Principal,
    facility: Uuid,
    rows: Vec<StudyRow>,
) -> AppResult<Vec<Study>> {
    let staff = p.can(FacilityId(facility), codes::LAB_RESULT_WRITE)
        || p.can(FacilityId(facility), codes::LAB_RESULT_VALIDATE);
    let ids: Vec<Uuid> = rows.iter().map(|s| s.id).collect();
    let mut reports =
        super::group_by_id(repo::reports_of(tx, facility, &ids).await?, |r| r.study_id);
    let mut out = Vec::new();
    for s in rows {
        let (mut draft, mut released) = (None, Vec::new());
        for r in reports.remove(&s.id).unwrap_or_default() {
            let r = report_dto(r)?;
            if r.released_at.is_some() {
                released.push(r);
            } else if staff {
                draft = Some(r);
            }
        }
        let mut released = released.into_iter();
        out.push(Study {
            id: s.id,
            kind: StudyKind::parse(&s.kind).unwrap_or(StudyKind::Pathology),
            number: s.number,
            visit_id: s.visit_id,
            patient_id: s.patient_id,
            mrn: s.mrn,
            patient_name: s.patient_name,
            sex: Sex::parse(&s.sex).unwrap_or(Sex::Unknown),
            age_years: age_on(s.birth_date, s.visit_date),
            unit_name: s.unit_name,
            exam_name: s.exam_name,
            ordered_by_name: s.ordered_by_name,
            ordered_at: s.ordered_at,
            priority: Priority::parse(&s.priority).unwrap_or(Priority::Routine),
            clinical_note: s.clinical_note,
            specimen: s.specimen,
            site: s.site,
            method: s.method,
            preparation: s.preparation,
            status: StudyStatus::parse(&s.status).unwrap_or(StudyStatus::Ordered),
            received_at: s.received_at,
            received_by_name: s.received_by_name,
            received_note: s.received_note,
            cancelled_reason: s.cancelled_reason,
            report: released.next(),
            draft,
            earlier_reports: released.collect(),
        });
    }
    Ok(out)
}

async fn row(tx: &mut Tx, facility: Uuid, id: Uuid) -> AppResult<StudyRow> {
    repo::studies(
        tx,
        facility,
        StudyFilter {
            id: Some(id),
            ..StudyFilter::default()
        },
    )
    .await?
    .pop()
    .ok_or(AppError::NotFound("lab.study_not_found"))
}

async fn load(tx: &mut Tx, p: &Principal, facility: Uuid, id: Uuid) -> AppResult<Study> {
    let s = row(tx, facility, id).await?;
    build(tx, p, facility, vec![s])
        .await?
        .pop()
        .ok_or(AppError::NotFound("lab.study_not_found"))
}

async fn log(
    tx: &mut Tx,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    action: &str,
    id: Uuid,
    reason: Option<String>,
) -> AppResult<()> {
    let mut r = audit_for(meta, p, facility, action, "lab_study", id);
    r.reason = reason;
    rosela_db::repo::audit::append(tx, &r).await?;
    Ok(())
}

pub async fn order(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    visit_id: Uuid,
    input: &StudyInput,
) -> AppResult<Study> {
    p.require(FacilityId(facility), codes::LAB_ORDER_CREATE)?;
    let specimen = validate::required("specimen", &input.specimen, 200)?;
    let clinical_note = validate::optional("clinical_note", input.clinical_note.as_deref(), 2000)?;
    let site = validate::optional("site", input.site.as_deref(), 200)?;
    let method = validate::optional("method", input.method.as_deref(), 200)?;
    let preparation = validate::optional("preparation", input.preparation.as_deref(), 300)?;
    let mut tx = app.facility_tx(facility).await?;
    let v = visit_for_change(&mut tx, facility, visit_id).await?;
    let exam = repo::list_exams(&mut tx, facility, true)
        .await?
        .into_iter()
        .find(|e| e.id == input.exam_id)
        .ok_or(AppError::NotFound("lab.exam_not_found"))?;
    let kind = StudyKind::parse(&exam.kind).unwrap_or(StudyKind::Pathology);
    let year = core::facility_today(&mut tx, facility).await?.0.year();
    let n = repo::next_number(&mut tx, facility, kind.as_str(), year).await?;
    let id = Uuid::now_v7();
    repo::insert(
        &mut tx,
        &NewStudy {
            id,
            facility_id: facility,
            number: &order_number(kind.prefix(), year, n),
            visit_id: v.id,
            patient_id: v.patient_id,
            exam: &exam,
            ordered_by: p.user_id.0,
            priority: input.priority.as_str(),
            clinical_note: clinical_note.as_deref(),
            specimen: &specimen,
            site: site.as_deref(),
            method: method.as_deref(),
            preparation: preparation.as_deref(),
        },
    )
    .await?;
    log(&mut tx, meta, p, facility, "lab.study.order", id, None).await?;
    let out = load(&mut tx, p, facility, id).await?;
    tx.commit().await?;
    app.events.billing_changed(facility, v.id).await;
    Ok(out)
}

/// The work list: every open study, or those ordered in a period.
pub async fn work_list(
    app: &App,
    p: &Principal,
    facility: Uuid,
    q: &StudyQuery,
) -> AppResult<Vec<Study>> {
    p.require(FacilityId(facility), codes::LAB_ORDER_READ)?;
    let mut tx = app.facility_tx(facility).await?;
    let mut filter = StudyFilter {
        kind: q.kind.map(StudyKind::as_str),
        open: q.from.is_none() && q.to.is_none(),
        ..StudyFilter::default()
    };
    if !filter.open {
        let (from, to) =
            lookup::period(&mut tx, facility, q.from, q.to, "stats.range_reversed").await?;
        (filter.from, filter.to) = (Some(from), Some(to));
    }
    let rows = repo::studies(&mut tx, facility, filter).await?;
    build(&mut tx, p, facility, rows).await
}

pub async fn of_visit(
    app: &App,
    p: &Principal,
    facility: Uuid,
    visit_id: Uuid,
) -> AppResult<Vec<Study>> {
    p.require(FacilityId(facility), codes::LAB_ORDER_READ)?;
    let mut tx = app.facility_tx(facility).await?;
    let filter = StudyFilter {
        visit_id: Some(visit_id),
        ..StudyFilter::default()
    };
    let rows = repo::studies(&mut tx, facility, filter).await?;
    build(&mut tx, p, facility, rows).await
}

/// One study. Opening it is logged, as it shows a report.
pub async fn get(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
) -> AppResult<Study> {
    p.require(FacilityId(facility), codes::LAB_ORDER_READ)?;
    let mut tx = app.facility_tx(facility).await?;
    let out = load(&mut tx, p, facility, id).await?;
    log(&mut tx, meta, p, facility, "lab.study.read", id, None).await?;
    tx.commit().await?;
    Ok(out)
}

async fn locked(tx: &mut Tx, facility: Uuid, id: Uuid) -> AppResult<StudyStatus> {
    let s = repo::lock_status(tx, facility, id)
        .await?
        .ok_or(AppError::NotFound("lab.study_not_found"))?;
    Ok(StudyStatus::parse(&s).unwrap_or(StudyStatus::Cancelled))
}

/// The specimen reached the laboratory.
pub async fn receive(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
    input: &ReceiveInput,
) -> AppResult<Study> {
    p.require(FacilityId(facility), codes::LAB_RESULT_WRITE)?;
    let note = validate::optional("note", input.note.as_deref(), 500)?;
    let mut tx = app.facility_tx(facility).await?;
    if locked(&mut tx, facility, id).await? != StudyStatus::Ordered {
        return Err(AppError::Conflict("lab.status_changed"));
    }
    repo::set_received(&mut tx, facility, id, p.user_id.0, note.as_deref()).await?;
    log(&mut tx, meta, p, facility, "lab.study.receive", id, None).await?;
    let out = load(&mut tx, p, facility, id).await?;
    tx.commit().await?;
    Ok(out)
}

fn text(value: Option<&str>, max: usize) -> AppResult<Option<String>> {
    validate::optional("findings", value, max)
}

fn antibiotic(a: &AntibioticResult) -> AppResult<AntibioticResult> {
    if a.zone_mm.is_some_and(|z| !(0..=100).contains(&z)) {
        return Err(AppError::invalid("findings", "lab.zone_invalid"));
    }
    Ok(AntibioticResult {
        antibiotic: validate::required("findings", &a.antibiotic, 100)?,
        result: a.result,
        mic: text(a.mic.as_deref(), 20)?,
        zone_mm: a.zone_mm,
    })
}

fn isolate(i: &Isolate) -> AppResult<Isolate> {
    if i.antibiotics.len() > 60 {
        return Err(AppError::invalid("findings", "lab.too_many_antibiotics"));
    }
    let antibiotics: Vec<AntibioticResult> = i
        .antibiotics
        .iter()
        .map(antibiotic)
        .collect::<AppResult<_>>()?;
    let names: HashSet<String> = antibiotics
        .iter()
        .map(|a| a.antibiotic.to_lowercase())
        .collect();
    if names.len() != antibiotics.len() {
        return Err(AppError::invalid("findings", "lab.duplicate_antibiotic"));
    }
    Ok(Isolate {
        organism: validate::required("findings", &i.organism, 200)?,
        quantity: text(i.quantity.as_deref(), 100)?,
        resistance: text(i.resistance.as_deref(), 200)?,
        antibiotics,
    })
}

/// Checks the findings of a report. A draft may be incomplete.
fn checked(findings: &Findings, kind: StudyKind, release: bool) -> AppResult<Findings> {
    if findings.kind() != kind {
        return Err(AppError::invalid("findings", "lab.findings_other_kind"));
    }
    match findings {
        Findings::Pathology {
            macroscopic,
            microscopic,
            stains,
        } => {
            if release && (macroscopic.trim().is_empty() || microscopic.trim().is_empty()) {
                return Err(AppError::invalid("findings", "lab.findings_required"));
            }
            Ok(Findings::Pathology {
                macroscopic: text(Some(macroscopic), 8000)?.unwrap_or_default(),
                microscopic: text(Some(microscopic), 8000)?.unwrap_or_default(),
                stains: text(stains.as_deref(), 4000)?,
            })
        }
        Findings::Microbiology {
            microscopy,
            growth,
            isolates,
        } => {
            // An organism goes with growth, and growth with an organism.
            let grew = *growth == Growth::Growth;
            if release && grew == isolates.is_empty() {
                return Err(AppError::invalid("findings", "lab.growth_and_isolates"));
            }
            if isolates.len() > 10 {
                return Err(AppError::invalid("findings", "lab.too_many_isolates"));
            }
            Ok(Findings::Microbiology {
                microscopy: text(microscopy.as_deref(), 2000)?,
                growth: *growth,
                isolates: isolates.iter().map(isolate).collect::<AppResult<_>>()?,
            })
        }
    }
}

/// Saves the report as a draft, or releases it.
pub async fn report(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
    input: &StudyReportInput,
) -> AppResult<Study> {
    let need = if input.release {
        codes::LAB_RESULT_VALIDATE
    } else {
        codes::LAB_RESULT_WRITE
    };
    p.require(FacilityId(facility), need)?;
    let conclusion = validate::optional("conclusion", input.conclusion.as_deref(), 4000)?;
    let suggestion = validate::optional("suggestion", input.suggestion.as_deref(), 2000)?;
    let reason = validate::optional("correction_reason", input.correction_reason.as_deref(), 500)?;
    let mut tx = app.facility_tx(facility).await?;
    let correcting = match locked(&mut tx, facility, id).await? {
        StudyStatus::Received => false,
        StudyStatus::Reported => true,
        StudyStatus::Ordered => return Err(AppError::Conflict("lab.not_collected")),
        StudyStatus::Cancelled => return Err(AppError::Conflict("lab.status_changed")),
    };
    if correcting && reason.is_none() {
        return Err(AppError::invalid(
            "correction_reason",
            "lab.correction_reason_required",
        ));
    }
    let s = row(&mut tx, facility, id).await?;
    let kind = StudyKind::parse(&s.kind).unwrap_or(StudyKind::Pathology);
    let findings = checked(&input.findings, kind, input.release)?;
    if input.release && kind == StudyKind::Pathology && conclusion.is_none() {
        return Err(AppError::invalid("conclusion", "common.required"));
    }
    let stored = serde_json::to_value(&findings).context("findings of a study")?;
    let report_id = repo::save_draft(
        &mut tx,
        facility,
        id,
        p.user_id.0,
        &ReportText {
            findings: &stored,
            conclusion: conclusion.as_deref(),
            suggestion: suggestion.as_deref(),
            correction_reason: reason.as_deref().filter(|_| correcting),
        },
    )
    .await?;
    if input.release {
        repo::release(&mut tx, facility, report_id, p.user_id.0).await?;
        repo::set_reported(&mut tx, facility, id).await?;
        for i in findings.isolates() {
            let names: Vec<String> = i.antibiotics.iter().map(|a| a.antibiotic.clone()).collect();
            let results: Vec<String> = i
                .antibiotics
                .iter()
                .map(|a| a.result.as_str().to_owned())
                .collect();
            repo::insert_isolate(&mut tx, facility, report_id, &i.organism, &names, &results)
                .await?;
        }
        super::satusehat::queue_report(
            &mut tx,
            facility,
            kind.as_str(),
            id,
            s.visit_id,
            correcting,
        )
        .await?;
    }
    let action = match (input.release, correcting) {
        (false, _) => "lab.study.draft",
        (true, false) => "lab.study.release",
        (true, true) => "lab.study.correct",
    };
    log(&mut tx, meta, p, facility, action, id, reason).await?;
    let out = load(&mut tx, p, facility, id).await?;
    tx.commit().await?;
    Ok(out)
}

/// Cancels a study that has no released report; it is then not charged.
pub async fn cancel(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
    input: &CancelOrderInput,
) -> AppResult<Study> {
    let reason = validate::required("reason", &input.reason, 500)?;
    let mut tx = app.facility_tx(facility).await?;
    let status = locked(&mut tx, facility, id).await?;
    let s = row(&mut tx, facility, id).await?;
    // The doctor who ordered, or the laboratory.
    let need = if s.ordered_by == p.user_id.0 {
        codes::LAB_ORDER_CREATE
    } else {
        codes::LAB_RESULT_WRITE
    };
    p.require(FacilityId(facility), need)?;
    match status {
        StudyStatus::Reported => return Err(AppError::Conflict("lab.already_validated")),
        StudyStatus::Cancelled => return Err(AppError::Conflict("lab.status_changed")),
        StudyStatus::Ordered | StudyStatus::Received => {}
    }
    repo::set_cancelled(&mut tx, facility, id, p.user_id.0, &reason).await?;
    log(
        &mut tx,
        meta,
        p,
        facility,
        "lab.study.cancel",
        id,
        Some(reason),
    )
    .await?;
    let out = load(&mut tx, p, facility, id).await?;
    tx.commit().await?;
    app.events.billing_changed(facility, s.visit_id).await;
    Ok(out)
}

// ----- antibiogram ----------------------------------------------------------------

pub async fn antibiogram(
    app: &App,
    p: &Principal,
    facility: Uuid,
    q: &AntibiogramQuery,
) -> AppResult<Antibiogram> {
    p.require(FacilityId(facility), codes::LAB_ORDER_READ)?;
    let mut tx = app.facility_tx(facility).await?;
    let (from, to) =
        lookup::period(&mut tx, facility, q.from, q.to, "stats.range_reversed").await?;
    if (to - from).whole_days() >= MAX_DAYS {
        return Err(AppError::invalid("from", "stats.range_too_long"));
    }
    let specimen = q.specimen.as_deref().filter(|s| !s.is_empty());
    let mut organisms: Vec<AntibiogramOrganism> = Vec::new();
    for r in repo::antibiogram(&mut tx, facility, from, to, specimen).await? {
        if organisms.last().is_none_or(|o| o.organism != r.organism) {
            organisms.push(AntibiogramOrganism {
                organism: r.organism,
                isolates: r.isolates,
                antibiotics: Vec::new(),
            });
        }
        if let (Some(o), Some(antibiotic)) = (organisms.last_mut(), r.antibiotic) {
            o.antibiotics.push(AntibiogramEntry {
                antibiotic,
                tested: r.tested,
                susceptible: r.susceptible,
            });
        }
    }
    Ok(Antibiogram {
        from,
        to,
        minimum_isolates: ANTIBIOGRAM_MIN_ISOLATES,
        organisms,
    })
}

pub async fn terms(app: &App, p: &Principal, facility: Uuid) -> AppResult<MicrobiologyTerms> {
    p.require(FacilityId(facility), codes::LAB_ORDER_READ)?;
    let mut tx = app.facility_tx(facility).await?;
    let (organisms, antibiotics) = repo::terms(&mut tx, facility).await?;
    Ok(MicrobiologyTerms {
        organisms,
        antibiotics,
    })
}
