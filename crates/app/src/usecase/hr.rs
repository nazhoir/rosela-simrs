// SPDX-License-Identifier: AGPL-3.0-or-later
//! Human resources basics: shifts, the duty roster, clocking in and out
//! through one's own account, leave requests and their approval, and the
//! monthly attendance recap.
//!
//! Self-service works for an account linked to an employee record of the
//! facility. Lateness and leaving early are worked out against the shift
//! on the roster for the day; without a rostered shift neither applies.

use super::{audit, validate};
use crate::dto::{
    AnnualLeaveBalance, Attendance, AttendanceCorrection, AttendanceRecap, ClockInput,
    DayRangeQuery, HrSettings, Leave, LeaveDecision, LeaveInput, LeaveQuery, MyAttendance,
    RecapQuery, RecapRow, Roster, RosterEntry, RosterInput, Shift, ShiftInput, StaffMember,
};
use crate::state::Tx;
use crate::{App, AppError, AppResult, RequestMeta};
use rosela_auth::authz::Principal;
use rosela_db::repo::hr::{self as repo, AttendanceRow, EmployeeRow, LeaveRow, NewLeave, ShiftRow};
use rosela_db::repo::{core, emr};
use rosela_domain::hr::{self as domain, ClockSource, LeaveKind, LeaveStatus};
use rosela_domain::ids::FacilityId;
use rosela_domain::permission::codes;
use serde_json::json;
use std::collections::{BTreeMap, BTreeSet};
use time::{Date, Duration, Month};
use uuid::Uuid;

/// The longest period of the roster and attendance lists.
const MAX_RANGE_DAYS: i64 = 62;

fn shift_dto(s: ShiftRow) -> Shift {
    Shift {
        id: s.id,
        code: s.code,
        name: s.name,
        starts_at: s.starts_at,
        ends_at: s.ends_at,
        grace_minutes: s.grace_minutes,
        is_active: s.is_active,
    }
}

fn staff_dto(e: EmployeeRow) -> StaffMember {
    StaffMember {
        id: e.id,
        employee_number: e.employee_number,
        full_name: e.full_name,
        profession: e.profession,
    }
}

fn attendance_dto(a: AttendanceRow) -> Attendance {
    Attendance {
        id: a.id,
        employee_id: a.employee_id,
        employee_name: a.employee_name,
        day: a.day,
        shift_id: a.shift_id,
        shift_code: a.shift_code,
        clock_in_at: a.clock_in_at,
        clock_out_at: a.clock_out_at,
        late_minutes: a.late_minutes,
        early_minutes: a.early_minutes,
        source: ClockSource::parse(&a.source).unwrap_or(ClockSource::Web),
        note: a.note,
        correction: a.correction,
    }
}

fn leave_dto(l: LeaveRow) -> Leave {
    Leave {
        id: l.id,
        employee_id: l.employee_id,
        employee_name: l.employee_name,
        kind: LeaveKind::parse(&l.kind).unwrap_or(LeaveKind::Other),
        first_day: l.first_day,
        last_day: l.last_day,
        days: l.days,
        reason: l.reason,
        status: LeaveStatus::parse(&l.status).unwrap_or(LeaveStatus::Pending),
        requested_at: l.requested_at,
        decided_by_name: l.decided_by_name,
        decided_at: l.decided_at,
        decision_note: l.decision_note,
    }
}

pub async fn settings(app: &App, p: &Principal, facility: Uuid) -> AppResult<HrSettings> {
    p.require(FacilityId(facility), codes::HR_READ)?;
    let mut tx = app.facility_tx(facility).await?;
    Ok(HrSettings {
        annual_leave_days: repo::annual_leave_days(&mut tx, facility).await?,
    })
}

pub async fn save_settings(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    input: &HrSettings,
) -> AppResult<HrSettings> {
    p.require(FacilityId(facility), codes::LEAVE_APPROVE)?;
    if !(0..=60).contains(&input.annual_leave_days) {
        return Err(AppError::invalid(
            "annual_leave_days",
            "hr.annual_leave_days_invalid",
        ));
    }
    let mut tx = app.facility_tx(facility).await?;
    repo::set_annual_leave_days(&mut tx, facility, input.annual_leave_days, p.user_id.0).await?;
    let mut r = audit(
        meta,
        Some(p.user_id.0),
        Some(facility),
        "hr.setting.update",
        "facility",
    );
    r.resource_id = Some(facility.to_string());
    r.details = json!({ "annual_leave_days": input.annual_leave_days });
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    tx.commit().await?;
    Ok(HrSettings {
        annual_leave_days: input.annual_leave_days,
    })
}

