// SPDX-License-Identifier: AGPL-3.0-or-later
//! Shapes of the SATUSEHAT settings and submissions.

use super::iso_date;
use rosela_domain::integration::{
    ReportKind, SatusehatEnvironment, SubmissionProblem, SubmissionStatus, TermKind,
};
use serde::{Deserialize, Serialize};
use time::{Date, OffsetDateTime};
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

/// The facility's SATUSEHAT settings. The client secret is never returned.
#[derive(Debug, Serialize, ToSchema)]
pub struct SatusehatSettings {
    pub configured: bool,
    pub enabled: bool,
    pub environment: Option<SatusehatEnvironment>,
    pub auth_url: String,
    pub base_url: String,
    pub organization_id: String,
    pub client_id: String,
    pub has_secret: bool,
    /// Also send what follows a visit: allergies, assessment, plan,
    /// coverage, summary, medicines handed over, immunisations and diets.
    pub extended: bool,
    #[serde(with = "time::serde::rfc3339::option")]
    pub updated_at: Option<OffsetDateTime>,
    pub locations: Vec<SatusehatLocation>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct SatusehatLocation {
    pub unit_id: Uuid,
    pub unit_name: String,
    pub location_id: Option<String>,
}

/// URLs come from the SATUSEHAT documentation of each environment.
#[derive(Debug, Deserialize, ToSchema)]
pub struct SatusehatSettingsInput {
    pub enabled: bool,
    pub environment: SatusehatEnvironment,
    pub auth_url: String,
    pub base_url: String,
    pub organization_id: String,
    pub client_id: String,
    /// Leave empty to keep the stored secret.
    #[serde(default)]
    pub client_secret: Option<String>,
    #[serde(default)]
    pub extended: bool,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct LocationInput {
    /// The SATUSEHAT Location id of the polyclinic; empty to clear it.
    #[serde(default)]
    pub location_id: Option<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ConnectionCheck {
    pub ok: bool,
    pub problem: Option<SubmissionProblem>,
    pub detail: Option<String>,
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct SubmissionQuery {
    /// Day of the visits (`YYYY-MM-DD`); today in the facility's time zone by default.
    #[serde(default, with = "iso_date::option")]
    #[param(value_type = Option<String>, format = Date)]
    pub date: Option<Date>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct Submission {
    pub visit_id: Uuid,
    pub status: SubmissionStatus,
    pub attempts: i32,
    pub encounter_id: Option<String>,
    pub problem: Option<SubmissionProblem>,
    /// SATUSEHAT's own answer, for the operator.
    pub detail: Option<String>,
    pub mrn: String,
    pub patient_name: String,
    pub unit_name: String,
    pub queue_code: String,
    #[serde(with = "time::serde::rfc3339")]
    pub queued_at: OffsetDateTime,
    #[serde(with = "time::serde::rfc3339::option")]
    pub sent_at: Option<OffsetDateTime>,
}

/// What followed a visit: a report or another part of the record.
#[derive(Debug, Serialize, ToSchema)]
pub struct SatusehatFollowUp {
    /// The order, prescription, immunisation or visit it is about.
    pub order_id: Uuid,
    pub kind: ReportKind,
    pub status: SubmissionStatus,
    pub attempts: i32,
    pub problem: Option<SubmissionProblem>,
    /// SATUSEHAT's own answer, for the operator.
    pub detail: Option<String>,
    pub mrn: String,
    pub patient_name: String,
    pub queue_code: String,
    /// False while it waits for the visit itself to be sent.
    pub visit_sent: bool,
    #[serde(with = "time::serde::rfc3339::option")]
    pub sent_at: Option<OffsetDateTime>,
}

/// A vaccine or a diet of this facility and its code at SATUSEHAT.
#[derive(Debug, Serialize, ToSchema)]
pub struct SatusehatTerm {
    pub kind: TermKind,
    /// The vaccine as written on records, or the id of the diet.
    pub local: String,
    pub name: String,
    pub code: Option<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct DietTermOption {
    pub code: String,
    pub name: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct SatusehatTerms {
    pub items: Vec<SatusehatTerm>,
    /// The diets SATUSEHAT has a code for.
    pub diets: Vec<DietTermOption>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct SatusehatTermInput {
    pub kind: TermKind,
    pub local: String,
    /// The KFA product code of a vaccine, or the code of a diet; empty to
    /// forget it.
    #[serde(default)]
    pub code: Option<String>,
}
