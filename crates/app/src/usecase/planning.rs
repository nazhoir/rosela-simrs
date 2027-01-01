// SPDX-License-Identifier: AGPL-3.0-or-later
//! Appointments for a later day, and referrals from and to other facilities.
//!
//! An appointment holds a place in the quota of the doctor's schedule, like a
//! visit does. When the patient comes it becomes a visit with a queue number;
//! registering the patient at the desk or the kiosk without mentioning the
//! appointment does the same.

use super::visits::{Registrar, register_in, visit_dto};
use super::{audit_for, cashier, lookup, validate};
use crate::dto::{
    Appointment, AppointmentInput, AppointmentQuery, ArriveInput, NewVisit, PatientReferral,
    PatientReferralInput, PatientReferralQuery, Visit,
};
use crate::events::Event;
use crate::state::Tx;
use crate::{App, AppError, AppResult, RequestMeta};
use rosela_auth::authz::Principal;
use rosela_db::repo::planning::{
    self as repo, AppointmentFilter, AppointmentRow, NewAppointment, NewReferral, ReferralFilter,
    ReferralRow,
};
use rosela_db::repo::{core, life_event, patient, visit};
use rosela_domain::facility::UnitKind;
use rosela_domain::ids::FacilityId;
use rosela_domain::patient::normalize_phone;
use rosela_domain::permission::codes;
use rosela_domain::visit::{AppointmentStatus, Payer, ReferralDirection, ReferralKind, Transport};
use time::{Date, Duration};
use uuid::Uuid;

/// How far ahead an appointment can be made.
const DAYS_AHEAD: i64 = 366;

fn appointment_dto(a: AppointmentRow, today: Date) -> Appointment {
    let status = AppointmentStatus::parse(&a.status).unwrap_or(AppointmentStatus::Booked);
    Appointment {
        id: a.id,
        patient_id: a.patient_id,
        mrn: a.mrn,
        full_name: a.full_name,
        phone: a.phone,
        unit_id: a.unit_id,
        unit_name: a.unit_name,
        schedule_id: a.schedule_id,
        practitioner_id: a.practitioner_id,
        practitioner_name: a.practitioner_name,
        day: a.day,
        payer: Payer::parse(&a.payer).unwrap_or(Payer::SelfPay),
        note: a.note,
        status: if status == AppointmentStatus::Booked && a.day < today {
            AppointmentStatus::Absent
        } else {
            status
        },
        visit_id: a.visit_id,
        cancelled_reason: a.cancelled_reason,
        created_by_name: a.created_by_name,
        created_at: a.created_at,
    }
}

async fn one(tx: &mut Tx, facility: Uuid, id: Uuid) -> AppResult<AppointmentRow> {
    let filter = AppointmentFilter {
        id: Some(id),
        ..AppointmentFilter::default()
    };
    repo::appointments(tx, facility, &filter)
        .await?
        .pop()
        .ok_or(AppError::NotFound("visit.appointment_not_found"))
}

pub async fn list(
    app: &App,
    p: &Principal,
    facility: Uuid,
    q: &AppointmentQuery,
) -> AppResult<Vec<Appointment>> {
    p.require(FacilityId(facility), codes::VISIT_READ)?;
    let mut tx = app.facility_tx(facility).await?;
    let (today, _) = core::facility_today(&mut tx, facility).await?;
    let from = q.from.unwrap_or(today);
    let to = q.to.unwrap_or(from);
    if from > to {
        return Err(AppError::invalid("from", "stats.range_reversed"));
    }
    let filter = AppointmentFilter {
        id: None,
        from: Some(from),
        to: Some(to),
        unit_id: q.unit_id,
        q: q.q.as_deref().map(str::trim).filter(|q| !q.is_empty()),
    };
    let rows = repo::appointments(&mut tx, facility, &filter).await?;
    Ok(rows
        .into_iter()
        .map(|a| appointment_dto(a, today))
        .collect())
}

struct Checked {
    full_name: String,
    phone: Option<String>,
    practitioner_id: Option<Uuid>,
    note: Option<String>,
}

