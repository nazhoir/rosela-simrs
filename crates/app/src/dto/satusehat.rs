// SPDX-License-Identifier: AGPL-3.0-or-later
//! Shapes of the SATUSEHAT settings and submissions.

use super::iso_date;
use rosela_domain::integration::{SatusehatEnvironment, SubmissionProblem, SubmissionStatus};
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
