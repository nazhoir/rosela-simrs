// SPDX-License-Identifier: AGPL-3.0-or-later
//! The emergency department (IGD): arrivals, triage, the board and the
//! disposition that ends the visit.
//!
//! An arrival is a visit to a unit of kind emergency. The examination
//! itself (SOAP, diagnoses, prescriptions, laboratory and radiology) uses
//! the same record as an outpatient visit; only the disposition ends it,
//! and it goes to SATUSEHAT as an emergency Encounter.

use super::{audit, validate};
use crate::dto::{
    ArrivalInput, DispositionInput, EmergencyBoardQuery, EmergencyVisit, Triage, TriageInput,
};
use crate::events::Event;
use crate::state::Tx;
use crate::usecase::clinical;
use crate::usecase::patients::empty_row;
use crate::usecase::visits::visit_dto;
use crate::{App, AppError, AppResult, RequestMeta};
use rosela_auth::authz::Principal;
use rosela_db::repo::emergency::{self as repo, ArrivalRow, DispositionRow, NewArrival};
use rosela_db::repo::visit::{self as visits, VisitView};
use rosela_db::repo::{core, patient};
use rosela_domain::emergency::{ArrivalMode, CaseKind, Disposition, TriageLevel};
use rosela_domain::facility::UnitKind;
use rosela_domain::ids::FacilityId;
use rosela_domain::patient::{NikAbsentReason, format_mrn};
use rosela_domain::permission::codes;
use rosela_domain::visit::{Payer, VisitSource, VisitStatus, default_queue_prefix, queue_code};
use time::{Duration, OffsetDateTime};
use uuid::Uuid;

fn emergency_dto(
    v: VisitView,
    a: ArrivalRow,
    unidentified: bool,
    triages: Vec<Triage>,
) -> EmergencyVisit {
    let level = a.triage_level.and_then(|l| TriageLevel::new(l).ok());
    let target = level.map(TriageLevel::target_minutes);
    let overdue = match (target, a.disposition.as_ref(), v.exam_started_at) {
        (Some(t), None, None) => OffsetDateTime::now_utc() - a.arrived_at > Duration::minutes(t),
        _ => false,
    };
    EmergencyVisit {
        visit: visit_dto(v),
        unidentified,
        arrived_at: a.arrived_at,
        arrival_mode: ArrivalMode::parse(&a.arrival_mode).unwrap_or(ArrivalMode::Other),
        referred_from: a.referred_from,
        brought_by: a.brought_by,
        case_kind: CaseKind::parse(&a.case_kind).unwrap_or(CaseKind::NonTrauma),
        chief_complaint: a.chief_complaint,
        triage_level: a.triage_level,
        triaged_at: a.triaged_at,
        target_minutes: target,
        overdue,
        disposition: a.disposition.as_deref().and_then(Disposition::parse),
        disposition_at: a.disposition_at,
        disposition_by_name: a.disposition_by_name,
        destination: a.destination,
        disposition_reason: a.disposition_reason,
        time_of_death: a.time_of_death,
        disposition_note: a.disposition_note,
        triages,
    }
}

async fn load(
    tx: &mut Tx,
    facility: Uuid,
    visit_id: Uuid,
    history: bool,
) -> AppResult<EmergencyVisit> {
    let a = repo::get_arrival(tx, facility, visit_id)
        .await?
        .ok_or(AppError::NotFound("emergency.visit_not_found"))?;
    let v = visits::get(tx, facility, visit_id)
        .await?
        .ok_or(AppError::NotFound("visit.not_found"))?;
    let unidentified = patient::get(tx, facility, v.patient_id)
        .await?
        .is_some_and(|p| {
            p.nik_absent_reason.as_deref() == Some(NikAbsentReason::Unidentified.as_str())
        });
    let triages = if history {
        repo::triages_of(tx, facility, visit_id)
            .await?
            .into_iter()
            .map(|t| Triage {
                id: t.id,
                level: t.level,
                note: t.note,
                triaged_at: t.triaged_at,
                triaged_by_name: t.triaged_by_name,
            })
            .collect()
    } else {
        Vec::new()
    };
    Ok(emergency_dto(v, a, unidentified, triages))
}

async fn check_doctor(tx: &mut Tx, facility: Uuid, id: Uuid, field: &'static str) -> AppResult<()> {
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
        Err(AppError::invalid(field, "emergency.doctor_invalid"))
    }
}

