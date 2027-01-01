// SPDX-License-Identifier: AGPL-3.0-or-later
//! The polyclinic queue: triage with vital signs, calling, skipping and the
//! start and end of the examination; and what the queue display and the
//! self-service kiosk (APM) may see and do.

use super::{audit, audit_for, validate};
use crate::dto::{
    BoardTicket, BoardUnit, DeviceKind, DeviceSelf, KioskIdentify, KioskPatient, KioskSchedule,
    KioskService, KioskTicket, KioskVisitRequest, NewVisit, QueueEntry, Visit, VitalSigns,
    VitalSignsInput,
};
use crate::events::Event;
use crate::state::Tx;
use crate::usecase::visits::{Registrar, register_in, visit_dto};
use crate::{App, AppError, AppResult, RequestMeta};
use rosela_auth::authz::Principal;
use rosela_db::repo::emr::{self, VitalSignRow};
use rosela_db::repo::visit::{self as repo, VisitView};
use rosela_db::repo::{core, patient};
use rosela_domain::emr::{body_mass_index, check_vital};
use rosela_domain::facility::UnitKind;
use rosela_domain::ids::FacilityId;
use rosela_domain::nik::Nik;
use rosela_domain::patient::normalize_mrn;
use rosela_domain::permission::codes;
use rosela_domain::visit::{Payer, VisitStatus, public_initials};
use rust_decimal::Decimal;
use rust_decimal::prelude::ToPrimitive;
use std::collections::HashMap;
use uuid::Uuid;

pub(crate) fn vitals_dto(v: VitalSignRow, current: bool) -> VitalSigns {
    let bmi = match (v.weight, v.height) {
        (Some(w), Some(h)) => body_mass_index(w.to_f64().unwrap_or(0.0), h.to_f64().unwrap_or(0.0)),
        _ => None,
    };
    VitalSigns {
        id: v.id,
        visit_id: v.visit_id,
        systolic: v.systolic,
        diastolic: v.diastolic,
        pulse: v.pulse,
        respiratory_rate: v.respiratory_rate,
        temperature: v.temperature,
        oxygen_saturation: v.oxygen_saturation,
        weight: v.weight,
        height: v.height,
        bmi,
        pain_score: v.pain_score,
        note: v.note,
        recorded_at: v.recorded_at,
        recorded_by_name: v.recorded_by_name,
        is_current: current,
    }
}

/// The open visits of one polyclinic today, in queue order, with their
/// current vital signs for those who may read the medical record.
pub async fn list(
    app: &App,
    p: &Principal,
    facility: Uuid,
    unit_id: Uuid,
    practitioner_id: Option<Uuid>,
) -> AppResult<Vec<QueueEntry>> {
    let f = FacilityId(facility);
    p.require(f, codes::VISIT_READ)?;
    let mut tx = app.facility_tx(facility).await?;
    let (day, _) = core::facility_today(&mut tx, facility).await?;
    let visits = repo::list_day(&mut tx, facility, day, Some(unit_id), practitioner_id).await?;
    let mut vitals: HashMap<Uuid, VitalSignRow> = if p.can(f, codes::EMR_READ) {
        emr::current_vitals_of_day(&mut tx, facility, day)
            .await?
            .into_iter()
            .map(|v| (v.visit_id, v))
            .collect()
    } else {
        HashMap::new()
    };
    Ok(visits
        .into_iter()
        .map(|v| QueueEntry {
            vitals: vitals.remove(&v.id).map(|x| vitals_dto(x, true)),
            visit: visit_dto(v),
        })
        .collect())
}

fn decimal(field: &'static str, value: Option<Decimal>) -> AppResult<Option<Decimal>> {
    check_vital(field, value.and_then(|v| v.to_f64()))?;
    Ok(value.map(|v| v.round_dp(1)))
}

fn small(field: &'static str, value: Option<i16>) -> AppResult<Option<i16>> {
    check_vital(field, value.map(f64::from))?;
    Ok(value)
}