/// Checks who comes, where and when. `except` is the appointment being moved.
async fn check(
    tx: &mut Tx,
    facility: Uuid,
    input: &AppointmentInput,
    except: Uuid,
) -> AppResult<Checked> {
    let phone = match input.phone.as_deref().map(str::trim) {
        None | Some("") => None,
        Some(v) => Some(normalize_phone(v)?),
    };
    let full_name = match input.patient_id {
        Some(id) => {
            if life_event::died_at(tx, facility, id).await?.is_some() {
                return Err(AppError::Conflict("patient.deceased"));
            }
            patient::get(tx, facility, id)
                .await?
                .ok_or(AppError::NotFound("patient.not_found"))?
                .full_name
        }
        None => {
            let name = input.full_name.as_deref().unwrap_or_default();
            let name = validate::required("full_name", name, 200)?;
            // Nobody else can tell them that the doctor is away.
            if phone.is_none() {
                return Err(AppError::invalid("phone", "visit.appointment_phone"));
            }
            name
        }
    };
    let (today, _) = core::facility_today(tx, facility).await?;
    if input.day < today || input.day > today + Duration::days(DAYS_AHEAD) {
        return Err(AppError::invalid("day", "visit.appointment_day"));
    }
    let unit = core::get_unit(tx, facility, input.unit_id)
        .await?
        .filter(|u| u.is_active)
        .ok_or(AppError::NotFound("core.unit_not_found"))?;
    if unit.kind != UnitKind::Outpatient.as_str() {
        return Err(AppError::invalid("unit_id", "visit.unit_not_outpatient"));
    }
    let mut practitioner_id = input.practitioner_id;
    if let Some(id) = input.schedule_id {
        let s = core::lock_schedule(tx, facility, id)
            .await?
            .filter(|s| s.is_active)
            .ok_or(AppError::NotFound("schedule.not_found"))?;
        if s.unit_id != unit.id || s.weekday != i16::from(input.day.weekday().number_from_monday())
        {
            return Err(AppError::invalid(
                "schedule_id",
                "visit.appointment_schedule",
            ));
        }
        // The place it holds now does not count when it is moved.
        repo::release(tx, facility, except).await?;
        if let Some(quota) = s.quota
            && visit::count_on_schedule(tx, id, input.day).await? >= i64::from(quota)
        {
            return Err(AppError::Conflict("visit.quota_full"));
        }
        practitioner_id = Some(s.employee_id);
    } else if let Some(id) = practitioner_id {
        lookup::check_doctor(
            tx,
            facility,
            id,
            "practitioner_id",
            "visit.practitioner_invalid",
        )
        .await?;
    }
    if let Some(patient_id) = input.patient_id
        && repo::has_appointment(tx, patient_id, unit.id, input.day, except).await?
    {
        return Err(AppError::Conflict("visit.appointment_exists"));
    }
    Ok(Checked {
        full_name,
        phone,
        practitioner_id,
        note: validate::optional("note", input.note.as_deref(), 500)?,
    })
}

fn row<'a>(id: Uuid, input: &AppointmentInput, c: &'a Checked) -> NewAppointment<'a> {
    NewAppointment {
        id,
        patient_id: input.patient_id,
        full_name: &c.full_name,
        phone: c.phone.as_deref(),
        unit_id: input.unit_id,
        schedule_id: input.schedule_id,
        practitioner_id: c.practitioner_id,
        day: input.day,
        payer: input.payer.as_str(),
        note: c.note.as_deref(),
    }
}

pub async fn create(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    input: &AppointmentInput,
) -> AppResult<Appointment> {
    p.require(FacilityId(facility), codes::VISIT_MANAGE)?;
    let mut tx = app.facility_tx(facility).await?;
    let id = Uuid::now_v7();
    let checked = check(&mut tx, facility, input, id).await?;
    if !repo::insert_appointment(&mut tx, facility, &row(id, input, &checked), p.user_id.0).await? {
        return Err(AppError::Conflict("visit.appointment_exists"));
    }
    let r = audit_for(
        meta,
        p,
        facility,
        "visit.appointment.create",
        "appointment",
        id,
    );
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    saved(tx, facility, id).await
}

/// Moves an appointment to another day or doctor, or corrects it.
pub async fn update(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
    input: &AppointmentInput,
) -> AppResult<Appointment> {
    p.require(FacilityId(facility), codes::VISIT_MANAGE)?;
    let mut tx = app.facility_tx(facility).await?;
    one(&mut tx, facility, id).await?;
    let checked = check(&mut tx, facility, input, id).await?;
    if !repo::update_appointment(&mut tx, facility, &row(id, input, &checked)).await? {
        return Err(AppError::Conflict("visit.appointment_closed"));
    }
    let r = audit_for(
        meta,
        p,
        facility,
        "visit.appointment.update",
        "appointment",
        id,
    );
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    saved(tx, facility, id).await
}