async fn changed(app: &App, facility: Uuid, unit_id: Uuid, visit_id: Uuid, status: &str) {
    app.events
        .to_facility_queue(facility, Event::queue_changed(unit_id, visit_id, status))
        .await;
}

/// Registers an arrival: an existing patient, or one who cannot be
/// identified yet, who gets a medical record number at once.
pub async fn arrive(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    input: &ArrivalInput,
) -> AppResult<EmergencyVisit> {
    p.require(FacilityId(facility), codes::ER_ARRIVAL)?;
    let complaint = validate::required("chief_complaint", &input.chief_complaint, 500)?;
    let referred_from = validate::optional("referred_from", input.referred_from.as_deref(), 200)?;
    let brought_by = validate::optional("brought_by", input.brought_by.as_deref(), 200)?;
    if input.arrival_mode == ArrivalMode::Referral && referred_from.is_none() {
        return Err(AppError::invalid(
            "referred_from",
            "emergency.referred_from_required",
        ));
    }
    let mut tx = app.facility_tx(facility).await?;
    let unit = core::get_unit(&mut tx, facility, input.unit_id)
        .await?
        .filter(|u| u.is_active)
        .ok_or(AppError::NotFound("core.unit_not_found"))?;
    if unit.kind != UnitKind::Emergency.as_str() {
        return Err(AppError::invalid("unit_id", "emergency.unit_not_emergency"));
    }
    if let Some(id) = input.practitioner_id {
        check_doctor(&mut tx, facility, id, "practitioner_id").await?;
    }
    let (day, _) = core::facility_today(&mut tx, facility).await?;
    let number = visits::next_queue_number(&mut tx, facility, unit.id, day).await?;
    let prefix = unit
        .queue_prefix
        .clone()
        .unwrap_or_else(|| default_queue_prefix(&unit.code));
    let code = queue_code(&prefix, number);
    let patient_id = match (input.patient_id, &input.unidentified) {
        (Some(id), None) => {
            patient::get(&mut tx, facility, id)
                .await?
                .ok_or(AppError::NotFound("patient.not_found"))?;
            if visits::has_open_visit(&mut tx, id, unit.id, day).await? {
                return Err(AppError::Conflict("visit.already_registered"));
            }
            id
        }
        (None, Some(u)) => {
            if !(0..=120).contains(&u.estimated_age) {
                return Err(AppError::invalid(
                    "estimated_age",
                    "emergency.estimated_age_invalid",
                ));
            }
            let mut row = empty_row(facility);
            row.nik_absent_reason = Some(NikAbsentReason::Unidentified.as_str().to_owned());
            // Shown until the identity is known; the queue code keeps two
            // unknown patients of one day apart.
            row.full_name = format!("Pasien tanpa identitas {code}");
            row.sex = u.sex.as_str().to_owned();
            let year = day.year() - i32::from(u.estimated_age);
            row.birth_date = time::Date::from_calendar_date(year, time::Month::January, 1)
                .map_err(|_| {
                    AppError::invalid("estimated_age", "emergency.estimated_age_invalid")
                })?;
            let n = patient::next_mrn_value(&mut tx, facility).await?;
            row.mrn = format_mrn(n)?;
            patient::insert(&mut tx, &row, Some(p.user_id.0)).await?;
            let mut r = audit(
                meta,
                Some(p.user_id.0),
                Some(facility),
                "patient.patient.create",
                "patient",
            );
            r.resource_id = Some(row.id.to_string());
            r.details = serde_json::json!({ "mrn": row.mrn, "unidentified": true });
            rosela_db::repo::audit::append(&mut tx, &r).await?;
            row.id
        }
        _ => {
            return Err(AppError::invalid(
                "patient_id",
                "emergency.patient_or_unidentified",
            ));
        }
    };
    let visit_id = Uuid::now_v7();
    visits::insert(
        &mut tx,
        &visits::NewVisit {
            id: visit_id,
            facility_id: facility,
            patient_id,
            unit_id: unit.id,
            practitioner_id: input.practitioner_id,
            schedule_id: None,
            visit_date: day,
            payer: Payer::SelfPay.as_str().to_owned(),
            queue_number: number,
            queue_code: code,
            source: VisitSource::Desk.as_str().to_owned(),
            registered_by: Some(p.user_id.0),
            registered_device: None,
        },
    )
    .await?;
    repo::insert_arrival(
        &mut tx,
        &NewArrival {
            visit_id,
            facility_id: facility,
            arrival_mode: input.arrival_mode.as_str(),
            referred_from: referred_from.as_deref(),
            brought_by: brought_by.as_deref(),
            case_kind: input.case_kind.as_str(),
            chief_complaint: &complaint,
            created_by: p.user_id.0,
        },
    )
    .await?;
    let mut r = audit(
        meta,
        Some(p.user_id.0),
        Some(facility),
        "emergency.arrival.register",
        "visit",
    );
    r.resource_id = Some(visit_id.to_string());
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    let out = load(&mut tx, facility, visit_id, true).await?;
    tx.commit().await?;
    changed(
        app,
        facility,
        unit.id,
        visit_id,
        VisitStatus::Waiting.as_str(),
    )
    .await;
    Ok(out)
}