/// Records vital signs. A waiting patient becomes ready for the doctor.
pub async fn record_vitals(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    visit_id: Uuid,
    input: &VitalSignsInput,
) -> AppResult<VitalSigns> {
    p.require(FacilityId(facility), codes::VITAL_RECORD)?;
    let mut tx = app.facility_tx(facility).await?;
    // One triage entry at a time per visit, so exactly one stays current.
    if !repo::lock(&mut tx, facility, visit_id).await? {
        return Err(AppError::NotFound("visit.not_found"));
    }
    let v = repo::get(&mut tx, facility, visit_id)
        .await?
        .ok_or(AppError::NotFound("visit.not_found"))?;
    let status = VisitStatus::parse(&v.status).unwrap_or(VisitStatus::Waiting);
    if !status.is_open() {
        return Err(AppError::Conflict("visit.closed"));
    }
    let row = VitalSignRow {
        id: Uuid::now_v7(),
        facility_id: facility,
        visit_id,
        patient_id: v.patient_id,
        systolic: small("systolic", input.systolic)?,
        diastolic: small("diastolic", input.diastolic)?,
        pulse: small("pulse", input.pulse)?,
        respiratory_rate: small("respiratory_rate", input.respiratory_rate)?,
        temperature: decimal("temperature", input.temperature)?,
        oxygen_saturation: small("oxygen_saturation", input.oxygen_saturation)?,
        weight: decimal("weight", input.weight)?,
        height: decimal("height", input.height)?,
        pain_score: small("pain_score", input.pain_score)?,
        note: validate::optional("note", input.note.as_deref(), 1000)?,
        recorded_at: time::OffsetDateTime::now_utc(),
        recorded_by: p.user_id.0,
        recorded_by_name: String::new(),
    };
    let measured = [
        row.systolic.is_some(),
        row.diastolic.is_some(),
        row.pulse.is_some(),
        row.respiratory_rate.is_some(),
        row.temperature.is_some(),
        row.oxygen_saturation.is_some(),
        row.weight.is_some(),
        row.height.is_some(),
        row.pain_score.is_some(),
    ];
    if !measured.contains(&true) {
        return Err(AppError::invalid("systolic", "emr.vitals_empty"));
    }
    if row.systolic.is_some() != row.diastolic.is_some() {
        return Err(AppError::invalid(
            "diastolic",
            "emr.blood_pressure_incomplete",
        ));
    }
    emr::insert_vitals(&mut tx, &row).await?;
    if status == VisitStatus::Waiting {
        repo::set_status(
            &mut tx,
            facility,
            visit_id,
            status.as_str(),
            VisitStatus::Ready.as_str(),
            None,
        )
        .await?;
    }
    let r = audit_for(meta, p, facility, "emr.vital.record", "visit", visit_id);
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    let saved = emr::vitals_of_visit(&mut tx, facility, visit_id)
        .await?
        .into_iter()
        .next()
        .ok_or(AppError::NotFound("visit.not_found"))?;
    tx.commit().await?;
    app.events
        .to_facility_queue(
            facility,
            Event::queue_changed(v.unit_id, visit_id, VisitStatus::Ready.as_str()),
        )
        .await;
    Ok(vitals_dto(saved, true))
}

/// Every vital sign entry of a visit, newest first.
pub async fn list_vitals(
    app: &App,
    p: &Principal,
    facility: Uuid,
    visit_id: Uuid,
) -> AppResult<Vec<VitalSigns>> {
    p.require(FacilityId(facility), codes::EMR_READ)?;
    let mut tx = app.facility_tx(facility).await?;
    let rows = emr::vitals_of_visit(&mut tx, facility, visit_id).await?;
    Ok(rows
        .into_iter()
        .enumerate()
        .map(|(i, v)| vitals_dto(v, i == 0))
        .collect())
}

/// A queue step that a nurse or doctor takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    Call,
    Skip,
    Start,
    Finish,
}