async fn saved(mut tx: Tx, facility: Uuid, id: Uuid) -> AppResult<Appointment> {
    let (today, _) = core::facility_today(&mut tx, facility).await?;
    let a = one(&mut tx, facility, id).await?;
    tx.commit().await?;
    Ok(appointment_dto(a, today))
}

/// The patient is here: makes the visit and gives out the queue number.
pub async fn arrive(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
    input: &ArriveInput,
) -> AppResult<Visit> {
    p.require(FacilityId(facility), codes::VISIT_MANAGE)?;
    let mut tx = app.facility_tx(facility).await?;
    let a = one(&mut tx, facility, id).await?;
    let (today, _) = core::facility_today(&mut tx, facility).await?;
    if a.day != today {
        return Err(AppError::Conflict("visit.appointment_not_today"));
    }
    let patient_id = a
        .patient_id
        .or(input.patient_id)
        .ok_or(AppError::invalid("patient_id", "visit.appointment_patient"))?;
    if a.patient_id.is_none() {
        if repo::has_appointment(&mut tx, patient_id, a.unit_id, a.day, id).await? {
            return Err(AppError::Conflict("visit.appointment_exists"));
        }
        patient::get(&mut tx, facility, patient_id)
            .await?
            .ok_or(AppError::NotFound("patient.not_found"))?;
        let named = NewAppointment {
            id,
            patient_id: Some(patient_id),
            full_name: &a.full_name,
            phone: a.phone.as_deref(),
            unit_id: a.unit_id,
            schedule_id: a.schedule_id,
            practitioner_id: a.practitioner_id,
            day: a.day,
            payer: &a.payer,
            note: a.note.as_deref(),
        };
        repo::update_appointment(&mut tx, facility, &named).await?;
    }
    if a.status != AppointmentStatus::Booked.as_str() {
        return Err(AppError::Conflict("visit.appointment_closed"));
    }
    let new = NewVisit {
        patient_id,
        unit_id: a.unit_id,
        schedule_id: a.schedule_id,
        practitioner_id: a.practitioner_id,
        payer: Payer::parse(&a.payer).unwrap_or(Payer::SelfPay),
    };
    let v = register_in(&mut tx, facility, &new, &Registrar::Staff(p.user_id.0)).await?;
    let mut r = audit_for(meta, p, facility, "visit.visit.create", "visit", v.id);
    r.details = serde_json::json!({ "queue_code": v.queue_code, "appointment_id": id });
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    tx.commit().await?;
    app.events
        .to_facility_queue(facility, Event::queue_changed(v.unit_id, v.id, &v.status))
        .await;
    Ok(visit_dto(v))
}

pub async fn cancel(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
    reason: &str,
) -> AppResult<Appointment> {
    p.require(FacilityId(facility), codes::VISIT_MANAGE)?;
    let reason = validate::required("reason", reason, 500)?;
    let mut tx = app.facility_tx(facility).await?;
    one(&mut tx, facility, id).await?;
    if !repo::cancel_appointment(&mut tx, facility, id, &reason).await? {
        return Err(AppError::Conflict("visit.appointment_closed"));
    }
    let r = audit_for(
        meta,
        p,
        facility,
        "visit.appointment.cancel",
        "appointment",
        id,
    );
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    saved(tx, facility, id).await
}

// ----- referrals -----------------------------------------------------------------

fn referral_dto(r: ReferralRow) -> PatientReferral {
    PatientReferral {
        id: r.id,
        visit_id: r.visit_id,
        visit_date: r.visit_date,
        unit_name: r.unit_name,
        patient_id: r.patient_id,
        mrn: r.mrn,
        patient_name: r.patient_name,
        direction: ReferralDirection::parse(&r.direction).unwrap_or(ReferralDirection::In),
        number: r.number,
        referred_on: r.referred_on,
        other_facility: r.other_facility,
        other_address: r.other_address,
        other_doctor: r.other_doctor,
        kind: ReferralKind::parse(&r.kind).unwrap_or(ReferralKind::Other),
        diagnosis: r.diagnosis,
        reason: r.reason,
        transport: r.transport.as_deref().and_then(Transport::parse),
        recorded_by_name: r.recorded_by_name,
        recorded_at: r.recorded_at,
    }
}

