// SPDX-License-Identifier: AGPL-3.0-or-later
//! Shapes of the operating theatre: theatres, bookings, the surgical safety
//! checklist and the operation report.

use super::iso_date;
use rosela_domain::patient::Sex;
use rosela_domain::surgery::{Anaesthesia, Answer, BookingStatus, ChecklistPhase, Urgency};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use time::{Date, OffsetDateTime};
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

#[derive(Debug, Serialize, ToSchema)]
pub struct Theatre {
    pub id: Uuid,
    pub code: String,
    pub name: String,
    pub is_active: bool,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct TheatreInput {
    /// Ignored when changing a theatre.
    pub code: String,
    pub name: String,
    #[serde(default = "yes")]
    pub is_active: bool,
}

fn yes() -> bool {
    true
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct SurgeryQuery {
    /// Day of the schedule (`YYYY-MM-DD`); today in the facility's time zone by default.
    #[serde(default, with = "iso_date::option")]
    #[param(value_type = Option<String>, format = Date)]
    pub date: Option<Date>,
    /// Every operation of one visit instead of a day.
    pub visit_id: Option<Uuid>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct BookingInput {
    pub visit_id: Uuid,
    pub theatre_id: Uuid,
    #[serde(with = "time::serde::rfc3339")]
    pub scheduled_at: OffsetDateTime,
    pub expected_minutes: i32,
    pub urgency: Urgency,
    pub planned_procedure: String,
    pub diagnosis: String,
    pub surgeon_id: Uuid,
    #[serde(default)]
    pub anaesthetist_id: Option<Uuid>,
    pub anaesthesia: Anaesthesia,
    /// ASA physical status 1 to 6.
    #[serde(default)]
    pub asa_class: Option<i16>,
    /// The "E" suffix of an emergency operation.
    #[serde(default)]
    pub asa_emergency: bool,
    /// The fee charged once the operation is completed.
    #[serde(default)]
    pub tariff_id: Option<Uuid>,
    #[serde(default)]
    pub note: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct RescheduleInput {
    pub theatre_id: Uuid,
    #[serde(with = "time::serde::rfc3339")]
    pub scheduled_at: OffsetDateTime,
    pub expected_minutes: i32,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct CancelBookingInput {
    pub reason: String,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct ChecklistInput {
    pub phase: ChecklistPhase,
    /// Every item of the phase, by its code.
    pub answers: BTreeMap<String, Answer>,
    #[serde(default)]
    pub note: Option<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ChecklistItem {
    pub code: String,
    /// Whether "not applicable" is an accepted answer.
    pub may_not_apply: bool,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ChecklistPhaseItems {
    pub phase: ChecklistPhase,
    pub items: Vec<ChecklistItem>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ChecklistEntry {
    pub phase: ChecklistPhase,
    pub answers: BTreeMap<String, Answer>,
    pub note: Option<String>,
    pub recorded_by_name: String,
    #[serde(with = "time::serde::rfc3339")]
    pub recorded_at: OffsetDateTime,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct OperationReportInput {
    pub preoperative_diagnosis: String,
    pub postoperative_diagnosis: String,
    pub procedure_performed: String,
    #[serde(default)]
    pub findings: Option<String>,
    #[serde(default)]
    pub complications: Option<String>,
    #[serde(default)]
    pub blood_loss_ml: Option<i32>,
    #[serde(default)]
    pub specimen: Option<String>,
    #[serde(default)]
    pub implant: Option<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct OperationReport {
    pub preoperative_diagnosis: String,
    pub postoperative_diagnosis: String,
    pub procedure_performed: String,
    pub findings: Option<String>,
    pub complications: Option<String>,
    pub blood_loss_ml: Option<i32>,
    pub specimen: Option<String>,
    pub implant: Option<String>,
    pub author_name: String,
    #[serde(with = "time::serde::rfc3339")]
    pub written_at: OffsetDateTime,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct SurgeryBooking {
    pub id: Uuid,
    /// OK-2026-000001.
    pub number: String,
    pub visit_id: Uuid,
    pub patient_id: Uuid,
    pub mrn: String,
    pub patient_name: String,
    pub sex: Sex,
    #[serde(with = "iso_date")]
    #[schema(value_type = String, format = Date)]
    pub birth_date: Date,
    pub age_years: i32,
    /// Where the patient comes from: the ward, the emergency room or a clinic.
    pub unit_name: String,
    pub theatre_id: Uuid,
    pub theatre_name: String,
    #[serde(with = "time::serde::rfc3339")]
    pub scheduled_at: OffsetDateTime,
    pub expected_minutes: i32,
    pub urgency: Urgency,
    pub planned_procedure: String,
    pub diagnosis: String,
    pub surgeon_id: Uuid,
    pub surgeon_name: String,
    pub anaesthetist_id: Option<Uuid>,
    pub anaesthetist_name: Option<String>,
    pub anaesthesia: Anaesthesia,
    pub asa_class: Option<i16>,
    pub asa_emergency: bool,
    pub tariff_id: Option<Uuid>,
    pub tariff_name: Option<String>,
    pub note: Option<String>,
    pub status: BookingStatus,
    #[serde(with = "time::serde::rfc3339::option")]
    pub started_at: Option<OffsetDateTime>,
    #[serde(with = "time::serde::rfc3339::option")]
    pub ended_at: Option<OffsetDateTime>,
    pub cancelled_reason: Option<String>,
    /// The phases recorded so far, in order.
    pub checklist: Vec<ChecklistEntry>,
    pub report: Option<OperationReport>,
}