impl Step {
    fn target(self) -> VisitStatus {
        match self {
            Step::Call => VisitStatus::Called,
            Step::Skip => VisitStatus::Skipped,
            Step::Start => VisitStatus::InExam,
            Step::Finish => VisitStatus::Finished,
        }
    }

    fn action(self) -> &'static str {
        match self {
            Step::Call => "visit.queue.call",
            Step::Skip => "visit.queue.skip",
            Step::Start => "visit.queue.start",
            Step::Finish => "visit.queue.finish",
        }
    }
}

pub(crate) async fn publish_step(app: &App, facility: Uuid, v: &VisitView, step: Step) {
    app.events
        .to_facility_queue(
            facility,
            Event::queue_changed(v.unit_id, v.id, step.target().as_str()),
        )
        .await;
    if step == Step::Call {
        app.events
            .to_facility_queue(
                facility,
                Event::queue_called(
                    v.unit_id,
                    &v.unit_name,
                    &v.queue_code,
                    &public_initials(&v.patient_name),
                    &v.unit_call_voice,
                ),
            )
            .await;
    }
}

/// Moves a visit one step through the queue.
pub async fn step(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    visit_id: Uuid,
    step: Step,
) -> AppResult<Visit> {
    p.require(FacilityId(facility), codes::QUEUE_MANAGE)?;
    let tx = app.facility_tx(facility).await?;
    advance(app, meta, p, facility, tx, visit_id, step).await
}

async fn advance(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    mut tx: Tx,
    visit_id: Uuid,
    step: Step,
) -> AppResult<Visit> {
    let v = repo::get(&mut tx, facility, visit_id)
        .await?
        .ok_or(AppError::NotFound("visit.not_found"))?;
    let from = VisitStatus::parse(&v.status).unwrap_or(VisitStatus::Waiting);
    from.check_move(step.target())?;
    if step == Step::Finish {
        crate::usecase::clinical::check_can_finish(&mut tx, facility, visit_id).await?;
    }
    if !repo::set_status(
        &mut tx,
        facility,
        visit_id,
        from.as_str(),
        step.target().as_str(),
        None,
    )
    .await?
    {
        return Err(AppError::Conflict("visit.changed"));
    }
    if step.target() == VisitStatus::InExam {
        crate::usecase::jkn::step(
            &mut tx,
            facility,
            visit_id,
            rosela_domain::jkn::task::DOCTOR_START,
        )
        .await?;
    }
    let submitted = if step == Step::Finish {
        crate::usecase::clinical::on_finish(&mut tx, facility, visit_id).await?
    } else {
        None
    };
    let r = audit_for(meta, p, facility, step.action(), "visit", visit_id);
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    let v = repo::get(&mut tx, facility, visit_id)
        .await?
        .ok_or(AppError::NotFound("visit.not_found"))?;
    tx.commit().await?;
    publish_step(app, facility, &v, step).await;
    if step == Step::Finish {
        crate::usecase::clinical::after_finish(app, facility, visit_id, submitted).await;
    }
    Ok(visit_dto(v))
}

/// Calls the next patient of a polyclinic (and practitioner): the first who
/// is ready for the doctor, otherwise the first who is still waiting. The
/// visit stays locked until it is called, so two people pressing at the same
/// moment call two patients.
pub async fn call_next(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    unit_id: Uuid,
    practitioner_id: Option<Uuid>,
) -> AppResult<Visit> {
    p.require(FacilityId(facility), codes::QUEUE_MANAGE)?;
    let mut tx = app.facility_tx(facility).await?;
    let (day, _) = core::facility_today(&mut tx, facility).await?;
    let id = repo::lock_next(&mut tx, facility, unit_id, day, practitioner_id)
        .await?
        .ok_or(AppError::NotFound("queue.empty"))?;
    advance(app, meta, p, facility, tx, id, Step::Call).await
}

// ----- devices -----------------------------------------------------------------