/// Patients in the department, most urgent first.
pub async fn board(
    app: &App,
    p: &Principal,
    facility: Uuid,
    q: &EmergencyBoardQuery,
) -> AppResult<Vec<EmergencyVisit>> {
    p.require(FacilityId(facility), codes::VISIT_READ)?;
    let mut tx = app.facility_tx(facility).await?;
    let since = if q.recent {
        OffsetDateTime::now_utc() - Duration::hours(24)
    } else {
        OffsetDateTime::now_utc() + Duration::days(1)
    };
    let rows = repo::board(&mut tx, facility, q.unit_id, since).await?;
    let mut out = Vec::with_capacity(rows.len());
    for a in rows {
        out.push(load(&mut tx, facility, a.visit_id, false).await?);
    }
    Ok(out)
}

pub async fn get(
    app: &App,
    p: &Principal,
    facility: Uuid,
    visit_id: Uuid,
) -> AppResult<EmergencyVisit> {
    p.require(FacilityId(facility), codes::VISIT_READ)?;
    let mut tx = app.facility_tx(facility).await?;
    load(&mut tx, facility, visit_id, true).await
}

/// Records a triage. The latest one counts; earlier ones stay on record.
/// A waiting patient becomes ready for the doctor.
pub async fn triage(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    visit_id: Uuid,
    input: &TriageInput,
) -> AppResult<EmergencyVisit> {
    p.require(FacilityId(facility), codes::ER_TRIAGE)?;
    let level = TriageLevel::new(input.level)?;
    let note = validate::optional("note", input.note.as_deref(), 1000)?;
    let mut tx = app.facility_tx(facility).await?;
    if !visits::lock(&mut tx, facility, visit_id).await? {
        return Err(AppError::NotFound("visit.not_found"));
    }
    let a = repo::get_arrival(&mut tx, facility, visit_id)
        .await?
        .ok_or(AppError::NotFound("emergency.visit_not_found"))?;
    let v = visits::get(&mut tx, facility, visit_id)
        .await?
        .ok_or(AppError::NotFound("visit.not_found"))?;
    let status = VisitStatus::parse(&v.status).unwrap_or(VisitStatus::Waiting);
    if a.disposition.is_some() || !status.is_open() {
        return Err(AppError::Conflict("visit.closed"));
    }
    repo::insert_triage(
        &mut tx,
        facility,
        visit_id,
        level.get(),
        note.as_deref(),
        p.user_id.0,
    )
    .await?;
    if status == VisitStatus::Waiting {
        visits::set_status(
            &mut tx,
            facility,
            visit_id,
            status.as_str(),
            VisitStatus::Ready.as_str(),
            None,
        )
        .await?;
    }
    let mut r = audit(
        meta,
        Some(p.user_id.0),
        Some(facility),
        "emergency.triage.record",
        "visit",
    );
    r.resource_id = Some(visit_id.to_string());
    r.details = serde_json::json!({ "level": level.get() });
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    let out = load(&mut tx, facility, visit_id, true).await?;
    tx.commit().await?;
    changed(
        app,
        facility,
        v.unit_id,
        visit_id,
        out.visit.status.as_str(),
    )
    .await;
    Ok(out)
}

