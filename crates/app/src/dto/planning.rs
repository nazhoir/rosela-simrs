// SPDX-License-Identifier: AGPL-3.0-or-later
//! Appointments for a later day, and referrals from and to other facilities.

use super::iso_date;
use rosela_domain::visit::{AppointmentStatus, Payer, ReferralDirection, ReferralKind, Transport};
use serde::{Deserialize, Serialize};
use time::{Date, OffsetDateTime};
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct AppointmentQuery {
    /// Today when left out.
    pub from: Option<Date>,
    pub to: Option<Date>,
    pub unit_id: Option<Uuid>,
    /// Part of the name, record number or phone.
    pub q: Option<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct Appointment {
    pub id: Uuid,
    pub patient_id: Option<Uuid>,
    pub mrn: Option<String>,
    pub full_name: String,
    pub phone: Option<String>,
    pub unit_id: Uuid,
    pub unit_name: String,
    pub schedule_id: Option<Uuid>,
    pub practitioner_id: Option<Uuid>,
    pub practitioner_name: Option<String>,
    #[schema(value_type = String, format = Date)]
    #[serde(with = "iso_date")]
    pub day: Date,
    pub payer: Payer,
    pub note: Option<String>,
    pub status: AppointmentStatus,
    pub visit_id: Option<Uuid>,
    pub cancelled_reason: Option<String>,
    pub created_by_name: String,
    #[serde(with = "time::serde::rfc3339")]
    pub created_at: OffsetDateTime,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct AppointmentInput {
    /// Left out for someone who was never here.
    #[serde(default)]
    pub patient_id: Option<Uuid>,
    /// Needed without a patient.
    #[serde(default)]
    pub full_name: Option<String>,
    #[serde(default)]
    pub phone: Option<String>,
    pub unit_id: Uuid,
    #[serde(default)]
    pub schedule_id: Option<Uuid>,
    #[serde(default)]
    pub practitioner_id: Option<Uuid>,
    #[schema(value_type = String, format = Date)]
    #[serde(with = "iso_date")]
    pub day: Date,
    pub payer: Payer,
    #[serde(default)]
    pub note: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct ArriveInput {
    /// The record made for someone who was new.
    #[serde(default)]
    pub patient_id: Option<Uuid>,
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct PatientReferralQuery {
    pub from: Option<Date>,
    pub to: Option<Date>,
    pub direction: Option<ReferralDirection>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct PatientReferral {
    pub id: Uuid,
    pub visit_id: Uuid,
    #[schema(value_type = String, format = Date)]
    #[serde(with = "iso_date")]
    pub visit_date: Date,
    pub unit_name: String,
    pub patient_id: Uuid,
    pub mrn: String,
    pub patient_name: String,
    pub direction: ReferralDirection,
    pub number: Option<String>,
    #[schema(value_type = String, format = Date)]
    #[serde(with = "iso_date")]
    pub referred_on: Date,
    pub other_facility: String,
    pub other_address: Option<String>,
    pub other_doctor: Option<String>,
    pub kind: ReferralKind,
    pub diagnosis: String,
    pub reason: Option<String>,
    pub transport: Option<Transport>,
    pub recorded_by_name: String,
    #[serde(with = "time::serde::rfc3339")]
    pub recorded_at: OffsetDateTime,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct PatientReferralInput {
    pub direction: ReferralDirection,
    /// That of the other facility; ours is given out here.
    #[serde(default)]
    pub number: Option<String>,
    /// Today when left out.
    #[serde(default, with = "iso_date::option")]
    #[schema(value_type = Option<String>, format = Date)]
    pub referred_on: Option<Date>,
    pub other_facility: String,
    #[serde(default)]
    pub other_address: Option<String>,
    #[serde(default)]
    pub other_doctor: Option<String>,
    pub kind: ReferralKind,
    pub diagnosis: String,
    #[serde(default)]
    pub reason: Option<String>,
    #[serde(default)]
    pub transport: Option<Transport>,
}
