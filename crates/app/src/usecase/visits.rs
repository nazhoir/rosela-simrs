// SPDX-License-Identifier: AGPL-3.0-or-later
//! Outpatient visits: registration at the desk, the day's list and
//! cancellation.

use super::{audit_for, lookup, validate};
use crate::dto::{NewVisit, Visit};
use crate::events::Event;
use crate::state::Tx;
use crate::{App, AppError, AppResult, RequestMeta};
use rosela_auth::authz::Principal;
use rosela_db::PgConnection;
use rosela_db::repo::core;
use rosela_db::repo::visit::{self as repo, VisitView};
use rosela_db::repo::{life_event, planning};
use rosela_domain::facility::UnitKind;
use rosela_domain::ids::FacilityId;
use rosela_domain::patient::Sex;
use rosela_domain::permission::codes;
use rosela_domain::visit::{Payer, VisitSource, VisitStatus, default_queue_prefix, queue_code};
use std::collections::HashMap;
use time::Date;
use uuid::Uuid;

/// Whole years between a birth date and a day.
pub fn age_on(birth: Date, day: Date) -> i32 {
    let mut years = day.year() - birth.year();
    if (day.month() as u8, day.day()) < (birth.month() as u8, birth.day()) {
        years -= 1;
    }
    years.max(0)
}

/// Whole months between a birth date and a day.
pub fn months_on(birth: Date, day: Date) -> i32 {
    let months = (day.year() - birth.year()) * 12 + i32::from(day.month() as u8)
        - i32::from(birth.month() as u8);
    (months - i32::from(day.day() < birth.day())).max(0)
}

pub(crate) fn visit_dto(v: VisitView) -> Visit {
    Visit {
        id: v.id,
        patient_id: v.patient_id,
        mrn: v.mrn,
        patient_name: v.patient_name,
        sex: Sex::parse(&v.sex).unwrap_or(Sex::Unknown),
        age_years: age_on(v.birth_date, v.visit_date),
        unit_id: v.unit_id,
        unit_name: v.unit_name,
        practitioner_id: v.practitioner_id,
        practitioner_name: v.practitioner_name,
        schedule_id: v.schedule_id,
        visit_date: v.visit_date,
        payer: Payer::parse(&v.payer).unwrap_or(Payer::SelfPay),
        queue_number: v.queue_number,
        queue_code: v.queue_code,
        status: VisitStatus::parse(&v.status).unwrap_or(VisitStatus::Waiting),
        source: VisitSource::parse(&v.source).unwrap_or(VisitSource::Desk),
        registered_at: v.registered_at,
        called_at: v.called_at,
        call_count: v.call_count,
        exam_started_at: v.exam_started_at,
        finished_at: v.finished_at,
        cancelled_reason: v.cancelled_reason,
    }
}

/// The visits with these ids, by id.
pub(crate) async fn by_id(
    tx: &mut Tx,
    facility: Uuid,
    ids: &[Uuid],
) -> AppResult<HashMap<Uuid, VisitView>> {
    let rows = repo::get_many(tx, facility, ids).await?;
    Ok(rows.into_iter().map(|v| (v.id, v)).collect())
}

/// Who registers a visit.
pub(crate) enum Registrar {
    Staff(Uuid),
    /// A paired kiosk (APM).
    Device(Uuid),
}

