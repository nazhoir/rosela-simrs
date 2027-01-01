// SPDX-License-Identifier: AGPL-3.0-or-later
//! Quality and safety: records that belong to a day and a unit.

use super::iso_date;
use rosela_clinical_forms::{Answers, Category, Definition, Evaluation, Level};
use serde::{Deserialize, Serialize};
use time::{Date, OffsetDateTime};
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum QualityStatus {
    /// An incident that the quality team has not closed yet.
    Open,
    Closed,
    /// Entered in error.
    Voided,
}

impl QualityStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Open => "open",
            Self::Closed => "closed",
            Self::Voided => "voided",
        }
    }

    pub fn parse(s: &str) -> Self {
        match s {
            "open" => Self::Open,
            "voided" => Self::Voided,
            _ => Self::Closed,
        }
    }
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct QualityInput {
    /// Code of a form with the scope `facility`.
    pub form: String,
    #[serde(with = "iso_date")]
    #[schema(value_type = String, format = Date)]
    pub occurred_on: Date,
    #[serde(default)]
    pub unit_id: Option<Uuid>,
    /// The patient an incident or an infection is about.
    #[serde(default)]
    pub patient_id: Option<Uuid>,
    /// The building work, for a form of the category `construction`.
    #[serde(default)]
    pub project_id: Option<Uuid>,
    #[schema(value_type = BTreeMap<String, serde_json::Value>)]
    pub answers: Answers,
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct QualityQuery {
    pub category: Option<Category>,
    pub form: Option<String>,
    pub unit_id: Option<Uuid>,
    pub level: Option<Level>,
    pub project_id: Option<Uuid>,
    /// First day (`YYYY-MM-DD`); the first of this month by default.
    #[serde(default, with = "iso_date::option")]
    #[param(value_type = Option<String>, format = Date)]
    pub from: Option<Date>,
    /// Last day; today by default. At most 366 days after `from`.
    #[serde(default, with = "iso_date::option")]
    #[param(value_type = Option<String>, format = Date)]
    pub to: Option<Date>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct QualityEntry {
    pub id: Uuid,
    pub form: String,
    pub title: String,
    pub category: Category,
    #[serde(with = "iso_date")]
    #[schema(value_type = String, format = Date)]
    pub occurred_on: Date,
    pub unit_id: Option<Uuid>,
    pub unit_name: Option<String>,
    pub mrn: Option<String>,
    pub patient_name: Option<String>,
    pub outcome: Option<String>,
    pub level: Option<Level>,
    pub status: QualityStatus,
    pub author_name: String,
    pub project_id: Option<Uuid>,
    pub project_name: Option<String>,
    #[serde(with = "time::serde::rfc3339")]
    pub created_at: OffsetDateTime,
    /// The answers, to show the main ones in a list.
    #[schema(value_type = BTreeMap<String, serde_json::Value>)]
    pub answers: Answers,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct QualityRecord {
    #[serde(flatten)]
    pub entry: QualityEntry,
    pub definition: Definition,
    pub result: Evaluation,
    pub follow_ups: Vec<FollowUp>,
    #[serde(with = "time::serde::rfc3339::option")]
    pub voided_at: Option<OffsetDateTime>,
    pub voided_by_name: Option<String>,
    pub void_reason: Option<String>,
    /// The viewer may mark it as entered in error.
    pub voidable: bool,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct FollowUp {
    pub note: String,
    pub author_name: String,
    #[serde(with = "time::serde::rfc3339")]
    pub created_at: OffsetDateTime,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct FollowUpInput {
    pub note: String,
    /// Closes the incident with this note.
    #[serde(default)]
    pub close: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum QualityPeriod {
    Day,
    Month,
    Year,
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct QualitySummaryQuery {
    pub form: String,
    pub unit_id: Option<Uuid>,
    /// First day; the first of this month by default.
    #[serde(default, with = "iso_date::option")]
    #[param(value_type = Option<String>, format = Date)]
    pub from: Option<Date>,
    /// Last day; today by default. At most five years after `from`.
    #[serde(default, with = "iso_date::option")]
    #[param(value_type = Option<String>, format = Date)]
    pub to: Option<Date>,
    /// One column for each day, month or year.
    #[param(inline)]
    pub period: QualityPeriod,
    /// One row for each `unit`, `level`, or answer to this question; one
    /// row in all when left out.
    pub by: Option<String>,
}

/// Records of a form counted over time.
#[derive(Debug, Serialize, ToSchema)]
pub struct QualitySummary {
    #[serde(with = "iso_date")]
    #[schema(value_type = String, format = Date)]
    pub from: Date,
    #[serde(with = "iso_date")]
    #[schema(value_type = String, format = Date)]
    pub to: Date,
    /// `2026-12-31`, `2026-12` or `2026`, in order, only those with records.
    pub periods: Vec<String>,
    pub rows: Vec<QualitySummaryRow>,
    pub total: QualityTally,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct QualitySummaryRow {
    /// Empty for records without a unit, level or answer.
    pub label: Option<String>,
    /// One for each period.
    pub cells: Vec<QualityTally>,
    pub total: QualityTally,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct QualityTally {
    pub records: i64,
    /// Sums of the numbers, by question.
    pub totals: std::collections::BTreeMap<String, f64>,
    /// Rates by measure; left out where there was nothing to count over.
    pub rates: std::collections::BTreeMap<String, f64>,
}
