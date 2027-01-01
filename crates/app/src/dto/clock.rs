// SPDX-License-Identifier: AGPL-3.0-or-later
//! Attendance cards, attendance machines and what they record.

use super::iso_date;
use rosela_domain::hr::ClockSource;
use serde::{Deserialize, Serialize};
use time::{Date, OffsetDateTime};
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

/// What an employee is known by at a station and at a machine.
#[derive(Debug, Serialize, ToSchema)]
pub struct ClockIdentity {
    pub employee_id: Uuid,
    pub employee_number: String,
    pub full_name: String,
    pub profession: Option<String>,
    /// In the barcode of the card.
    pub card_code: Option<String>,
    /// The number of the employee in the machines.
    pub machine_pin: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct ClockPinInput {
    /// Empty takes the number away.
    #[serde(default)]
    pub machine_pin: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct ClockCardInput {
    /// A new card, which ends the old one; or none any more.
    pub issue: bool,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ClockMachine {
    pub id: Uuid,
    pub name: String,
    pub serial_number: String,
    /// The address or network it may send from; none for anywhere.
    pub network: Option<String>,
    /// Older records in the machine are left alone.
    #[schema(value_type = String, format = Date)]
    #[serde(with = "iso_date")]
    pub since: Date,
    pub is_active: bool,
    #[serde(with = "time::serde::rfc3339::option")]
    pub last_seen_at: Option<OffsetDateTime>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct ClockMachineInput {
    pub name: String,
    pub serial_number: String,
    #[serde(default)]
    pub network: Option<String>,
    #[schema(value_type = String, format = Date)]
    #[serde(with = "iso_date")]
    pub since: Date,
    pub is_active: bool,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct ClockLogInput {
    /// The text of the attendance log taken from the machine.
    pub content: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ClockLogRead {
    pub lines: usize,
    /// New ones; the rest were there already, too old or in the future.
    pub added: u64,
    pub unreadable: usize,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ClockPunch {
    pub id: Uuid,
    /// None while the number belongs to nobody.
    pub employee_name: Option<String>,
    pub pin: Option<String>,
    pub source: ClockSource,
    /// The name of the machine or the station.
    pub place: String,
    #[serde(with = "time::serde::rfc3339")]
    pub punched_at: OffsetDateTime,
    /// The day it counts for; none when it fits no shift.
    #[schema(value_type = Option<String>, format = Date)]
    #[serde(with = "iso_date::option")]
    pub day: Option<Date>,
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ClockPunchQuery {
    /// Without dates: this month.
    #[serde(default, with = "iso_date::option")]
    #[param(value_type = Option<String>, format = Date)]
    pub from: Option<Date>,
    #[serde(default, with = "iso_date::option")]
    #[param(value_type = Option<String>, format = Date)]
    pub to: Option<Date>,
    /// Only what counts for no day.
    pub open: Option<bool>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct UnknownPin {
    pub pin: String,
    pub punches: i64,
    #[serde(with = "time::serde::rfc3339")]
    pub last_at: OffsetDateTime,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct CardScan {
    pub code: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum CardScanResult {
    ClockedIn,
    ClockedOut,
    /// Scanned again right after clocking in.
    Again,
    /// Kept, but it fits no shift or HR has set the times of the day.
    Kept,
}

/// What the station shows after a scan.
#[derive(Debug, Serialize, ToSchema)]
pub struct CardScanned {
    pub result: CardScanResult,
    pub employee_name: String,
    pub shift_code: Option<String>,
    #[serde(with = "time::serde::rfc3339::option")]
    pub clock_in_at: Option<OffsetDateTime>,
    #[serde(with = "time::serde::rfc3339::option")]
    pub clock_out_at: Option<OffsetDateTime>,
    pub late_minutes: i32,
}