/// Registers a visit for today and gives out its queue number. Shared by
/// the registration desk and the self-service kiosk.
pub(crate) async fn register_in(
    tx: &mut Tx,
    facility: Uuid,
    input: &NewVisit,
    by: &Registrar,
) -> AppResult<VisitView> {
    rosela_db::repo::patient::get(tx, facility, input.patient_id)
        .await?
        .ok_or(AppError::NotFound("patient.not_found"))?;
    if life_event::died_at(tx, facility, input.patient_id)
        .await?
        .is_some()
    {
        return Err(AppError::Conflict("patient.deceased"));
    }
    let unit = core::get_unit(tx, facility, input.unit_id)
        .await?
        .filter(|u| u.is_active)
        .ok_or(AppError::NotFound("core.unit_not_found"))?;
    if unit.kind != UnitKind::Outpatient.as_str() {
        return Err(AppError::invalid("unit_id", "visit.unit_not_outpatient"));
    }
    let (day, weekday) = core::facility_today(tx, facility).await?;
    // Whoever had an appointment today takes the place it held.
    let appointment =
        planning::open_appointment(tx, facility, input.patient_id, unit.id, day).await?;
    if let Some(id) = appointment {
        planning::release(tx, facility, id).await?;
    }
    let mut practitioner = input.practitioner_id;
    if let Some(schedule_id) = input.schedule_id {
        let s = core::lock_schedule(tx, facility, schedule_id)
            .await?
            .filter(|s| s.is_active)
            .ok_or(AppError::NotFound("schedule.not_found"))?;
        if s.unit_id != unit.id || s.weekday != weekday {
            return Err(AppError::invalid("schedule_id", "visit.schedule_not_today"));
        }
        if let Some(quota) = s.quota
            && repo::count_on_schedule(tx, s.id, day).await? >= i64::from(quota)
        {
            return Err(AppError::Conflict("visit.quota_full"));
        }
        practitioner = Some(s.employee_id);
    }
    if let Some(id) = practitioner {
        core::get_employee(tx, facility, id)
            .await?
            .filter(|e| e.is_active && e.practitioner_kind.is_some())
            .ok_or(AppError::invalid(
                "practitioner_id",
                "visit.practitioner_invalid",
            ))?;
    }
    if repo::has_open_visit(tx, input.patient_id, unit.id, day).await? {
        return Err(AppError::Conflict("visit.already_registered"));
    }
    let (number, code) = take_number(tx, facility, &unit, day).await?;
    let (user, device, source) = match by {
        Registrar::Staff(u) => (Some(*u), None, VisitSource::Desk),
        Registrar::Device(d) => (None, Some(*d), VisitSource::Kiosk),
    };
    let row = repo::NewVisit {
        id: Uuid::now_v7(),
        facility_id: facility,
        patient_id: input.patient_id,
        unit_id: unit.id,
        practitioner_id: practitioner,
        schedule_id: input.schedule_id,
        visit_date: day,
        payer: input.payer.as_str().to_owned(),
        queue_number: number,
        queue_code: code,
        source: source.as_str().to_owned(),
        registered_by: user,
        registered_device: device,
    };
    repo::insert(tx, &row).await?;
    if let Some(id) = appointment {
        planning::mark_arrived(tx, id, row.patient_id, row.schedule_id, row.id).await?;
    }
    repo::get(tx, facility, row.id)
        .await?
        .ok_or(AppError::NotFound("visit.not_found"))
}

pub async fn register(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    input: &NewVisit,
) -> AppResult<Visit> {
    p.require(FacilityId(facility), codes::VISIT_MANAGE)?;
    let mut tx = app.facility_tx(facility).await?;
    let v = register_in(&mut tx, facility, input, &Registrar::Staff(p.user_id.0)).await?;
    let mut r = audit_for(meta, p, facility, "visit.visit.create", "visit", v.id);
    r.details = serde_json::json!({ "queue_code": v.queue_code, "unit_id": v.unit_id });
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    tx.commit().await?;
    app.events
        .to_facility_queue(facility, Event::queue_changed(v.unit_id, v.id, &v.status))
        .await;
    Ok(visit_dto(v))
}

/// Visits of one day (today by default), optionally of one unit or
/// practitioner.
pub async fn list(
    app: &App,
    p: &Principal,
    facility: Uuid,
    date: Option<Date>,
    unit_id: Option<Uuid>,
    practitioner_id: Option<Uuid>,
) -> AppResult<Vec<Visit>> {
    p.require(FacilityId(facility), codes::VISIT_READ)?;
    let mut tx = app.facility_tx(facility).await?;
    let day = lookup::day_or_today(&mut tx, facility, date).await?;
    Ok(
        repo::list_day(&mut tx, facility, day, unit_id, practitioner_id)
            .await?
            .into_iter()
            .map(visit_dto)
            .collect(),
    )
}

