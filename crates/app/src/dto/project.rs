// SPDX-License-Identifier: AGPL-3.0-or-later
//! Building work in the facility.

use super::iso_date;
use rosela_clinical_forms::Level;
use rosela_domain::quality::ProjectStatus;
use serde::{Deserialize, Serialize};
use time::Date;
use utoipa::ToSchema;
use uuid::Uuid;

/// The rounds of one kind on a project.
#[derive(Debug, Serialize, ToSchema)]
pub struct ProjectRounds {
    pub count: usize,
    #[serde(with = "iso_date::option")]
    #[schema(value_type = Option<String>, format = Date)]
    pub last_on: Option<Date>,
    /// When the next is due, while the work runs.
    #[serde(with = "iso_date::option")]
    #[schema(value_type = Option<String>, format = Date)]
    pub next_on: Option<Date>,
    pub overdue: bool,
    /// Per cent of the criteria that were met.
    pub compliance: Option<f64>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct Project {
    pub id: Uuid,
    pub name: String,
    pub location: String,
    pub unit_id: Option<Uuid>,
    pub contractor: Option<String>,
    #[schema(value_type = String, format = Date)]
    #[serde(with = "iso_date")]
    pub starts_on: Date,
    /// The planned end.
    #[serde(with = "iso_date::option")]
    #[schema(value_type = Option<String>, format = Date)]
    pub ends_on: Option<Date>,
    pub status: ProjectStatus,
    /// Days between two rounds for infection control.
    pub icra_every_days: Option<i16>,
    /// Days between two rounds for safety.
    pub pcra_every_days: Option<i16>,
    pub note: Option<String>,
    pub unit_name: Option<String>,
    /// The class of the latest infection control assessment.
    pub icra: Option<String>,
    pub icra_level: Option<Level>,
    pub pcra: Option<String>,
    pub pcra_level: Option<Level>,
    pub icra_rounds: ProjectRounds,
    pub pcra_rounds: ProjectRounds,
    pub icra_closing: Option<String>,
    pub pcra_closing: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct ProjectInput {
    pub name: String,
    pub location: String,
    #[serde(default)]
    pub unit_id: Option<Uuid>,
    #[serde(default)]
    pub contractor: Option<String>,
    #[schema(value_type = String, format = Date)]
    #[serde(with = "iso_date")]
    pub starts_on: Date,
    /// The planned end.
    #[serde(default, with = "iso_date::option")]
    #[schema(value_type = Option<String>, format = Date)]
    pub ends_on: Option<Date>,
    pub status: ProjectStatus,
    /// Days between two rounds for infection control.
    #[serde(default)]
    pub icra_every_days: Option<i16>,
    /// Days between two rounds for safety.
    #[serde(default)]
    pub pcra_every_days: Option<i16>,
    #[serde(default)]
    pub note: Option<String>,
}
