// SPDX-License-Identifier: AGPL-3.0-or-later
//! Shapes of the laboratory: the test list, orders and results.

use super::iso_date;
use rosela_domain::lab::{LabOrderStatus, PatientRange, Priority, ResultFlag, Specimen, ValueType};
use rosela_domain::patient::Sex;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use time::{Date, OffsetDateTime};
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

#[derive(Debug, Serialize, ToSchema)]
pub struct LabTest {
    pub id: Uuid,
    pub code: String,
    pub name: String,
    /// Group on the order form and the report, for example Hematologi.
    pub section: String,
    pub specimen: Specimen,
    pub value_type: ValueType,
    pub unit: Option<String>,
    #[schema(value_type = Option<String>, example = "12")]
    #[serde(with = "rust_decimal::serde::str_option")]
    pub reference_low: Option<Decimal>,
    #[schema(value_type = Option<String>, example = "16")]
    #[serde(with = "rust_decimal::serde::str_option")]
    pub reference_high: Option<Decimal>,
    pub reference_text: Option<String>,
    #[schema(value_type = Option<String>, example = "7")]
    #[serde(with = "rust_decimal::serde::str_option")]
    pub critical_low: Option<Decimal>,
    #[schema(value_type = Option<String>, example = "20")]
    #[serde(with = "rust_decimal::serde::str_option")]
    pub critical_high: Option<Decimal>,
    /// Ranges by sex and age; the first that fits the patient is used, else
    /// the range above.
    pub ranges: Vec<PatientRange>,
    pub loinc_code: Option<String>,
    pub tariff_id: Option<Uuid>,
    pub position: i32,
    pub is_active: bool,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct LabTestInput {
    /// Ignored when changing a test.
    pub code: String,
    pub name: String,
    pub section: String,
    pub specimen: Specimen,
    pub value_type: ValueType,
    #[serde(default)]
    pub unit: Option<String>,
    #[schema(value_type = Option<String>)]
    #[serde(default, with = "rust_decimal::serde::str_option")]
    pub reference_low: Option<Decimal>,
    #[schema(value_type = Option<String>)]
    #[serde(default, with = "rust_decimal::serde::str_option")]
    pub reference_high: Option<Decimal>,
    #[serde(default)]
    pub reference_text: Option<String>,
    #[schema(value_type = Option<String>)]
    #[serde(default, with = "rust_decimal::serde::str_option")]
    pub critical_low: Option<Decimal>,
    #[schema(value_type = Option<String>)]
    #[serde(default, with = "rust_decimal::serde::str_option")]
    pub critical_high: Option<Decimal>,
    #[serde(default)]
    pub ranges: Vec<PatientRange>,
    #[serde(default)]
    pub loinc_code: Option<String>,
    #[serde(default)]
    pub tariff_id: Option<Uuid>,
    #[serde(default)]
    pub position: i32,
    #[serde(default = "crate::dto::yes")]
    pub is_active: bool,
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct LabTestQuery {
    /// Include tests that are no longer offered.
    #[serde(default)]
    pub all: bool,
}

/// Tests ordered as one, for example Darah lengkap.
#[derive(Debug, Serialize, ToSchema)]
pub struct LabPanel {
    pub id: Uuid,
    pub code: String,
    pub name: String,
    pub tariff_id: Option<Uuid>,
    /// In the order they are reported.
    pub test_ids: Vec<Uuid>,
    pub position: i32,
    pub is_active: bool,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct LabPanelInput {
    /// Ignored when changing a panel.
    pub code: String,
    pub name: String,
    /// Charged once for the panel; without one each test is charged.
    #[serde(default)]
    pub tariff_id: Option<Uuid>,
    pub test_ids: Vec<Uuid>,
    #[serde(default)]
    pub position: i32,
    #[serde(default = "crate::dto::yes")]
    pub is_active: bool,
}

/// Tests ordered for a visit, during its examination.
#[derive(Debug, Deserialize, ToSchema)]
pub struct LabOrderInput {
    #[serde(default)]
    pub test_ids: Vec<Uuid>,
    /// Panels, whose tests are added. A test ordered twice is done once.
    #[serde(default)]
    pub panel_ids: Vec<Uuid>,
    pub priority: Priority,
    /// Clinical information for the laboratory: suspected diagnosis, drugs.
    #[serde(default)]
    pub clinical_note: Option<String>,
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct LabQuery {
    /// Day of the visits (`YYYY-MM-DD`); today in the facility's time zone by default.
    #[serde(default, with = "iso_date::option")]
    #[param(value_type = Option<String>, format = Date)]
    pub date: Option<Date>,
    pub status: Option<LabOrderStatus>,
}

/// An order in the laboratory's work list.
#[derive(Debug, Serialize, ToSchema)]
pub struct LabOrderEntry {
    pub id: Uuid,
    pub number: String,
    pub visit_id: Uuid,
    pub patient_id: Uuid,
    pub mrn: String,
    pub patient_name: String,
    pub sex: Sex,
    pub age_years: i32,
    pub unit_name: String,
    pub queue_code: String,
    pub ordered_by_name: String,
    #[serde(with = "time::serde::rfc3339")]
    pub ordered_at: OffsetDateTime,
    pub priority: Priority,
    pub status: LabOrderStatus,
    pub item_count: i64,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct LabResult {
    #[schema(value_type = Option<String>, example = "13.2")]
    #[serde(with = "rust_decimal::serde::str_option")]
    pub value_numeric: Option<Decimal>,
    pub value_text: Option<String>,
    pub flag: ResultFlag,
    pub note: Option<String>,
    pub entered_by_name: String,
    #[serde(with = "time::serde::rfc3339")]
    pub entered_at: OffsetDateTime,
    /// Why a released value was changed.
    pub correction_reason: Option<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct LabOrderItem {
    pub id: Uuid,
    pub test_id: Uuid,
    pub test_name: String,
    pub section: String,
    /// The panel it was ordered in.
    pub panel_name: Option<String>,
    pub specimen: Specimen,
    pub value_type: ValueType,
    pub unit: Option<String>,
    /// The reference as printed: "12 - 16" or "Negatif".
    pub reference: Option<String>,
    /// The value in force.
    pub result: Option<LabResult>,
    /// Earlier values this one replaced, newest first.
    pub replaced: Vec<LabResult>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct LabOrder {
    pub entry: LabOrderEntry,
    pub clinical_note: Option<String>,
    #[serde(with = "time::serde::rfc3339::option")]
    pub collected_at: Option<OffsetDateTime>,
    pub collected_by_name: Option<String>,
    #[serde(with = "time::serde::rfc3339::option")]
    pub validated_at: Option<OffsetDateTime>,
    pub validated_by_name: Option<String>,
    pub conclusion: Option<String>,
    pub suggestion: Option<String>,
    /// The doctor responsible for the laboratory when it was released.
    pub responsible_name: Option<String>,
    pub cancelled_reason: Option<String>,
    /// A released result is critical: the ordering doctor must be told.
    pub has_critical: bool,
    pub items: Vec<LabOrderItem>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct ResultInput {
    pub order_item_id: Uuid,
    /// A number (`13.2`) for numeric tests, text otherwise.
    pub value: String,
    /// For text results: outside the reference.
    #[serde(default)]
    pub abnormal: bool,
    #[serde(default)]
    pub note: Option<String>,
}

/// Values entered for some or all tests of a collected order. After
/// validation, each changed value needs a correction reason.
#[derive(Debug, Deserialize, ToSchema)]
pub struct ResultsInput {
    pub items: Vec<ResultInput>,
    #[serde(default)]
    pub correction_reason: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct ValidateInput {
    /// The validator's interpretation, printed on the report.
    #[serde(default)]
    pub conclusion: Option<String>,
    /// What the validator suggests: a repeat, a further test.
    #[serde(default)]
    pub suggestion: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct CancelOrderInput {
    pub reason: String,
}