pub async fn get(app: &App, p: &Principal, facility: Uuid, id: Uuid) -> AppResult<Visit> {
    p.require(FacilityId(facility), codes::VISIT_READ)?;
    let mut tx = app.facility_tx(facility).await?;
    repo::get(&mut tx, facility, id)
        .await?
        .map(visit_dto)
        .ok_or(AppError::NotFound("visit.not_found"))
}

/// The latest visits of a patient.
pub async fn list_for_patient(
    app: &App,
    p: &Principal,
    facility: Uuid,
    patient_id: Uuid,
) -> AppResult<Vec<Visit>> {
    p.require(FacilityId(facility), codes::VISIT_READ)?;
    let mut tx = app.facility_tx(facility).await?;
    Ok(repo::list_for_patient(&mut tx, facility, patient_id, 50)
        .await?
        .into_iter()
        .map(visit_dto)
        .collect())
}

/// Cancels a visit that has not reached the doctor yet.
pub async fn cancel(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
    reason: &str,
) -> AppResult<Visit> {
    p.require(FacilityId(facility), codes::VISIT_MANAGE)?;
    let reason = validate::required("reason", reason, 300)?;
    let mut tx = app.facility_tx(facility).await?;
    let v = repo::get(&mut tx, facility, id)
        .await?
        .ok_or(AppError::NotFound("visit.not_found"))?;
    let status = VisitStatus::parse(&v.status).unwrap_or(VisitStatus::Waiting);
    status.check_move(VisitStatus::Cancelled)?;
    if !repo::set_status(
        &mut tx,
        facility,
        id,
        status.as_str(),
        VisitStatus::Cancelled.as_str(),
        Some(&reason),
    )
    .await?
    {
        return Err(AppError::Conflict("visit.changed"));
    }
    let mut r = audit_for(meta, p, facility, "visit.visit.cancel", "visit", id);
    crate::usecase::jkn::cancelled(&mut tx, facility, id, &reason).await?;
    r.reason = Some(reason);
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    let v = repo::get(&mut tx, facility, id)
        .await?
        .ok_or(AppError::NotFound("visit.not_found"))?;
    tx.commit().await?;
    app.events
        .to_facility_queue(facility, Event::queue_changed(v.unit_id, v.id, &v.status))
        .await;
    Ok(visit_dto(v))
}

/// The next queue number of a unit on a day, and its code.
pub(super) async fn take_number(
    tx: &mut PgConnection,
    facility: Uuid,
    unit: &core::UnitRow,
    day: Date,
) -> Result<(i32, String), rosela_db::sqlx::Error> {
    let number = repo::next_queue_number(tx, facility, unit.id, day).await?;
    let prefix = unit
        .queue_prefix
        .clone()
        .unwrap_or_else(|| default_queue_prefix(&unit.code));
    Ok((number, queue_code(&prefix, number)))
}

/// Records the start of the examination of a visit that is being closed
/// without it.
pub(super) async fn start_exam(
    tx: &mut Tx,
    facility: Uuid,
    id: Uuid,
    from: VisitStatus,
) -> AppResult<()> {
    let to = VisitStatus::InExam.as_str();
    repo::set_status(tx, facility, id, from.as_str(), to, None).await?;
    Ok(())
}

/// Finishes a visit, unless someone else changed it in the meantime.
pub(super) async fn close_visit(
    tx: &mut Tx,
    facility: Uuid,
    id: Uuid,
    from: VisitStatus,
) -> AppResult<()> {
    let to = VisitStatus::Finished.as_str();
    if repo::set_status(tx, facility, id, from.as_str(), to, None).await? {
        Ok(())
    } else {
        Err(AppError::Conflict("visit.changed"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use time::macros::date;

    #[test]
    fn ages() {
        assert_eq!(age_on(date!(1972 - 03 - 14), date!(2026 - 03 - 13)), 53);
        assert_eq!(age_on(date!(1972 - 03 - 14), date!(2026 - 03 - 14)), 54);
        assert_eq!(age_on(date!(2026 - 12 - 01), date!(2026 - 12 - 24)), 0);
    }
}
