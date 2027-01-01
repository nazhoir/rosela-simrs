// SPDX-License-Identifier: AGPL-3.0-or-later
//! Shapes of radiology: examinations, orders, the worklist and reports.

use super::iso_date;
use rosela_domain::lab::Priority;
use rosela_domain::patient::Sex;
use rosela_domain::radiology::{DoseUnit, Modality, RadiologyStatus};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use time::{Date, OffsetDateTime};
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

#[derive(Debug, Serialize, ToSchema)]
pub struct RadiologyExam {
    pub id: Uuid,
    pub code: String,
    pub name: String,
    pub modality: Modality,
    pub body_part: Option<String>,
    pub loinc_code: Option<String>,
    pub tariff_id: Option<Uuid>,
    pub is_active: bool,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct RadiologyExamInput {
    /// Ignored when changing an examination.
    pub code: String,
    pub name: String,
    pub modality: Modality,
    #[serde(default)]
    pub body_part: Option<String>,
    #[serde(default)]
    pub loinc_code: Option<String>,
    #[serde(default)]
    pub tariff_id: Option<Uuid>,
    #[serde(default = "crate::dto::yes")]
    pub is_active: bool,
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct RadiologyExamQuery {
    #[serde(default)]
    pub all: bool,
}

/// Examinations ordered for a visit; each becomes its own order with its
/// own accession number.
#[derive(Debug, Deserialize, ToSchema)]
pub struct RadiologyOrderInput {
    pub exam_ids: Vec<Uuid>,
    pub priority: Priority,
    #[serde(default)]
    pub clinical_note: Option<String>,
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct RadiologyQuery {
    /// Day of the visits (`YYYY-MM-DD`); today in the facility's time zone by default.
    #[serde(default, with = "iso_date::option")]
    #[param(value_type = Option<String>, format = Date)]
    pub date: Option<Date>,
    pub status: Option<RadiologyStatus>,
    pub modality: Option<Modality>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct RadiologyReport {
    pub findings: String,
    pub impression: String,
    pub reporter_name: String,
    #[serde(with = "time::serde::rfc3339")]
    pub reported_at: OffsetDateTime,
    /// Set on an addendum to an earlier report.
    pub addendum_reason: Option<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct RadiologyOrder {
    pub id: Uuid,
    /// Also the DICOM accession number.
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
    pub unit_name: String,
    pub exam_name: String,
    pub modality: Modality,
    pub body_part: Option<String>,
    pub ordered_by_name: String,
    #[serde(with = "time::serde::rfc3339")]
    pub ordered_at: OffsetDateTime,
    pub priority: Priority,
    pub clinical_note: Option<String>,
    pub status: RadiologyStatus,
    #[serde(with = "time::serde::rfc3339::option")]
    pub performed_at: Option<OffsetDateTime>,
    pub performed_by_name: Option<String>,
    pub study_instance_uid: Option<String>,
    pub performed_note: Option<String>,
    /// What the modality stated, when it was written down.
    pub exposure: Option<Exposure>,
    pub cancelled_reason: Option<String>,
    /// The report in force.
    pub report: Option<RadiologyReport>,
    /// Earlier reports an addendum followed, newest first.
    pub earlier_reports: Vec<RadiologyReport>,
    /// Opens the study in the facility's PACS viewer, when one is set up.
    pub viewer_link: Option<String>,
}

/// The settings and radiation dose of an exam with X-rays.
#[derive(Debug, Clone, Default, Serialize, Deserialize, ToSchema)]
pub struct Exposure {
    /// Tube voltage, kV.
    #[schema(value_type = Option<String>, example = "70")]
    #[serde(default, with = "rust_decimal::serde::str_option")]
    pub tube_voltage: Option<Decimal>,
    /// Tube current and time, mAs.
    #[schema(value_type = Option<String>, example = "12.5")]
    #[serde(default, with = "rust_decimal::serde::str_option")]
    pub tube_charge: Option<Decimal>,
    /// How many exposures.
    #[serde(default)]
    pub exposures: Option<i16>,
    /// The dose, in `dose_unit`; both or neither.
    #[schema(value_type = Option<String>, example = "0.35")]
    #[serde(default, with = "rust_decimal::serde::str_option")]
    pub dose: Option<Decimal>,
    #[serde(default)]
    pub dose_unit: Option<DoseUnit>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct PerformInput {
    /// DICOM Study Instance UID, when the modality or PACS shows it.
    #[serde(default)]
    pub study_instance_uid: Option<String>,
    /// Contrast, exposure or anything the radiologist should know.
    #[serde(default)]
    pub note: Option<String>,
    #[serde(default)]
    pub exposure: Option<Exposure>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct ReportInput {
    pub findings: String,
    pub impression: String,
    /// Required for an addendum to a released report.
    #[serde(default)]
    pub addendum_reason: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct RadiologySettings {
    /// PACS viewer URL with `{accession}` and/or `{study_uid}`.
    pub viewer_url: Option<String>,
}