pub async fn shifts(app: &App, p: &Principal, facility: Uuid) -> AppResult<Vec<Shift>> {
    let f = FacilityId(facility);
    if !p.can(f, codes::HR_READ) {
        p.require(f, codes::HR_RECORD)?;
    }
    let mut tx = app.facility_tx(facility).await?;
    Ok(repo::shifts(&mut tx, facility)
        .await?
        .into_iter()
        .map(shift_dto)
        .collect())
}

pub async fn save_shift(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Option<Uuid>,
    input: &ShiftInput,
) -> AppResult<Shift> {
    p.require(FacilityId(facility), codes::ROSTER_MANAGE)?;
    let code =
        domain::check_shift_code(&input.code).map_err(|e| AppError::invalid("code", e.code()))?;
    let name = validate::required("name", &input.name, 60)?;
    if input.starts_at == input.ends_at {
        return Err(AppError::invalid("ends_at", "hr.shift_times_invalid"));
    }
    if !(0..=120).contains(&input.grace_minutes) {
        return Err(AppError::invalid("grace_minutes", "hr.grace_invalid"));
    }
    let mut tx = app.facility_tx(facility).await?;
    if let Some(id) = id {
        repo::get_shift(&mut tx, facility, id)
            .await?
            .ok_or(AppError::NotFound("hr.shift_not_found"))?;
    }
    let row = ShiftRow {
        id: id.unwrap_or_else(Uuid::now_v7),
        facility_id: facility,
        code,
        name,
        starts_at: input.starts_at,
        ends_at: input.ends_at,
        grace_minutes: input.grace_minutes,
        is_active: input.is_active,
    };
    if !repo::save_shift(&mut tx, &row).await? {
        return Err(AppError::invalid("code", "hr.shift_code_taken"));
    }
    let mut r = audit(
        meta,
        Some(p.user_id.0),
        Some(facility),
        "hr.shift.save",
        "shift",
    );
    r.resource_id = Some(row.id.to_string());
    r.details = json!({ "code": row.code });
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    tx.commit().await?;
    Ok(shift_dto(row))
}

async fn range(tx: &mut Tx, facility: Uuid, q: &DayRangeQuery) -> AppResult<(Date, Date)> {
    let today = core::facility_today(tx, facility).await?.0;
    let from = q.from.unwrap_or(today);
    let to = q.to.unwrap_or(from + Duration::days(6));
    if from > to {
        return Err(AppError::invalid("from", "stats.range_reversed"));
    }
    if (to - from).whole_days() > MAX_RANGE_DAYS {
        return Err(AppError::invalid("to", "hr.range_too_long"));
    }
    Ok((from, to))
}

pub async fn roster(
    app: &App,
    p: &Principal,
    facility: Uuid,
    q: &DayRangeQuery,
) -> AppResult<Roster> {
    p.require(FacilityId(facility), codes::HR_READ)?;
    let mut tx = app.facility_tx(facility).await?;
    let (from, to) = range(&mut tx, facility, q).await?;
    let shifts = repo::shifts(&mut tx, facility).await?;
    let staff = repo::active_employees(&mut tx, facility).await?;
    let entries = repo::roster(&mut tx, facility, from, to, q.employee_id).await?;
    let leave: Vec<Leave> = repo::leaves(&mut tx, facility, Some("approved"), q.employee_id)
        .await?
        .into_iter()
        .filter(|l| l.first_day <= to && l.last_day >= from)
        .map(leave_dto)
        .collect();
    Ok(Roster {
        from,
        to,
        shifts: shifts.into_iter().map(shift_dto).collect(),
        staff: staff
            .into_iter()
            .filter(|e| q.employee_id.is_none_or(|id| id == e.id))
            .map(staff_dto)
            .collect(),
        entries: entries
            .into_iter()
            .map(|r| RosterEntry {
                employee_id: r.employee_id,
                day: r.day,
                shift_id: Some(r.shift_id),
            })
            .collect(),
        leave,
    })
}