/// Ends an emergency visit with its disposition. A patient who was seen
/// passes through the examination (and is charged for it) and needs a
/// primary diagnosis, except one dead on arrival; the visit then goes to
/// SATUSEHAT and its prescription to the pharmacy, as when an outpatient
/// examination finishes.
pub async fn dispose(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    visit_id: Uuid,
    input: &DispositionInput,
) -> AppResult<EmergencyVisit> {
    p.require(FacilityId(facility), codes::ER_DISPOSITION)?;
    let kind = input.disposition;
    let destination = validate::optional("destination", input.destination.as_deref(), 200)?;
    let reason = validate::optional("reason", input.reason.as_deref(), 1000)?;
    let note = validate::optional("note", input.note.as_deref(), 2000)?;
    if kind.needs_destination() && destination.is_none() {
        return Err(AppError::invalid(
            "destination",
            "emergency.destination_required",
        ));
    }
    if matches!(kind, Disposition::Referred | Disposition::AgainstAdvice) && reason.is_none() {
        return Err(AppError::invalid("reason", "emergency.reason_required"));
    }
    let time_of_death = match kind {
        Disposition::Died => {
            let t = input.time_of_death.ok_or(AppError::invalid(
                "time_of_death",
                "emergency.time_of_death_required",
            ))?;
            if t > OffsetDateTime::now_utc() + Duration::minutes(5) {
                return Err(AppError::invalid(
                    "time_of_death",
                    "emergency.time_of_death_invalid",
                ));
            }
            Some(t)
        }
        Disposition::DeadOnArrival => input.time_of_death,
        _ => None,
    };
    let mut tx = app.facility_tx(facility).await?;
    if !visits::lock(&mut tx, facility, visit_id).await? {
        return Err(AppError::NotFound("visit.not_found"));
    }
    let a = repo::get_arrival(&mut tx, facility, visit_id)
        .await?
        .ok_or(AppError::NotFound("emergency.visit_not_found"))?;
    if a.disposition.is_some() {
        return Err(AppError::Conflict("emergency.disposition_recorded"));
    }
    let v = visits::get(&mut tx, facility, visit_id)
        .await?
        .ok_or(AppError::NotFound("visit.not_found"))?;
    let mut from = VisitStatus::parse(&v.status).unwrap_or(VisitStatus::Waiting);
    if !from.is_open() && from != VisitStatus::Skipped {
        return Err(AppError::Conflict("visit.closed"));
    }
    if kind.was_seen() {
        match (v.practitioner_id, input.practitioner_id) {
            (_, Some(id)) => {
                check_doctor(&mut tx, facility, id, "practitioner_id").await?;
                visits::set_practitioner_if_empty(&mut tx, facility, visit_id, id).await?;
            }
            (Some(_), None) => {}
            (None, None) => {
                return Err(AppError::invalid(
                    "practitioner_id",
                    "emergency.practitioner_required",
                ));
            }
        }
    }
    if kind.needs_diagnosis() {
        clinical::check_diagnosis(&mut tx, facility, visit_id).await?;
    }
    if !repo::set_disposition(
        &mut tx,
        facility,
        visit_id,
        &DispositionRow {
            disposition: kind.as_str(),
            destination: destination.as_deref(),
            reason: reason.as_deref(),
            time_of_death,
            note: note.as_deref(),
            by: p.user_id.0,
        },
    )
    .await?
    {
        return Err(AppError::Conflict("emergency.disposition_recorded"));
    }
    if kind.was_seen() && from != VisitStatus::InExam {
        if from == VisitStatus::Skipped {
            from = VisitStatus::Called;
            visits::set_status(&mut tx, facility, visit_id, "skipped", "called", None).await?;
        }
        visits::set_status(
            &mut tx,
            facility,
            visit_id,
            from.as_str(),
            VisitStatus::InExam.as_str(),
            None,
        )
        .await?;
        from = VisitStatus::InExam;
    }
    if !visits::set_status(
        &mut tx,
        facility,
        visit_id,
        from.as_str(),
        VisitStatus::Finished.as_str(),
        None,
    )
    .await?
    {
        return Err(AppError::Conflict("visit.changed"));
    }
    // A patient who left unseen has no encounter with a doctor to report.
    let submitted = if kind.was_seen() {
        clinical::on_finish(&mut tx, facility, visit_id).await?
    } else {
        None
    };
    let mut r = audit(
        meta,
        Some(p.user_id.0),
        Some(facility),
        "emergency.disposition.record",
        "visit",
    );
    r.resource_id = Some(visit_id.to_string());
    r.details = serde_json::json!({ "disposition": kind.as_str() });
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    let out = load(&mut tx, facility, visit_id, true).await?;
    tx.commit().await?;
    changed(
        app,
        facility,
        v.unit_id,
        visit_id,
        VisitStatus::Finished.as_str(),
    )
    .await;
    clinical::after_finish(app, facility, visit_id, submitted).await;
    Ok(out)
}
