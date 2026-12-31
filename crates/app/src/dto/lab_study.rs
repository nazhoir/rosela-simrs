// SPDX-License-Identifier: AGPL-3.0-or-later
//! Shapes of anatomical pathology and microbiology.

use super::iso_date;
use rosela_domain::lab::Priority;
use rosela_domain::lab_study::{Findings, StudyKind, StudyStatus};
use rosela_domain::patient::Sex;
use serde::{Deserialize, Serialize};
use time::{Date, OffsetDateTime};
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

/// An examination of the pathology or microbiology laboratory.
#[derive(Debug, Serialize, ToSchema)]
pub struct StudyExam {
    pub id: Uuid,
    pub kind: StudyKind,
    pub code: String,
    pub name: String,
    pub tariff_id: Option<Uuid>,
    pub is_active: bool,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct StudyExamInput {
    /// Kind and code are ignored when changing an examination.
    pub kind: StudyKind,
    pub code: String,
    pub name: String,
    #[serde(default)]
    pub tariff_id: Option<Uuid>,
    #[serde(default = "crate::dto::yes")]
    pub is_active: bool,
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct StudyExamQuery {
    /// Include examinations that are no longer offered.
    #[serde(default)]
    pub all: bool,
}

/// One specimen to examine.
#[derive(Debug, Deserialize, ToSchema)]
pub struct StudyInput {
    pub exam_id: Uuid,
    pub priority: Priority,
    /// Clinical information: diagnosis, course, earlier findings.
    #[serde(default)]
    pub clinical_note: Option<String>,
    /// Jaringan payudara, darah, pus.
    pub specimen: String,
    /// Where it was taken.
    #[serde(default)]
    pub site: Option<String>,
    /// How it was taken: eksisi, FNAB, aspirasi.
    #[serde(default)]
    pub method: Option<String>,
    /// Pathology: the fixative. Microbiology: antibiotics given before.
    #[serde(default)]
    pub preparation: Option<String>,
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct StudyQuery {
    pub kind: Option<StudyKind>,
    /// Without dates, every study not yet reported, however old. With
    /// dates, the studies ordered in the period, in any state.
    #[serde(default, with = "iso_date::option")]
    #[param(value_type = Option<String>, format = Date)]
    pub from: Option<Date>,
    #[serde(default, with = "iso_date::option")]
    #[param(value_type = Option<String>, format = Date)]
    pub to: Option<Date>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct StudyReport {
    pub findings: Findings,
    /// Diagnosis or summary.
    pub conclusion: Option<String>,
    pub suggestion: Option<String>,
    pub written_by_name: String,
    #[serde(with = "time::serde::rfc3339")]
    pub written_at: OffsetDateTime,
    pub released_by_name: Option<String>,
    #[serde(with = "time::serde::rfc3339::option")]
    pub released_at: Option<OffsetDateTime>,
    pub correction_reason: Option<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct Study {
    pub id: Uuid,
    pub kind: StudyKind,
    pub number: String,
    pub visit_id: Uuid,
    pub patient_id: Uuid,
    pub mrn: String,
    pub patient_name: String,
    pub sex: Sex,
    pub age_years: i32,
    pub unit_name: String,
    pub exam_name: String,
    pub ordered_by_name: String,
    #[serde(with = "time::serde::rfc3339")]
    pub ordered_at: OffsetDateTime,
    pub priority: Priority,
    pub clinical_note: Option<String>,
    pub specimen: String,
    pub site: Option<String>,
    pub method: Option<String>,
    pub preparation: Option<String>,
    pub status: StudyStatus,
    #[serde(with = "time::serde::rfc3339::option")]
    pub received_at: Option<OffsetDateTime>,
    pub received_by_name: Option<String>,
    pub received_note: Option<String>,
    pub cancelled_reason: Option<String>,
    /// The released report in force.
    pub report: Option<StudyReport>,
    /// The report being written; only laboratory staff see it.
    pub draft: Option<StudyReport>,
    /// Released reports it replaced, newest first.
    pub earlier_reports: Vec<StudyReport>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct ReceiveInput {
    /// State of the specimen: too little, no fixative, leaking.
    #[serde(default)]
    pub note: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct StudyReportInput {
    pub findings: Findings,
    #[serde(default)]
    pub conclusion: Option<String>,
    #[serde(default)]
    pub suggestion: Option<String>,
    /// Required when a released report is replaced.
    #[serde(default)]
    pub correction_reason: Option<String>,
    /// Releases the report at once; otherwise it is kept as a draft.
    #[serde(default)]
    pub release: bool,
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct AntibiogramQuery {
    /// First day (`YYYY-MM-DD`); the first of this month by default.
    #[serde(default, with = "iso_date::option")]
    #[param(value_type = Option<String>, format = Date)]
    pub from: Option<Date>,
    /// Last day; today by default. At most 366 days after `from`.
    #[serde(default, with = "iso_date::option")]
    #[param(value_type = Option<String>, format = Date)]
    pub to: Option<Date>,
    /// Only this specimen, as written on the orders.
    pub specimen: Option<String>,
}

/// Susceptibility per organism: the first isolate of each patient.
#[derive(Debug, Serialize, ToSchema)]
pub struct Antibiogram {
    #[serde(with = "iso_date")]
    #[schema(value_type = String, format = Date)]
    pub from: Date,
    #[serde(with = "iso_date")]
    #[schema(value_type = String, format = Date)]
    pub to: Date,
    /// Fewer isolates than this give no reliable percentage (CLSI M39).
    pub minimum_isolates: i64,
    pub organisms: Vec<AntibiogramOrganism>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct AntibiogramOrganism {
    pub organism: String,
    pub isolates: i64,
    pub antibiotics: Vec<AntibiogramEntry>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct AntibiogramEntry {
    pub antibiotic: String,
    pub tested: i64,
    pub susceptible: i64,
}

/// Names used in earlier reports, to offer while typing.
#[derive(Debug, Serialize, ToSchema)]
pub struct MicrobiologyTerms {
    pub organisms: Vec<String>,
    pub antibiotics: Vec<String>,
}