pub async fn referrals(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    q: &PatientReferralQuery,
) -> AppResult<Vec<PatientReferral>> {
    p.require(FacilityId(facility), codes::REFERRAL_MANAGE)?;
    let mut tx = app.facility_tx(facility).await?;
    let (from, to) =
        lookup::period(&mut tx, facility, q.from, q.to, "stats.range_reversed").await?;
    let filter = ReferralFilter {
        from: Some(from),
        to: Some(to),
        direction: q.direction.map(ReferralDirection::as_str),
        ..ReferralFilter::default()
    };
    let rows = repo::referrals(&mut tx, facility, &filter).await?;
    // The list names patients with what is wrong with them.
    let mut r = super::audit(
        meta,
        Some(p.user_id.0),
        Some(facility),
        "visit.referral.list",
        "referral",
    );
    r.details = serde_json::json!({ "rows": rows.len() });
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    tx.commit().await?;
    Ok(rows.into_iter().map(referral_dto).collect())
}

pub async fn visit_referrals(
    app: &App,
    p: &Principal,
    facility: Uuid,
    visit_id: Uuid,
) -> AppResult<Vec<PatientReferral>> {
    p.require(FacilityId(facility), codes::REFERRAL_MANAGE)?;
    let mut tx = app.facility_tx(facility).await?;
    let filter = ReferralFilter {
        visit_id: Some(visit_id),
        ..ReferralFilter::default()
    };
    let rows = repo::referrals(&mut tx, facility, &filter).await?;
    Ok(rows.into_iter().map(referral_dto).collect())
}

pub async fn refer(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    visit_id: Uuid,
    input: &PatientReferralInput,
) -> AppResult<PatientReferral> {
    p.require(FacilityId(facility), codes::REFERRAL_MANAGE)?;
    let other_facility = validate::required("other_facility", &input.other_facility, 200)?;
    let other_address = validate::optional("other_address", input.other_address.as_deref(), 300)?;
    let other_doctor = validate::optional("other_doctor", input.other_doctor.as_deref(), 200)?;
    let diagnosis = validate::required("diagnosis", &input.diagnosis, 500)?;
    let reason = validate::optional("reason", input.reason.as_deref(), 1000)?;
    let mut number = validate::optional("number", input.number.as_deref(), 100)?;
    let mut tx = app.facility_tx(facility).await?;
    visit::get(&mut tx, facility, visit_id)
        .await?
        .ok_or(AppError::NotFound("visit.not_found"))?;
    let (today, _) = core::facility_today(&mut tx, facility).await?;
    let referred_on = input.referred_on.unwrap_or(today);
    if referred_on > today {
        return Err(AppError::invalid("referred_on", "visit.referral_day"));
    }
    if input.direction == ReferralDirection::Out {
        number = Some(cashier::number(&mut tx, facility, "RJ").await?);
    }
    let id = Uuid::now_v7();
    let new = NewReferral {
        id,
        visit_id,
        direction: input.direction.as_str(),
        number: number.as_deref(),
        referred_on,
        other_facility: &other_facility,
        other_address: other_address.as_deref(),
        other_doctor: other_doctor.as_deref(),
        kind: input.kind.as_str(),
        diagnosis: &diagnosis,
        reason: reason.as_deref(),
        transport: input.transport.map(Transport::as_str),
    };
    if !repo::insert_referral(&mut tx, facility, &new, p.user_id.0).await? {
        return Err(AppError::Conflict("visit.referral_exists"));
    }
    let mut r = audit_for(meta, p, facility, "visit.referral.create", "referral", id);
    r.details = serde_json::json!({ "visit_id": visit_id, "direction": input.direction });
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    let filter = ReferralFilter {
        id: Some(id),
        ..ReferralFilter::default()
    };
    let saved = repo::referrals(&mut tx, facility, &filter)
        .await?
        .pop()
        .ok_or(AppError::NotFound("visit.referral_not_found"))?;
    tx.commit().await?;
    Ok(referral_dto(saved))
}

/// Takes back a referral recorded by mistake.
pub async fn void_referral(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
    reason: &str,
) -> AppResult<()> {
    p.require(FacilityId(facility), codes::REFERRAL_MANAGE)?;
    let reason = validate::required("reason", reason, 500)?;
    let mut tx = app.facility_tx(facility).await?;
    if !repo::void_referral(&mut tx, facility, id, &reason, p.user_id.0).await? {
        return Err(AppError::NotFound("visit.referral_not_found"));
    }
    let r = audit_for(meta, p, facility, "visit.referral.void", "referral", id);
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    tx.commit().await?;
    Ok(())
}