/// Sets or clears roster entries, all or none.
pub async fn set_roster(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    input: &RosterInput,
) -> AppResult<()> {
    p.require(FacilityId(facility), codes::ROSTER_MANAGE)?;
    if input.entries.is_empty() || input.entries.len() > 2000 {
        return Err(AppError::invalid("entries", "hr.roster_entries_invalid"));
    }
    let mut tx = app.facility_tx(facility).await?;
    let shifts: BTreeMap<Uuid, ShiftRow> = repo::shifts(&mut tx, facility)
        .await?
        .into_iter()
        .map(|s| (s.id, s))
        .collect();
    let staff: BTreeSet<Uuid> = repo::active_employees(&mut tx, facility)
        .await?
        .into_iter()
        .map(|e| e.id)
        .collect();
    for e in &input.entries {
        if !staff.contains(&e.employee_id) {
            return Err(AppError::invalid("employee_id", "hr.employee_not_found"));
        }
        if let Some(s) = e.shift_id
            && !shifts.get(&s).is_some_and(|s| s.is_active)
        {
            return Err(AppError::invalid("shift_id", "hr.shift_not_found"));
        }
        repo::set_roster(
            &mut tx,
            facility,
            e.employee_id,
            e.day,
            e.shift_id,
            p.user_id.0,
        )
        .await?;
    }
    let mut r = audit(
        meta,
        Some(p.user_id.0),
        Some(facility),
        "hr.roster.update",
        "facility",
    );
    r.resource_id = Some(facility.to_string());
    r.details = json!({ "entries": input.entries.len() });
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    tx.commit().await?;
    Ok(())
}

async fn me(tx: &mut Tx, p: &Principal, facility: Uuid) -> AppResult<EmployeeRow> {
    p.require(FacilityId(facility), codes::HR_RECORD)?;
    let (id, ..) = emr::employee_of_user(tx, facility, p.user_id.0)
        .await?
        .ok_or(AppError::Conflict("hr.no_employee"))?;
    repo::employee(tx, facility, id)
        .await?
        .ok_or(AppError::Conflict("hr.no_employee"))
}

async fn balance(
    tx: &mut Tx,
    facility: Uuid,
    employee: Uuid,
    year: i32,
) -> AppResult<AnnualLeaveBalance> {
    let entitlement = repo::annual_leave_days(tx, facility).await?;
    let (approved, pending) = repo::annual_used(tx, employee, year).await?;
    Ok(AnnualLeaveBalance {
        year,
        entitlement,
        approved,
        pending,
        remaining: i64::from(entitlement) - approved - pending,
    })
}

pub async fn my_attendance(app: &App, p: &Principal, facility: Uuid) -> AppResult<MyAttendance> {
    let mut tx = app.facility_tx(facility).await?;
    let e = me(&mut tx, p, facility).await?;
    let today = core::facility_today(&mut tx, facility).await?.0;
    let shifts: Vec<ShiftRow> = repo::shifts(&mut tx, facility).await?;
    let roster = repo::roster(
        &mut tx,
        facility,
        today,
        today + Duration::days(13),
        Some(e.id),
    )
    .await?;
    let today_shift = roster
        .iter()
        .find(|r| r.day == today)
        .and_then(|r| shifts.iter().find(|s| s.id == r.shift_id).cloned())
        .map(shift_dto);
    let recent: Vec<Attendance> = repo::attendance(
        &mut tx,
        facility,
        today - Duration::days(30),
        today + Duration::days(1),
        Some(e.id),
    )
    .await?
    .into_iter()
    .map(attendance_dto)
    .collect();
    let open = match repo::open_attendance(&mut tx, facility, e.id).await? {
        Some(id) => repo::get_attendance(&mut tx, facility, id)
            .await?
            .map(attendance_dto),
        None => None,
    };
    let leave = repo::leaves(&mut tx, facility, None, Some(e.id))
        .await?
        .into_iter()
        .take(20)
        .map(leave_dto)
        .collect();
    let annual_leave = balance(&mut tx, facility, e.id, today.year()).await?;
    Ok(MyAttendance {
        employee: staff_dto(e),
        today,
        today_shift,
        open,
        recent,
        upcoming: roster
            .into_iter()
            .map(|r| RosterEntry {
                employee_id: r.employee_id,
                day: r.day,
                shift_id: Some(r.shift_id),
            })
            .collect(),
        shifts: shifts.into_iter().map(shift_dto).collect(),
        leave,
        annual_leave,
    })
}

