// SPDX-License-Identifier: AGPL-3.0-or-later
//! Shapes of the hospital reports: the inpatient census with its
//! indicators per ward, morbidity by ICD-10 code and age group, and
//! outpatient visits by new and returning patients.

use super::iso_date;
use rosela_domain::inpatient::CareClass;
use rosela_domain::report::{AgeGroup, MorbidityCare};
use serde::{Deserialize, Serialize};
use time::Date;
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ReportQuery {
    /// First day (`YYYY-MM-DD`); the first of this month by default.
    #[serde(default, with = "iso_date::option")]
    #[param(value_type = Option<String>, format = Date)]
    pub from: Option<Date>,
    /// Last day; today by default. At most 366 days after `from`.
    #[serde(default, with = "iso_date::option")]
    #[param(value_type = Option<String>, format = Date)]
    pub to: Option<Date>,
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct MorbidityQuery {
    pub care: MorbidityCare,
    #[serde(default, with = "iso_date::option")]
    #[param(value_type = Option<String>, format = Date)]
    pub from: Option<Date>,
    #[serde(default, with = "iso_date::option")]
    #[param(value_type = Option<String>, format = Date)]
    pub to: Option<Date>,
}

/// Beds of a ward in one care class, as they are now (RL 1.3).
#[derive(Debug, Serialize, ToSchema)]
pub struct BedCount {
    pub unit_id: Uuid,
    pub unit_name: String,
    pub care_class: CareClass,
    pub beds: i64,
    pub occupied: i64,
    pub out_of_use: i64,
}

/// The census of a ward, or of the hospital when `unit_id` is empty.
#[derive(Debug, Serialize, ToSchema)]
pub struct WardCensus {
    pub unit_id: Option<Uuid>,
    pub unit_name: String,
    pub beds: i64,
    pub patients_at_start: i64,
    pub admitted: i64,
    pub transferred_in: i64,
    pub transferred_out: i64,
    pub discharged_alive: i64,
    pub died_before_48h: i64,
    pub died_after_48h: i64,
    pub length_of_stay_days: i64,
    pub patient_days: i64,
    pub patients_at_end: i64,
    /// Bed occupancy rate, percent.
    pub bor: Option<f64>,
    /// Average length of stay, days.
    pub alos: Option<f64>,
    /// Turn over interval, days.
    pub toi: Option<f64>,
    /// Bed turn over, times in the period.
    pub bto: Option<f64>,
    /// Gross death rate, per 1000 discharges.
    pub gdr: Option<f64>,
    /// Net death rate, per 1000 discharges.
    pub ndr: Option<f64>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct InpatientReport {
    #[serde(with = "iso_date")]
    #[schema(value_type = String, format = Date)]
    pub from: Date,
    #[serde(with = "iso_date")]
    #[schema(value_type = String, format = Date)]
    pub to: Date,
    pub days: i64,
    pub wards: Vec<WardCensus>,
    pub total: WardCensus,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct MorbidityRow {
    pub code: String,
    pub display: String,
    /// Cases per age group, in the order of `age_groups`.
    pub by_age: Vec<i64>,
    pub male: i64,
    pub female: i64,
    pub total: i64,
    /// Inpatients who died (always 0 for outpatients).
    pub died: i64,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct MorbidityReport {
    #[serde(with = "iso_date")]
    #[schema(value_type = String, format = Date)]
    pub from: Date,
    #[serde(with = "iso_date")]
    #[schema(value_type = String, format = Date)]
    pub to: Date,
    pub care: MorbidityCare,
    pub age_groups: Vec<AgeGroup>,
    /// Codes by number of cases, most first.
    pub rows: Vec<MorbidityRow>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct UnitVisits {
    pub unit_id: Uuid,
    pub unit_name: String,
    /// `outpatient` or `emergency`.
    pub unit_kind: String,
    pub new_patients: i64,
    pub returning: i64,
    pub total: i64,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct OutpatientReport {
    #[serde(with = "iso_date")]
    #[schema(value_type = String, format = Date)]
    pub from: Date,
    #[serde(with = "iso_date")]
    #[schema(value_type = String, format = Date)]
    pub to: Date,
    pub units: Vec<UnitVisits>,
    pub new_patients: i64,
    pub returning: i64,
    pub total: i64,
}
