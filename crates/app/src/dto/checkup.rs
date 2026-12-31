// SPDX-License-Identifier: AGPL-3.0-or-later
//! Check-ups that a company books for its people.

use super::iso_date;
use rosela_domain::visit::AppointmentStatus;
use serde::{Deserialize, Serialize};
use time::{Date, OffsetDateTime};
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct CheckupQuery {
    pub guarantor_id: Option<Uuid>,
    #[serde(default, with = "iso_date::option")]
    #[param(value_type = Option<String>, format = Date)]
    pub from: Option<Date>,
    #[serde(default, with = "iso_date::option")]
    #[param(value_type = Option<String>, format = Date)]
    pub to: Option<Date>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct Checkup {
    pub id: Uuid,
    pub number: String,
    pub guarantor_id: Uuid,
    pub guarantor_name: String,
    pub unit_id: Uuid,
    pub unit_name: String,
    #[serde(with = "iso_date")]
    #[schema(value_type = String, format = Date)]
    pub day: Date,
    pub note: Option<String>,
    pub created_by_name: String,
    /// Without who was cancelled.
    pub people: i64,
    pub arrived: i64,
    /// Whose results are ready.
    pub ready: i64,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct CheckupPerson {
    /// The appointment of the person.
    pub id: Uuid,
    pub patient_id: Option<Uuid>,
    pub mrn: Option<String>,
    pub full_name: String,
    pub phone: Option<String>,
    /// The person's number at the company.
    pub employee_no: Option<String>,
    pub status: AppointmentStatus,
    pub visit_id: Option<Uuid>,
    #[serde(with = "time::serde::rfc3339::option")]
    pub results_at: Option<OffsetDateTime>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct CheckupDetail {
    pub checkup: Checkup,
    pub list: Vec<CheckupPerson>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct CheckupPersonInput {
    pub full_name: String,
    #[serde(default)]
    pub phone: Option<String>,
    #[serde(default)]
    pub employee_no: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct CheckupInput {
    pub guarantor_id: Uuid,
    pub unit_id: Uuid,
    #[serde(with = "iso_date")]
    #[schema(value_type = String, format = Date)]
    pub day: Date,
    #[serde(default)]
    pub note: Option<String>,
    pub people: Vec<CheckupPersonInput>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct CheckupPeopleInput {
    pub people: Vec<CheckupPersonInput>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct CheckupResults {
    pub ready: bool,
}