pub async fn clock_in(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    input: &ClockInput,
) -> AppResult<Attendance> {
    let mut tx = app.facility_tx(facility).await?;
    let e = me(&mut tx, p, facility).await?;
    let note = validate::optional("note", input.note.as_deref(), 200)?;
    if repo::open_attendance(&mut tx, facility, e.id)
        .await?
        .is_some()
    {
        return Err(AppError::Conflict("hr.already_clocked_in"));
    }
    let today = core::facility_today(&mut tx, facility).await?.0;
    let id = Uuid::now_v7();
    if !repo::clock_in(
        &mut tx,
        facility,
        id,
        e.id,
        today,
        input.source.as_str(),
        note.as_deref(),
    )
    .await?
    {
        return Err(AppError::Conflict("hr.attendance_exists"));
    }
    let mut r = audit(
        meta,
        Some(p.user_id.0),
        Some(facility),
        "hr.attendance.clock_in",
        "employee",
    );
    r.resource_id = Some(e.id.to_string());
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    let row = repo::get_attendance(&mut tx, facility, id)
        .await?
        .ok_or_else(|| AppError::Internal(anyhow::anyhow!("row vanished")))?;
    tx.commit().await?;
    Ok(attendance_dto(row))
}

pub async fn clock_out(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
) -> AppResult<Attendance> {
    let mut tx = app.facility_tx(facility).await?;
    let e = me(&mut tx, p, facility).await?;
    let id = repo::open_attendance(&mut tx, facility, e.id)
        .await?
        .ok_or(AppError::Conflict("hr.not_clocked_in"))?;
    repo::set_times(&mut tx, facility, id, None, None, None).await?;
    let mut r = audit(
        meta,
        Some(p.user_id.0),
        Some(facility),
        "hr.attendance.clock_out",
        "employee",
    );
    r.resource_id = Some(e.id.to_string());
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    let row = repo::get_attendance(&mut tx, facility, id)
        .await?
        .ok_or_else(|| AppError::Internal(anyhow::anyhow!("row vanished")))?;
    tx.commit().await?;
    Ok(attendance_dto(row))
}

pub async fn attendance(
    app: &App,
    p: &Principal,
    facility: Uuid,
    q: &DayRangeQuery,
) -> AppResult<Vec<Attendance>> {
    p.require(FacilityId(facility), codes::HR_READ)?;
    let mut tx = app.facility_tx(facility).await?;
    let (from, to) = range(&mut tx, facility, q).await?;
    Ok(repo::attendance(&mut tx, facility, from, to, q.employee_id)
        .await?
        .into_iter()
        .map(attendance_dto)
        .collect())
}

/// HR sets the times of an attendance, with a reason.
pub async fn correct(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
    input: &AttendanceCorrection,
) -> AppResult<Attendance> {
    p.require(FacilityId(facility), codes::LEAVE_APPROVE)?;
    let reason = validate::required("reason", &input.reason, 300)?;
    if input.clock_out_at < input.clock_in_at
        || input.clock_out_at - input.clock_in_at > Duration::hours(24)
    {
        return Err(AppError::invalid("clock_out_at", "hr.times_invalid"));
    }
    let mut tx = app.facility_tx(facility).await?;
    let old = repo::get_attendance(&mut tx, facility, id)
        .await?
        .ok_or(AppError::NotFound("hr.attendance_not_found"))?;
    repo::set_times(
        &mut tx,
        facility,
        id,
        Some(input.clock_in_at),
        Some(input.clock_out_at),
        Some((&reason, p.user_id.0)),
    )
    .await?;
    let mut r = audit(
        meta,
        Some(p.user_id.0),
        Some(facility),
        "hr.attendance.correct",
        "attendance",
    );
    r.resource_id = Some(id.to_string());
    r.details = json!({
        "employee": old.employee_id,
        "before": { "in": old.clock_in_at.to_string(), "out": old.clock_out_at.map(|t| t.to_string()) },
        "reason": reason,
    });
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    let row = repo::get_attendance(&mut tx, facility, id)
        .await?
        .ok_or_else(|| AppError::Internal(anyhow::anyhow!("row vanished")))?;
    tx.commit().await?;
    Ok(attendance_dto(row))
}