pub(crate) fn require_kind(d: &DeviceSelf, kind: DeviceKind) -> AppResult<()> {
    if d.kind == kind {
        Ok(())
    } else {
        Err(AppError::Forbidden {
            permission: format!("device.{}", kind.as_str()),
        })
    }
}

/// Only a paired queue display may call this.
pub(crate) fn require_display(d: &DeviceSelf) -> AppResult<()> {
    require_kind(d, DeviceKind::QueueDisplay)
}

/// What the queue display shows: per polyclinic and service unit the number
/// called last and the next ones, with initials only.
pub async fn board(app: &App, d: &DeviceSelf) -> AppResult<Vec<BoardUnit>> {
    require_kind(d, DeviceKind::QueueDisplay)?;
    let facility = d.facility_id;
    let mut tx = app.facility_tx(facility).await?;
    let (day, _) = core::facility_today(&mut tx, facility).await?;
    let units = core::list_units(&mut tx, facility).await?;
    let visits = repo::list_day(&mut tx, facility, day, None, None).await?;
    let ticket = |v: &VisitView| BoardTicket {
        queue_code: v.queue_code.clone(),
        initials: public_initials(&v.patient_name),
    };
    let mut board: Vec<BoardUnit> = units
        .iter()
        .filter(|u| u.is_active && u.kind == UnitKind::Outpatient.as_str() && d.serves(u.id))
        .map(|u| {
            let mine: Vec<&VisitView> = visits.iter().filter(|v| v.unit_id == u.id).collect();
            let calling = mine
                .iter()
                .filter(|v| v.status == "called" || v.status == "in_exam")
                .max_by_key(|v| v.called_at)
                .map(|v| ticket(v));
            let queued: Vec<&&VisitView> = mine
                .iter()
                .filter(|v| v.status == "waiting" || v.status == "ready")
                .collect();
            BoardUnit {
                unit_id: u.id,
                unit_name: u.name.clone(),
                calling,
                next: queued.iter().take(5).map(|v| ticket(v)).collect(),
                waiting: queued.len() as i64,
            }
        })
        .collect();
    // Then the cashier, pharmacy and laboratory numbers.
    board.extend(crate::usecase::tickets::board_units(&mut tx, d, &units, day).await?);
    tx.commit().await?;
    Ok(board)
}

/// Polyclinics with a schedule today, as the kiosk offers them.
pub async fn kiosk_services(app: &App, d: &DeviceSelf) -> AppResult<Vec<KioskService>> {
    require_kind(d, DeviceKind::Kiosk)?;
    let facility = d.facility_id;
    let mut tx = app.facility_tx(facility).await?;
    let (day, weekday) = core::facility_today(&mut tx, facility).await?;
    let schedules = core::list_schedules(&mut tx, facility, Some(weekday), day).await?;
    let mut out: Vec<KioskService> = Vec::new();
    for s in schedules
        .into_iter()
        .filter(|s| s.is_active && s.employee_active && d.serves(s.unit_id))
    {
        let item = KioskSchedule {
            schedule_id: s.id,
            practitioner_name: s.employee_name,
            starts_at: s.starts_at,
            ends_at: s.ends_at,
            remaining: s.quota.map(|q| (i64::from(q) - s.booked).max(0)),
        };
        match out.iter_mut().find(|x| x.unit_id == s.unit_id) {
            Some(service) => service.schedules.push(item),
            None => out.push(KioskService {
                unit_id: s.unit_id,
                unit_name: s.unit_name,
                schedules: vec![item],
            }),
        }
    }
    Ok(out)
}

