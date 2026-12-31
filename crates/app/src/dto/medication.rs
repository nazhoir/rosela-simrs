// SPDX-License-Identifier: AGPL-3.0-or-later
//! Drugs of a visit after the handover: doses given, goods used without a
//! prescription, returns from the ward; and what decides the price of a
//! drug.

use rosela_domain::emr::{DrugKind, Route};
use rosela_domain::inpatient::CareClass;
use rosela_domain::medication::{DoseStatus, PrescriptionPurpose, PriceBasis, PriceCare};
use rosela_domain::visit::Payer;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use utoipa::ToSchema;
use uuid::Uuid;

/// The drugs of a visit and what became of them.
#[derive(Debug, Serialize, ToSchema)]
pub struct VisitMedication {
    pub drugs: Vec<HandedDrug>,
    /// Newest first.
    pub doses: Vec<Dose>,
    /// Goods used without a prescription.
    pub used: Vec<UsedDrug>,
    pub returned: Vec<ReturnedDrug>,
    /// Doses can be recorded: the visit is open or just ended.
    pub can_record: bool,
    /// Goods can be used and returned: the visit is not paid yet.
    pub can_bill: bool,
}

/// A drug the pharmacy handed over, or a compounded one.
#[derive(Debug, Serialize, ToSchema)]
pub struct HandedDrug {
    /// The drug, or none for a compounded one.
    pub dispense_item_id: Option<Uuid>,
    pub compound_id: Option<Uuid>,
    pub name: String,
    /// How it was compounded.
    pub method: Option<String>,
    pub unit: String,
    pub dose: String,
    pub frequency: String,
    pub route: Route,
    pub instructions: Option<String>,
    pub purpose: PrescriptionPurpose,
    /// Needs a second person to check it.
    pub high_alert: bool,
    #[serde(with = "time::serde::rfc3339")]
    pub dispensed_at: OffsetDateTime,
    #[schema(value_type = String, example = "150000.00")]
    #[serde(with = "rust_decimal::serde::str")]
    pub quantity: Decimal,
    #[schema(value_type = String, example = "150000.00")]
    #[serde(with = "rust_decimal::serde::str")]
    pub given: Decimal,
    #[schema(value_type = String, example = "150000.00")]
    #[serde(with = "rust_decimal::serde::str")]
    pub returned: Decimal,
    #[schema(value_type = String, example = "150000.00")]
    #[serde(with = "rust_decimal::serde::str")]
    pub left: Decimal,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct Dose {
    pub id: Uuid,
    pub drug_name: String,
    pub dose: String,
    pub route: Route,
    pub status: DoseStatus,
    #[schema(value_type = String, example = "150000.00")]
    #[serde(with = "rust_decimal::serde::str")]
    pub quantity: Decimal,
    #[serde(with = "time::serde::rfc3339")]
    pub given_at: OffsetDateTime,
    pub note: Option<String>,
    pub recorded_by_name: String,
    pub checked_by_name: Option<String>,
    #[serde(with = "time::serde::rfc3339::option")]
    pub cancelled_at: Option<OffsetDateTime>,
    pub cancel_reason: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct DoseInput {
    /// Either a drug handed over
    #[serde(default)]
    pub dispense_item_id: Option<Uuid>,
    /// or a compounded one.
    #[serde(default)]
    pub compound_id: Option<Uuid>,
    pub status: DoseStatus,
    /// Units taken from what the patient has; required when given.
    #[schema(value_type = Option<String>, example = "150000.00")]
    #[serde(default, with = "rust_decimal::serde::str_option")]
    pub quantity: Option<Decimal>,
    /// As prescribed when left out.
    #[serde(default)]
    pub dose: Option<String>,
    /// Now when left out.
    #[serde(default, with = "time::serde::rfc3339::option")]
    pub given_at: Option<OffsetDateTime>,
    /// Required when the dose was not given.
    #[serde(default)]
    pub note: Option<String>,
    /// The employee who checked a high alert drug.
    #[serde(default)]
    pub checked_by: Option<Uuid>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct CancelEntry {
    pub reason: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct UsedDrug {
    pub id: Uuid,
    pub drug_name: String,
    pub unit: String,
    #[schema(value_type = String, example = "150000.00")]
    #[serde(with = "rust_decimal::serde::str")]
    pub quantity: Decimal,
    #[schema(value_type = String, example = "150000.00")]
    #[serde(with = "rust_decimal::serde::str")]
    pub unit_price: Decimal,
    pub note: Option<String>,
    pub used_by_name: String,
    #[serde(with = "time::serde::rfc3339")]
    pub used_at: OffsetDateTime,
    #[serde(with = "time::serde::rfc3339::option")]
    pub cancelled_at: Option<OffsetDateTime>,
    pub cancel_reason: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct UseInput {
    #[serde(default)]
    pub items: Vec<UsedItem>,
    #[serde(default)]
    pub note: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct UsedItem {
    pub drug_id: Uuid,
    #[schema(value_type = String, example = "150000.00")]
    #[serde(with = "rust_decimal::serde::str")]
    pub quantity: Decimal,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ReturnedDrug {
    pub number: String,
    pub reason: String,
    pub created_by_name: String,
    #[serde(with = "time::serde::rfc3339")]
    pub created_at: OffsetDateTime,
    pub drug_name: String,
    pub unit: String,
    #[schema(value_type = String, example = "150000.00")]
    #[serde(with = "rust_decimal::serde::str")]
    pub quantity: Decimal,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct DrugReturnInput {
    pub reason: String,
    #[serde(default)]
    pub items: Vec<ReturnedItem>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct ReturnedItem {
    pub dispense_item_id: Uuid,
    #[schema(value_type = String, example = "150000.00")]
    #[serde(with = "rust_decimal::serde::str")]
    pub quantity: Decimal,
}

/// What a drug costs and what the pharmacy charges on top.
#[derive(Debug, Serialize, ToSchema)]
pub struct DrugPricing {
    /// Prices go up to a multiple of this; 0 keeps them.
    #[schema(value_type = String, example = "150000.00")]
    #[serde(with = "rust_decimal::serde::str")]
    pub round_to: Decimal,
    /// Embalase, for each drug handed over.
    #[schema(value_type = String, example = "150000.00")]
    #[serde(with = "rust_decimal::serde::str")]
    pub packaging_fee: Decimal,
    /// Tuslah, for each drug handed over.
    #[schema(value_type = String, example = "150000.00")]
    #[serde(with = "rust_decimal::serde::str")]
    pub service_fee: Decimal,
    /// The value added tax in the prices, counted in reports only.
    #[schema(value_type = String, example = "11.00")]
    #[serde(with = "rust_decimal::serde::str")]
    pub vat_percent: Decimal,
    pub rules: Vec<DrugPriceRule>,
    pub methods: Vec<CompoundingMethod>,
}

/// Whatever is left out fits everything; the most precise rule counts.
#[derive(Debug, Serialize, ToSchema)]
pub struct DrugPriceRule {
    pub care: Option<PriceCare>,
    pub payer: Option<Payer>,
    pub care_class: Option<CareClass>,
    pub drug_kind: Option<DrugKind>,
    pub basis: PriceBasis,
    /// Added to the basis; below zero takes off.
    #[schema(value_type = String, example = "150000.00")]
    #[serde(with = "rust_decimal::serde::str")]
    pub percent: Decimal,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct CompoundingMethod {
    pub name: String,
    /// What comes out of it, such as a capsule.
    pub unit: String,
    /// For each compounded drug.
    #[schema(value_type = String, example = "150000.00")]
    #[serde(with = "rust_decimal::serde::str")]
    pub fee: Decimal,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct DrugPricingInput {
    #[schema(value_type = String, example = "150000.00")]
    #[serde(with = "rust_decimal::serde::str")]
    pub round_to: Decimal,
    #[schema(value_type = String, example = "150000.00")]
    #[serde(with = "rust_decimal::serde::str")]
    pub packaging_fee: Decimal,
    #[schema(value_type = String, example = "150000.00")]
    #[serde(with = "rust_decimal::serde::str")]
    pub service_fee: Decimal,
    /// The value added tax in the prices; zero when left out.
    #[schema(value_type = Option<String>, example = "11.00")]
    #[serde(default, with = "rust_decimal::serde::str_option")]
    pub vat_percent: Option<Decimal>,
    #[serde(default)]
    pub rules: Vec<DrugPriceRuleInput>,
    #[serde(default)]
    pub methods: Vec<CompoundingMethodInput>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct DrugPriceRuleInput {
    #[serde(default)]
    pub care: Option<PriceCare>,
    #[serde(default)]
    pub payer: Option<Payer>,
    #[serde(default)]
    pub care_class: Option<CareClass>,
    #[serde(default)]
    pub drug_kind: Option<DrugKind>,
    pub basis: PriceBasis,
    #[schema(value_type = String, example = "150000.00")]
    #[serde(with = "rust_decimal::serde::str")]
    pub percent: Decimal,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct CompoundingMethodInput {
    pub name: String,
    pub unit: String,
    #[schema(value_type = String, example = "150000.00")]
    #[serde(with = "rust_decimal::serde::str")]
    pub fee: Decimal,
}