pub async fn request_leave(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    input: &LeaveInput,
) -> AppResult<Leave> {
    let mut tx = app.facility_tx(facility).await?;
    let e = me(&mut tx, p, facility).await?;
    let reason = validate::required("reason", &input.reason, 500)?;
    let today = core::facility_today(&mut tx, facility).await?.0;
    if input.last_day < input.first_day || (input.last_day - input.first_day).whole_days() > 120 {
        return Err(AppError::invalid("last_day", "hr.leave_days_invalid"));
    }
    // Sick leave may be asked for afterwards, within a week.
    let earliest = match input.kind {
        LeaveKind::Sick => today - Duration::days(7),
        _ => today,
    };
    if input.first_day < earliest {
        return Err(AppError::invalid("first_day", "hr.leave_in_past"));
    }
    if repo::leave_overlaps(&mut tx, e.id, input.first_day, input.last_day).await? {
        return Err(AppError::Conflict("hr.leave_overlaps"));
    }
    let rostered: BTreeSet<Date> = repo::roster(
        &mut tx,
        facility,
        input.first_day,
        input.last_day,
        Some(e.id),
    )
    .await?
    .into_iter()
    .map(|r| r.day)
    .collect();
    let days = domain::leave_days(input.first_day, input.last_day, &rostered);
    if input.kind == LeaveKind::Annual {
        if input.first_day.year() != input.last_day.year() {
            return Err(AppError::invalid("last_day", "hr.leave_one_year"));
        }
        let b = balance(&mut tx, facility, e.id, input.first_day.year()).await?;
        if days > b.remaining {
            return Err(AppError::Conflict("hr.annual_leave_exceeded"));
        }
    }
    let id = Uuid::now_v7();
    repo::insert_leave(
        &mut tx,
        &NewLeave {
            id,
            facility_id: facility,
            employee_id: e.id,
            kind: input.kind.as_str(),
            first_day: input.first_day,
            last_day: input.last_day,
            days: i32::try_from(days).unwrap_or(i32::MAX),
            reason: &reason,
            requested_by: p.user_id.0,
        },
    )
    .await?;
    let mut r = audit(
        meta,
        Some(p.user_id.0),
        Some(facility),
        "hr.leave.request",
        "leave",
    );
    r.resource_id = Some(id.to_string());
    r.details = json!({ "kind": input.kind.as_str(), "days": days });
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    let row = repo::get_leave(&mut tx, facility, id)
        .await?
        .ok_or_else(|| AppError::Internal(anyhow::anyhow!("row vanished")))?;
    tx.commit().await?;
    Ok(leave_dto(row))
}

/// Cancels one's own leave that has not started yet.
pub async fn cancel_leave(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
) -> AppResult<Leave> {
    let mut tx = app.facility_tx(facility).await?;
    let e = me(&mut tx, p, facility).await?;
    let l = repo::get_leave(&mut tx, facility, id)
        .await?
        .filter(|l| l.employee_id == e.id)
        .ok_or(AppError::NotFound("hr.leave_not_found"))?;
    let today = core::facility_today(&mut tx, facility).await?.0;
    let status = LeaveStatus::parse(&l.status);
    let cancellable = status == Some(LeaveStatus::Pending)
        || (status == Some(LeaveStatus::Approved) && l.first_day > today);
    if !cancellable
        || !repo::set_leave_status(&mut tx, facility, id, &l.status, "cancelled", None, None)
            .await?
    {
        return Err(AppError::Conflict("hr.leave_not_cancellable"));
    }
    let mut r = audit(
        meta,
        Some(p.user_id.0),
        Some(facility),
        "hr.leave.cancel",
        "leave",
    );
    r.resource_id = Some(id.to_string());
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    let row = repo::get_leave(&mut tx, facility, id)
        .await?
        .ok_or_else(|| AppError::Internal(anyhow::anyhow!("row vanished")))?;
    tx.commit().await?;
    Ok(leave_dto(row))
}

pub async fn leaves(
    app: &App,
    p: &Principal,
    facility: Uuid,
    q: &LeaveQuery,
) -> AppResult<Vec<Leave>> {
    p.require(FacilityId(facility), codes::HR_READ)?;
    let mut tx = app.facility_tx(facility).await?;
    Ok(repo::leaves(
        &mut tx,
        facility,
        q.status.map(LeaveStatus::as_str),
        q.employee_id,
    )
    .await?
    .into_iter()
    .map(leave_dto)
    .collect())
}