/// Finds a returning patient by record number or NIK together with the
/// birth date. A wrong pair and an unknown patient look the same, and each
/// kiosk may try only a few times a minute.
async fn identify_in(
    app: &App,
    tx: &mut crate::state::Tx,
    d: &DeviceSelf,
    identifier: &str,
    birth_date: time::Date,
) -> AppResult<patient::PatientRow> {
    let key = format!("kiosk:{}", d.id);
    if !app.limiter.hit(&key, 20, 60).await? {
        return Err(AppError::RateLimited);
    }
    let id = identifier.trim();
    let (mrn, nik) = match Nik::parse(id) {
        Ok(n) => (None, Some(n.as_str().to_owned())),
        Err(_) => (normalize_mrn(id), None),
    };
    if mrn.is_none() && nik.is_none() {
        return Err(AppError::NotFound("kiosk.patient_not_found"));
    }
    patient::find_by_identifier(tx, d.facility_id, mrn.as_deref(), nik.as_deref())
        .await?
        .filter(|p| p.birth_date == birth_date)
        .ok_or(AppError::NotFound("kiosk.patient_not_found"))
}

pub async fn kiosk_identify(
    app: &App,
    d: &DeviceSelf,
    input: &KioskIdentify,
) -> AppResult<KioskPatient> {
    require_kind(d, DeviceKind::Kiosk)?;
    let mut tx = app.facility_tx(d.facility_id).await?;
    let p = identify_in(app, &mut tx, d, &input.identifier, input.birth_date).await?;
    tx.commit().await?;
    Ok(KioskPatient {
        initials: public_initials(&p.full_name),
        mrn: p.mrn,
    })
}

/// A returning patient takes a queue number at the kiosk.
pub async fn kiosk_register(
    app: &App,
    meta: &RequestMeta,
    d: &DeviceSelf,
    input: &KioskVisitRequest,
) -> AppResult<KioskTicket> {
    require_kind(d, DeviceKind::Kiosk)?;
    if !d.serves(input.unit_id) {
        return Err(AppError::invalid("unit_id", "kiosk.unit_not_served"));
    }
    let facility = d.facility_id;
    let mut tx = app.facility_tx(facility).await?;
    let p = identify_in(app, &mut tx, d, &input.identifier, input.birth_date).await?;
    let v = register_in(
        &mut tx,
        facility,
        &NewVisit {
            patient_id: p.id,
            unit_id: input.unit_id,
            schedule_id: input.schedule_id,
            practitioner_id: None,
            payer: Payer::SelfPay,
        },
        &Registrar::Device(d.id),
    )
    .await?;
    let mut r = audit(meta, None, Some(facility), "visit.visit.create", "visit");
    r.resource_id = Some(v.id.to_string());
    r.details = serde_json::json!({ "queue_code": v.queue_code, "device_id": d.id });
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    let ahead = repo::list_day(&mut tx, facility, v.visit_date, Some(v.unit_id), None)
        .await?
        .iter()
        .filter(|x| {
            x.queue_number < v.queue_number && (x.status == "waiting" || x.status == "ready")
        })
        .count() as i64;
    tx.commit().await?;
    app.events
        .to_facility_queue(
            facility,
            Event::queue_changed(v.unit_id, v.id, VisitStatus::Waiting.as_str()),
        )
        .await;
    Ok(KioskTicket {
        queue_code: v.queue_code,
        unit_name: v.unit_name,
        practitioner_name: v.practitioner_name,
        initials: public_initials(&p.full_name),
        mrn: p.mrn,
        visit_date: v.visit_date,
        ahead,
    })
}

/// Live queue events of a facility for staff screens.
pub async fn subscribe_staff(
    app: &App,
    p: &Principal,
    facility: Uuid,
) -> AppResult<crate::events::Subscription> {
    p.require(FacilityId(facility), codes::VISIT_READ)?;
    Ok(app.events.subscribe_facility_queue(facility).await?)
}

/// Live queue events for a queue display. They carry numbers and initials
/// only.
pub async fn subscribe_display(
    app: &App,
    d: &DeviceSelf,
) -> AppResult<crate::events::Subscription> {
    require_kind(d, DeviceKind::QueueDisplay)?;
    Ok(app.events.subscribe_facility_queue(d.facility_id).await?)
}
