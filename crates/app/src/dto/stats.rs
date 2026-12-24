// SPDX-License-Identifier: AGPL-3.0-or-later
//! Basic statistics of a facility over a range of days.

use super::iso_date;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use time::Date;
use utoipa::{IntoParams, ToSchema};

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct StatisticsQuery {
    /// First day (`YYYY-MM-DD`); 29 days before `to` by default.
    #[serde(default, with = "iso_date::option")]
    #[param(value_type = Option<String>, format = Date)]
    pub from: Option<Date>,
    /// Last day; today in the facility's time zone by default. At most 366
    /// days after `from`.
    #[serde(default, with = "iso_date::option")]
    #[param(value_type = Option<String>, format = Date)]
    pub to: Option<Date>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct Statistics {
    #[schema(value_type = String, format = Date)]
    #[serde(with = "iso_date")]
    pub from: Date,
    #[schema(value_type = String, format = Date)]
    #[serde(with = "iso_date")]
    pub to: Date,
    /// Visits not cancelled.
    pub visits: i64,
    pub cancelled_visits: i64,
    /// Patients with at least one visit in the range.
    pub patients: i64,
    /// Of those, patients whose first visit at the facility was in the range.
    pub new_patients: i64,
    pub per_day: Vec<DayCount>,
    /// Per unit; `key` is the unit kind, `label` its name.
    pub per_unit: Vec<Count>,
    /// Per payer code (`self_pay`, `bpjs`).
    pub per_payer: Vec<Count>,
    /// The ten most frequent diagnoses; `key` is the ICD-10 code.
    pub top_diagnoses: Vec<Count>,
    /// Emergency visits by triage level (`1` to `5`, `none`).
    pub emergency_triage: Vec<Count>,
    /// Emergency visits by disposition (`open` while still there).
    pub emergency_disposition: Vec<Count>,
    pub lab_orders: i64,
    pub radiology_orders: i64,
    /// Prescriptions handed out by the pharmacy.
    pub dispenses: i64,
    /// Paid invoices and the sum received; only for those who may read
    /// invoices.
    pub paid_invoices: Option<i64>,
    #[schema(value_type = Option<String>, example = "1250000.00")]
    pub receipts: Option<Decimal>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct DayCount {
    #[schema(value_type = String, format = Date)]
    #[serde(with = "iso_date")]
    pub day: Date,
    pub visits: i64,
    pub cancelled: i64,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct Count {
    pub key: String,
    pub label: Option<String>,
    pub count: i64,
}