pub async fn decide_leave(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
    input: &LeaveDecision,
) -> AppResult<Leave> {
    p.require(FacilityId(facility), codes::LEAVE_APPROVE)?;
    let note = validate::optional("note", input.note.as_deref(), 300)?;
    if !input.approve && note.is_none() {
        return Err(AppError::invalid("note", "hr.reject_reason_required"));
    }
    let mut tx = app.facility_tx(facility).await?;
    let l = repo::get_leave(&mut tx, facility, id)
        .await?
        .ok_or(AppError::NotFound("hr.leave_not_found"))?;
    // Nobody approves their own leave.
    if let Some((mine, ..)) = emr::employee_of_user(&mut tx, facility, p.user_id.0).await?
        && mine == l.employee_id
    {
        return Err(AppError::Conflict("hr.own_leave"));
    }
    if input.approve && LeaveKind::parse(&l.kind) == Some(LeaveKind::Annual) {
        let entitlement = repo::annual_leave_days(&mut tx, facility).await?;
        let (approved, _) = repo::annual_used(&mut tx, l.employee_id, l.first_day.year()).await?;
        if approved + i64::from(l.days) > i64::from(entitlement) {
            return Err(AppError::Conflict("hr.annual_leave_exceeded"));
        }
    }
    let to = if input.approve {
        "approved"
    } else {
        "rejected"
    };
    if !repo::set_leave_status(
        &mut tx,
        facility,
        id,
        "pending",
        to,
        Some(p.user_id.0),
        note.as_deref(),
    )
    .await?
    {
        return Err(AppError::Conflict("hr.leave_decided"));
    }
    let mut r = audit(
        meta,
        Some(p.user_id.0),
        Some(facility),
        "hr.leave.decide",
        "leave",
    );
    r.resource_id = Some(id.to_string());
    r.details = json!({ "status": to });
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    let row = repo::get_leave(&mut tx, facility, id)
        .await?
        .ok_or_else(|| AppError::Internal(anyhow::anyhow!("row vanished")))?;
    tx.commit().await?;
    Ok(leave_dto(row))
}

fn parse_month(value: &str) -> Option<Date> {
    let (y, m) = value.split_once('-')?;
    let year: i32 = y.parse().ok()?;
    let month = Month::try_from(m.parse::<u8>().ok()?).ok()?;
    Date::from_calendar_date(year, month, 1).ok()
}

pub async fn recap(
    app: &App,
    p: &Principal,
    facility: Uuid,
    q: &RecapQuery,
) -> AppResult<AttendanceRecap> {
    p.require(FacilityId(facility), codes::HR_READ)?;
    let mut tx = app.facility_tx(facility).await?;
    let today = core::facility_today(&mut tx, facility).await?.0;
    let from = match q.month.as_deref() {
        Some(m) => parse_month(m).ok_or(AppError::invalid("month", "hr.month_invalid"))?,
        None => today.replace_day(1).unwrap_or(today),
    };
    let last = from
        .replace_day(time::util::days_in_month(from.month(), from.year()))
        .unwrap_or(from);
    let until = last.min(today);
    let staff = repo::active_employees(&mut tx, facility).await?;
    let roster = repo::roster(&mut tx, facility, from, last, None).await?;
    let present = repo::attendance(&mut tx, facility, from, last, None).await?;
    let leave = repo::approved_leave(&mut tx, facility, from, last).await?;
    let rows = staff
        .into_iter()
        .map(|e| {
            let rostered: BTreeSet<Date> = roster
                .iter()
                .filter(|r| r.employee_id == e.id)
                .map(|r| r.day)
                .collect();
            let mine: Vec<&AttendanceRow> =
                present.iter().filter(|a| a.employee_id == e.id).collect();
            let days: BTreeSet<Date> = mine.iter().map(|a| a.day).collect();
            let ranges: Vec<(Date, Date)> = leave
                .iter()
                .filter(|l| l.0 == e.id)
                .map(|l| (l.2, l.3))
                .collect();
            let r = if from <= until {
                domain::recap(&rostered, &days, &ranges, from, until)
            } else {
                domain::Recap::default()
            };
            RecapRow {
                rostered: r.rostered,
                present: r.present,
                absent: r.absent,
                on_leave: r.on_leave,
                late_count: mine.iter().filter(|a| a.late_minutes > 0).count() as i64,
                late_minutes: mine.iter().map(|a| i64::from(a.late_minutes)).sum(),
                early_minutes: mine.iter().map(|a| i64::from(a.early_minutes)).sum(),
                employee: staff_dto(e),
            }
        })
        .collect();
    Ok(AttendanceRecap {
        month: format!("{:04}-{:02}", from.year(), from.month() as u8),
        from,
        until,
        rows,
    })
}
