// SPDX-License-Identifier: AGPL-3.0-or-later
//! Shapes of human resources: shifts, the duty roster, attendance, leave
//! and the monthly recap.

use super::{hh_mm, iso_date};
use rosela_domain::hr::{ClockSource, LeaveKind, LeaveStatus};
use serde::{Deserialize, Serialize};
use time::{Date, OffsetDateTime, Time};
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct HrSettings {
    pub annual_leave_days: i32,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct Shift {
    pub id: Uuid,
    pub code: String,
    pub name: String,
    #[schema(value_type = String, example = "07:00")]
    #[serde(with = "hh_mm")]
    pub starts_at: Time,
    /// Ends the next day when it is not after the start.
    #[schema(value_type = String, example = "14:00")]
    #[serde(with = "hh_mm")]
    pub ends_at: Time,
    pub grace_minutes: i32,
    pub is_active: bool,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct ShiftInput {
    pub code: String,
    pub name: String,
    #[schema(value_type = String, example = "07:00")]
    #[serde(with = "hh_mm")]
    pub starts_at: Time,
    #[schema(value_type = String, example = "14:00")]
    #[serde(with = "hh_mm")]
    pub ends_at: Time,
    #[serde(default)]
    pub grace_minutes: i32,
    #[serde(default = "yes")]
    pub is_active: bool,
}

fn yes() -> bool {
    true
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct DayRangeQuery {
    /// First day (`YYYY-MM-DD`); today by default.
    #[serde(default, with = "iso_date::option")]
    #[param(value_type = Option<String>, format = Date)]
    pub from: Option<Date>,
    /// Last day; six days after `from` by default, at most 62 days after it.
    #[serde(default, with = "iso_date::option")]
    #[param(value_type = Option<String>, format = Date)]
    pub to: Option<Date>,
    pub employee_id: Option<Uuid>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct StaffMember {
    pub id: Uuid,
    pub employee_number: String,
    pub full_name: String,
    pub profession: String,
}

#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct RosterEntry {
    pub employee_id: Uuid,
    #[serde(with = "iso_date")]
    #[schema(value_type = String, format = Date)]
    pub day: Date,
    /// Empty takes the employee off the roster for the day.
    pub shift_id: Option<Uuid>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct Roster {
    #[serde(with = "iso_date")]
    #[schema(value_type = String, format = Date)]
    pub from: Date,
    #[serde(with = "iso_date")]
    #[schema(value_type = String, format = Date)]
    pub to: Date,
    pub shifts: Vec<Shift>,
    pub staff: Vec<StaffMember>,
    pub entries: Vec<RosterEntry>,
    /// Approved leave in the period.
    pub leave: Vec<Leave>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct RosterInput {
    pub entries: Vec<RosterEntry>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct Attendance {
    pub id: Uuid,
    pub employee_id: Uuid,
    pub employee_name: String,
    #[serde(with = "iso_date")]
    #[schema(value_type = String, format = Date)]
    pub day: Date,
    pub shift_id: Option<Uuid>,
    pub shift_code: Option<String>,
    #[serde(with = "time::serde::rfc3339")]
    pub clock_in_at: OffsetDateTime,
    #[serde(with = "time::serde::rfc3339::option")]
    pub clock_out_at: Option<OffsetDateTime>,
    pub late_minutes: i32,
    pub early_minutes: i32,
    pub source: ClockSource,
    pub note: Option<String>,
    /// The reason of a correction by HR.
    pub correction: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct ClockInput {
    pub source: ClockSource,
    #[serde(default)]
    pub note: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct AttendanceCorrection {
    #[serde(with = "time::serde::rfc3339")]
    pub clock_in_at: OffsetDateTime,
    #[serde(with = "time::serde::rfc3339")]
    pub clock_out_at: OffsetDateTime,
    pub reason: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct Leave {
    pub id: Uuid,
    pub employee_id: Uuid,
    pub employee_name: String,
    pub kind: LeaveKind,
    #[serde(with = "iso_date")]
    #[schema(value_type = String, format = Date)]
    pub first_day: Date,
    #[serde(with = "iso_date")]
    #[schema(value_type = String, format = Date)]
    pub last_day: Date,
    pub days: i32,
    pub reason: String,
    pub status: LeaveStatus,
    #[serde(with = "time::serde::rfc3339")]
    pub requested_at: OffsetDateTime,
    pub decided_by_name: Option<String>,
    #[serde(with = "time::serde::rfc3339::option")]
    pub decided_at: Option<OffsetDateTime>,
    pub decision_note: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct LeaveInput {
    pub kind: LeaveKind,
    #[serde(with = "iso_date")]
    #[schema(value_type = String, format = Date)]
    pub first_day: Date,
    #[serde(with = "iso_date")]
    #[schema(value_type = String, format = Date)]
    pub last_day: Date,
    pub reason: String,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct LeaveDecision {
    pub approve: bool,
    #[serde(default)]
    pub note: Option<String>,
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct LeaveQuery {
    pub status: Option<LeaveStatus>,
    pub employee_id: Option<Uuid>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct AnnualLeaveBalance {
    pub year: i32,
    pub entitlement: i32,
    pub approved: i64,
    pub pending: i64,
    pub remaining: i64,
}

/// What the signed-in employee sees: today's shift, the attendance they
/// have not clocked out of, recent attendance and their leave.
#[derive(Debug, Serialize, ToSchema)]
pub struct MyAttendance {
    pub employee: StaffMember,
    #[serde(with = "iso_date")]
    #[schema(value_type = String, format = Date)]
    pub today: Date,
    pub today_shift: Option<Shift>,
    pub open: Option<Attendance>,
    pub recent: Vec<Attendance>,
    pub upcoming: Vec<RosterEntry>,
    pub shifts: Vec<Shift>,
    pub leave: Vec<Leave>,
    pub annual_leave: AnnualLeaveBalance,
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct RecapQuery {
    /// The month, `YYYY-MM`; this month by default.
    pub month: Option<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct RecapRow {
    pub employee: StaffMember,
    pub rostered: i64,
    pub present: i64,
    pub absent: i64,
    pub on_leave: i64,
    pub late_count: i64,
    pub late_minutes: i64,
    pub early_minutes: i64,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct AttendanceRecap {
    pub month: String,
    #[serde(with = "iso_date")]
    #[schema(value_type = String, format = Date)]
    pub from: Date,
    /// The last day counted: the end of the month, or today.
    #[serde(with = "iso_date")]
    #[schema(value_type = String, format = Date)]
    pub until: Date,
    pub rows: Vec<RecapRow>,
}
