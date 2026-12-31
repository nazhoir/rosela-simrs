// SPDX-License-Identifier: AGPL-3.0-or-later
//! The blood bank.

use super::iso_date;
use rosela_domain::blood::{
    BagKind, BagStatus, BloodGroup, BloodTest, ComponentKind, DonationKind, DonationStatus, Rhesus,
};
use rosela_domain::patient::Sex;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use time::{Date, OffsetDateTime};
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

#[derive(Debug, Serialize, ToSchema)]
pub struct BloodComponent {
    pub id: Uuid,
    pub code: String,
    pub name: String,
    pub kind: ComponentKind,
    /// Days it keeps after it was collected.
    pub shelf_days: i16,
    #[schema(value_type = String, example = "150000.00")]
    #[serde(with = "rust_decimal::serde::str")]
    pub price: Decimal,
    pub is_active: bool,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct BloodComponentInput {
    pub code: String,
    pub name: String,
    pub kind: ComponentKind,
    /// Days it keeps after it was collected.
    pub shelf_days: i16,
    #[schema(value_type = String, example = "150000.00")]
    #[serde(with = "rust_decimal::serde::str")]
    pub price: Decimal,
    #[serde(default = "crate::dto::yes")]
    pub is_active: bool,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct Donor {
    pub id: Uuid,
    pub number: String,
    pub full_name: String,
    pub nik: Option<String>,
    pub sex: Sex,
    #[schema(value_type = String, format = Date)]
    #[serde(with = "iso_date")]
    pub birth_date: Date,
    pub blood_group: BloodGroup,
    pub rhesus: Rhesus,
    pub phone: Option<String>,
    pub address: Option<String>,
    /// May not give blood now.
    pub deferred: bool,
    #[serde(with = "iso_date::option")]
    #[schema(value_type = Option<String>, format = Date)]
    pub deferred_until: Option<Date>,
    pub defer_reason: Option<String>,
    pub donations: i64,
    #[serde(with = "iso_date::option")]
    #[schema(value_type = Option<String>, format = Date)]
    pub last_donation: Option<Date>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct DonorInput {
    pub full_name: String,
    #[serde(default)]
    pub nik: Option<String>,
    pub sex: Sex,
    #[schema(value_type = String, format = Date)]
    #[serde(with = "iso_date")]
    pub birth_date: Date,
    pub blood_group: BloodGroup,
    pub rhesus: Rhesus,
    #[serde(default)]
    pub phone: Option<String>,
    #[serde(default)]
    pub address: Option<String>,
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct DonorQuery {
    /// Name, number, NIK or phone.
    pub q: Option<String>,
    /// Only donors who may not give now.
    pub deferred: Option<bool>,
}

/// Bars a donor from giving, or lifts that when there is no reason.
#[derive(Debug, Deserialize, ToSchema)]
pub struct DonorDeferral {
    #[serde(default)]
    pub reason: Option<String>,
    /// The last day; without one, until someone lifts it.
    #[serde(default, with = "iso_date::option")]
    #[schema(value_type = Option<String>, format = Date)]
    pub until: Option<Date>,
}

/// Tests for infections that blood can carry. All but malaria are required.
#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct DonationTests {
    pub hiv: BloodTest,
    pub hbsag: BloodTest,
    pub hcv: BloodTest,
    pub syphilis: BloodTest,
    pub malaria: BloodTest,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct Donation {
    pub id: Uuid,
    pub number: String,
    pub donor_number: String,
    pub donor_name: String,
    pub blood_group: BloodGroup,
    pub rhesus: Rhesus,
    pub donor_id: Uuid,
    #[schema(value_type = String, format = Date)]
    #[serde(with = "iso_date")]
    pub donated_on: Date,
    pub kind: DonationKind,
    pub place: Option<String>,
    pub bag_kind: BagKind,
    /// 350 or 450.
    pub volume_ml: i16,
    #[schema(value_type = String, example = "60.5")]
    #[serde(with = "rust_decimal::serde::str")]
    pub weight_kg: Decimal,
    /// In g/dL.
    #[schema(value_type = String, example = "60.5")]
    #[serde(with = "rust_decimal::serde::str")]
    pub haemoglobin: Decimal,
    pub systolic: i16,
    pub diastolic: i16,
    /// Why a doctor lets someone give who does not meet every criterion.
    pub exception: Option<String>,
    pub tests: DonationTests,
    pub tested_by_name: Option<String>,
    pub status: DonationStatus,
    pub reject_reason: Option<String>,
    pub created_by_name: String,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct DonationInput {
    pub donor_id: Uuid,
    #[schema(value_type = String, format = Date)]
    #[serde(with = "iso_date")]
    pub donated_on: Date,
    pub kind: DonationKind,
    #[serde(default)]
    pub place: Option<String>,
    pub bag_kind: BagKind,
    /// 350 or 450.
    pub volume_ml: i16,
    #[schema(value_type = String, example = "60.5")]
    #[serde(with = "rust_decimal::serde::str")]
    pub weight_kg: Decimal,
    /// In g/dL.
    #[schema(value_type = String, example = "60.5")]
    #[serde(with = "rust_decimal::serde::str")]
    pub haemoglobin: Decimal,
    pub systolic: i16,
    pub diastolic: i16,
    /// Why a doctor lets someone give who does not meet every criterion.
    #[serde(default)]
    pub exception: Option<String>,
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct DonationQuery {
    /// The whole history of one donor; the period is then left out.
    pub donor_id: Option<Uuid>,
    pub status: Option<DonationStatus>,
    #[serde(default, with = "iso_date::option")]
    #[param(value_type = Option<String>, format = Date)]
    pub from: Option<Date>,
    #[serde(default, with = "iso_date::option")]
    #[param(value_type = Option<String>, format = Date)]
    pub to: Option<Date>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct BloodReason {
    pub reason: String,
}

/// Which components a donation is made into.
#[derive(Debug, Deserialize, ToSchema)]
pub struct Separation {
    #[serde(default)]
    pub component_ids: Vec<Uuid>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct BloodBag {
    pub id: Uuid,
    pub number: String,
    pub component_id: Uuid,
    pub component: String,
    pub kind: ComponentKind,
    pub blood_group: BloodGroup,
    pub rhesus: Rhesus,
    /// The blood centre it came from; none when collected here.
    pub source: Option<String>,
    #[schema(value_type = String, format = Date)]
    #[serde(with = "iso_date")]
    pub collected_on: Date,
    #[schema(value_type = String, format = Date)]
    #[serde(with = "iso_date")]
    pub expires_on: Date,
    pub expired: bool,
    pub status: BagStatus,
    #[schema(value_type = String, example = "150000.00")]
    #[serde(with = "rust_decimal::serde::str")]
    pub price: Decimal,
    pub discard_reason: Option<String>,
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct BloodStockQuery {
    /// In stock by default.
    pub status: Option<BagStatus>,
    /// For bags that are no longer in stock: when they were collected.
    #[serde(default, with = "iso_date::option")]
    #[param(value_type = Option<String>, format = Date)]
    pub from: Option<Date>,
    #[serde(default, with = "iso_date::option")]
    #[param(value_type = Option<String>, format = Date)]
    pub to: Option<Date>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct PurchasedBag {
    pub number: String,
    pub component_id: Uuid,
    pub blood_group: BloodGroup,
    pub rhesus: Rhesus,
    #[schema(value_type = String, format = Date)]
    #[serde(with = "iso_date")]
    pub collected_on: Date,
    #[schema(value_type = String, format = Date)]
    #[serde(with = "iso_date")]
    pub expires_on: Date,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct PurchasedBags {
    /// The blood centre they came from.
    pub source: String,
    #[serde(default)]
    pub bags: Vec<PurchasedBag>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct BloodIssue {
    pub id: Uuid,
    pub number: String,
    pub visit_id: Option<Uuid>,
    pub mrn: Option<String>,
    pub recipient: String,
    pub destination: Option<String>,
    pub blood_group: BloodGroup,
    pub rhesus: Rhesus,
    pub crossmatch: String,
    pub received_by: String,
    pub exception: Option<String>,
    pub note: Option<String>,
    #[schema(value_type = String, example = "150000.00")]
    #[serde(with = "rust_decimal::serde::str")]
    pub total: Decimal,
    #[serde(with = "time::serde::rfc3339")]
    pub issued_at: OffsetDateTime,
    pub issued_by_name: String,
    pub void_reason: Option<String>,
    pub bags: Vec<BloodBag>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct BloodIssueInput {
    /// The visit of a patient here.
    #[serde(default)]
    pub visit_id: Option<Uuid>,
    /// The name of someone elsewhere.
    #[serde(default)]
    pub recipient: Option<String>,
    #[serde(default)]
    pub destination: Option<String>,
    /// Of the recipient.
    pub blood_group: BloodGroup,
    pub rhesus: Rhesus,
    /// What the cross-match showed, and who did it.
    pub crossmatch: String,
    pub received_by: String,
    #[serde(default)]
    pub bag_ids: Vec<Uuid>,
    /// Whose order it is to give blood of another group.
    #[serde(default)]
    pub exception: Option<String>,
    #[serde(default)]
    pub note: Option<String>,
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct BloodIssueQuery {
    /// Everything for one visit; the period is then left out.
    pub visit_id: Option<Uuid>,
    #[serde(default, with = "iso_date::option")]
    #[param(value_type = Option<String>, format = Date)]
    pub from: Option<Date>,
    #[serde(default, with = "iso_date::option")]
    #[param(value_type = Option<String>, format = Date)]
    pub to: Option<Date>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct BloodIssueVoid {
    pub reason: String,
    /// The bags cannot go back into the stock.
    #[serde(default)]
    pub discard: bool,
}
