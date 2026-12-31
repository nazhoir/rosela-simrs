// SPDX-License-Identifier: AGPL-3.0-or-later
//! Drugs sold without a visit, and what buyers bring back.

use super::iso_date;
use rosela_domain::billing::MoneyMethod;
use rosela_domain::medication::SaleKind;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use time::{Date, OffsetDateTime};
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct SaleQuery {
    pub from: Option<Date>,
    pub to: Option<Date>,
    pub kind: Option<SaleKind>,
    /// Part of the number, buyer or prescriber.
    pub q: Option<String>,
}

/// One sale in the list.
#[derive(Debug, Serialize, ToSchema)]
pub struct Sale {
    pub id: Uuid,
    pub number: String,
    pub kind: SaleKind,
    pub store_id: Uuid,
    pub store_name: String,
    pub buyer_name: String,
    pub prescriber: Option<String>,
    #[schema(value_type = String, example = "10.00")]
    #[serde(with = "rust_decimal::serde::str")]
    pub total: Decimal,
    /// What the goods given back were worth.
    #[schema(value_type = String, example = "10.00")]
    #[serde(with = "rust_decimal::serde::str")]
    pub returned: Decimal,
    /// Still owed; zero when paid at once.
    #[schema(value_type = String, example = "10.00")]
    #[serde(with = "rust_decimal::serde::str")]
    pub owed: Decimal,
    pub method: Option<MoneyMethod>,
    pub sold_by_name: String,
    #[serde(with = "time::serde::rfc3339")]
    pub sold_at: OffsetDateTime,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct SaleItem {
    pub id: Uuid,
    pub drug_id: Uuid,
    pub drug_name: String,
    pub unit: String,
    #[schema(value_type = String, example = "10.00")]
    #[serde(with = "rust_decimal::serde::str")]
    pub quantity: Decimal,
    #[schema(value_type = String, example = "10.00")]
    #[serde(with = "rust_decimal::serde::str")]
    pub returned: Decimal,
    #[schema(value_type = String, example = "10.00")]
    #[serde(with = "rust_decimal::serde::str")]
    pub unit_price: Decimal,
    /// Drugs with the same name here are mixed.
    pub compound: Option<String>,
    pub instructions: Option<String>,
    pub batches: Vec<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct SaleReturn {
    pub id: Uuid,
    pub number: String,
    pub reason: String,
    /// What the goods were worth.
    #[schema(value_type = String, example = "10.00")]
    #[serde(with = "rust_decimal::serde::str")]
    pub amount: Decimal,
    /// Paid back; the rest came off what was owed.
    #[schema(value_type = String, example = "10.00")]
    #[serde(with = "rust_decimal::serde::str")]
    pub refund: Decimal,
    pub method: Option<MoneyMethod>,
    pub created_by_name: String,
    #[serde(with = "time::serde::rfc3339")]
    pub created_at: OffsetDateTime,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct SaleDetail {
    pub sale: Sale,
    pub buyer_phone: Option<String>,
    pub prescription_no: Option<String>,
    #[serde(with = "iso_date::option")]
    #[schema(value_type = Option<String>, format = Date)]
    pub prescribed_on: Option<Date>,
    pub pharmacist_reason: Option<String>,
    pub note: Option<String>,
    #[schema(value_type = String, example = "10.00")]
    #[serde(with = "rust_decimal::serde::str")]
    pub items_total: Decimal,
    #[schema(value_type = String, example = "10.00")]
    #[serde(with = "rust_decimal::serde::str")]
    pub service_fee: Decimal,
    #[schema(value_type = String, example = "10.00")]
    #[serde(with = "rust_decimal::serde::str")]
    pub compounding_fee: Decimal,
    #[schema(value_type = String, example = "10.00")]
    #[serde(with = "rust_decimal::serde::str")]
    pub discount: Decimal,
    pub reference: Option<String>,
    pub receivable_number: Option<String>,
    pub items: Vec<SaleItem>,
    pub returns: Vec<SaleReturn>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct SaleItemInput {
    pub drug_id: Uuid,
    #[schema(value_type = String, example = "10.00")]
    #[serde(with = "rust_decimal::serde::str")]
    pub quantity: Decimal,
    /// Give drugs that are mixed the same name.
    #[serde(default)]
    pub compound: Option<String>,
    #[serde(default)]
    pub instructions: Option<String>,
}

/// What is sold and to whom. Without a method it stays owed, by the
/// guarantor or by the buyer.
#[derive(Debug, Deserialize, ToSchema)]
pub struct SaleInput {
    pub kind: SaleKind,
    pub store_id: Uuid,
    pub buyer_name: String,
    #[serde(default)]
    pub buyer_phone: Option<String>,
    #[serde(default)]
    pub prescriber: Option<String>,
    #[serde(default)]
    pub prescription_no: Option<String>,
    #[serde(default, with = "iso_date::option")]
    #[schema(value_type = Option<String>, format = Date)]
    pub prescribed_on: Option<Date>,
    /// Needed for a prescription-only drug sold without a prescription.
    #[serde(default)]
    pub pharmacist_reason: Option<String>,
    #[serde(default)]
    pub note: Option<String>,
    #[serde(default)]
    pub items: Vec<SaleItemInput>,
    #[schema(value_type = Option<String>, example = "10.00")]
    #[serde(default, with = "rust_decimal::serde::str_option")]
    pub compounding_fee: Option<Decimal>,
    /// Needs the right to give discounts.
    #[schema(value_type = Option<String>, example = "10.00")]
    #[serde(default, with = "rust_decimal::serde::str_option")]
    pub discount: Option<Decimal>,
    /// What the buyer was told; refused when it changed.
    #[schema(value_type = String, example = "10.00")]
    #[serde(with = "rust_decimal::serde::str")]
    pub expected_total: Decimal,
    #[serde(default)]
    pub method: Option<MoneyMethod>,
    #[serde(default)]
    pub reference: Option<String>,
    #[serde(default)]
    pub guarantor_id: Option<Uuid>,
    #[serde(default, with = "iso_date::option")]
    #[schema(value_type = Option<String>, format = Date)]
    pub due_on: Option<Date>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct SaleQuoteInput {
    pub kind: SaleKind,
    pub store_id: Uuid,
    #[serde(default)]
    pub items: Vec<SaleItemInput>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct SaleQuoteItem {
    pub drug_id: Uuid,
    #[schema(value_type = String, example = "10.00")]
    #[serde(with = "rust_decimal::serde::str")]
    pub unit_price: Decimal,
    #[schema(value_type = String, example = "10.00")]
    #[serde(with = "rust_decimal::serde::str")]
    pub available: Decimal,
}

/// What a sale would cost, before a discount and a fee for compounding.
#[derive(Debug, Serialize, ToSchema)]
pub struct SaleQuote {
    pub items: Vec<SaleQuoteItem>,
    #[schema(value_type = String, example = "10.00")]
    #[serde(with = "rust_decimal::serde::str")]
    pub items_total: Decimal,
    #[schema(value_type = String, example = "10.00")]
    #[serde(with = "rust_decimal::serde::str")]
    pub service_fee: Decimal,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct SaleReturnItemInput {
    pub sale_item_id: Uuid,
    #[schema(value_type = String, example = "10.00")]
    #[serde(with = "rust_decimal::serde::str")]
    pub quantity: Decimal,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct SaleReturnInput {
    pub reason: String,
    #[serde(default)]
    pub items: Vec<SaleReturnItemInput>,
    /// How money is paid back; needed when some is.
    #[serde(default)]
    pub method: Option<MoneyMethod>,
    #[serde(default)]
    pub reference: Option<String>,
}
