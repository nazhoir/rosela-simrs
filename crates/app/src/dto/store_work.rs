// SPDX-License-Identifier: AGPL-3.0-or-later
//! The work of the pharmacy store: requests for stock, goods given, handed out, destroyed or returned, and what to buy.

use super::ReceiptItemInput;
use super::iso_date;
use super::stock::BatchQuantity;
use rosela_domain::stock::StockRequestStatus;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use time::{Date, OffsetDateTime};
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

/// Goods given to the facility.
#[derive(Debug, Deserialize, ToSchema)]
pub struct GrantInput {
    pub store_id: Uuid,
    /// Who gave them.
    pub party: String,
    #[serde(default)]
    pub note: Option<String>,
    #[serde(default)]
    pub items: Vec<ReceiptItemInput>,
}

/// Goods handed to a unit that uses them up.
#[derive(Debug, Deserialize, ToSchema)]
pub struct IssueInput {
    pub store_id: Uuid,
    pub unit_id: Uuid,
    #[serde(default)]
    pub note: Option<String>,
    #[serde(default)]
    pub items: Vec<BatchQuantity>,
}

/// Goods that are damaged, expired or lost.
#[derive(Debug, Deserialize, ToSchema)]
pub struct DisposalInput {
    pub store_id: Uuid,
    pub reason: String,
    #[serde(default)]
    pub note: Option<String>,
    #[serde(default)]
    pub items: Vec<BatchQuantity>,
}

/// Goods that go back to the supplier they were received from.
#[derive(Debug, Deserialize, ToSchema)]
pub struct SupplierReturnInput {
    pub store_id: Uuid,
    pub receipt_id: Uuid,
    pub reason: String,
    #[serde(default)]
    pub note: Option<String>,
    #[serde(default)]
    pub items: Vec<BatchQuantity>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct ReceiptCheckInput {
    /// What was not right, if anything.
    #[serde(default)]
    pub note: Option<String>,
}

/// A request to a store for stock.
#[derive(Debug, Serialize, ToSchema)]
pub struct StockRequest {
    pub id: Uuid,
    pub number: String,
    pub store_id: Uuid,
    pub store_name: String,
    /// The store that gets it, or
    pub to_store_id: Option<Uuid>,
    /// the unit that uses it up.
    pub unit_id: Option<Uuid>,
    pub for_name: String,
    pub urgent: bool,
    pub note: Option<String>,
    pub status: StockRequestStatus,
    pub requested_by_name: String,
    #[serde(with = "time::serde::rfc3339")]
    pub requested_at: OffsetDateTime,
    pub decided_by_name: Option<String>,
    #[serde(with = "time::serde::rfc3339::option")]
    pub decided_at: Option<OffsetDateTime>,
    pub decision_note: Option<String>,
    pub item_count: i64,
    /// The transfer or issue that met it.
    pub document_number: Option<String>,
    /// The person signed in asked for it.
    pub mine: bool,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct StockRequestDetail {
    pub request: StockRequest,
    pub items: Vec<StockRequestItem>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct StockRequestItem {
    pub id: Uuid,
    pub drug_id: Uuid,
    pub drug_name: String,
    pub strength: Option<String>,
    pub unit: String,
    #[schema(value_type = String, example = "150000.00")]
    #[serde(with = "rust_decimal::serde::str")]
    pub quantity: Decimal,
    /// None until the request is dealt with.
    #[schema(value_type = Option<String>, example = "150000.00")]
    #[serde(with = "rust_decimal::serde::str_option")]
    pub granted: Option<Decimal>,
    /// Usable stock at the store asked.
    #[schema(value_type = String, example = "150000.00")]
    #[serde(with = "rust_decimal::serde::str")]
    pub available: Decimal,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct StockRequestInput {
    pub store_id: Uuid,
    /// Either a store or a unit gets it.
    #[serde(default)]
    pub to_store_id: Option<Uuid>,
    #[serde(default)]
    pub unit_id: Option<Uuid>,
    #[serde(default)]
    pub urgent: bool,
    #[serde(default)]
    pub note: Option<String>,
    #[serde(default)]
    pub items: Vec<StockRequestItemInput>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct StockRequestItemInput {
    pub drug_id: Uuid,
    #[schema(value_type = String, example = "150000.00")]
    #[serde(with = "rust_decimal::serde::str")]
    pub quantity: Decimal,
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct StockRequestQuery {
    pub status: Option<StockRequestStatus>,
    #[serde(default, with = "iso_date::option")]
    #[param(value_type = Option<String>, format = Date)]
    pub from: Option<Date>,
    #[serde(default, with = "iso_date::option")]
    #[param(value_type = Option<String>, format = Date)]
    pub to: Option<Date>,
}

/// Hands over what was asked, the batches that expire first first.
#[derive(Debug, Deserialize, ToSchema)]
pub struct StockRequestGrant {
    /// Quantities other than asked for; the rest is handed over in full.
    #[serde(default)]
    pub items: Vec<GrantedItem>,
    #[serde(default)]
    pub note: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct GrantedItem {
    pub item_id: Uuid,
    #[schema(value_type = String, example = "150000.00")]
    #[serde(with = "rust_decimal::serde::str")]
    pub granted: Decimal,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct StockRequestEnd {
    /// Required to refuse a request.
    #[serde(default)]
    pub note: Option<String>,
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct PlanQuery {
    /// Months of use to look back on; 3 when left out.
    pub months: Option<u8>,
    /// Months the stock should last; 1 when left out.
    pub cover: Option<u8>,
}

/// One drug in the plan of what to buy.
#[derive(Debug, Serialize, ToSchema)]
pub struct PlanLine {
    pub drug_id: Uuid,
    pub code: String,
    pub name: String,
    pub strength: Option<String>,
    pub unit: String,
    pub purchase_unit: Option<String>,
    #[schema(value_type = String, example = "150000.00")]
    #[serde(with = "rust_decimal::serde::str")]
    pub per_purchase: Decimal,
    #[schema(value_type = String, example = "150000.00")]
    #[serde(with = "rust_decimal::serde::str")]
    pub min_stock: Decimal,
    #[schema(value_type = String, example = "150000.00")]
    #[serde(with = "rust_decimal::serde::str")]
    pub stock: Decimal,
    /// Handed to patients and units over the months looked at.
    #[schema(value_type = String, example = "150000.00")]
    #[serde(with = "rust_decimal::serde::str")]
    pub used: Decimal,
    #[schema(value_type = String, example = "150000.00")]
    #[serde(with = "rust_decimal::serde::str")]
    pub monthly_use: Decimal,
    /// How long the stock lasts; none for a drug nobody used.
    #[schema(value_type = Option<String>, example = "150000.00")]
    #[serde(with = "rust_decimal::serde::str_option")]
    pub months_left: Option<Decimal>,
    #[serde(with = "iso_date::option")]
    #[schema(value_type = Option<String>, format = Date)]
    pub last_used: Option<Date>,
    #[schema(value_type = String, example = "150000.00")]
    #[serde(with = "rust_decimal::serde::str")]
    pub to_buy: Decimal,
    /// The last price paid.
    #[schema(value_type = String, example = "150000.00")]
    #[serde(with = "rust_decimal::serde::str")]
    pub unit_cost: Decimal,
    #[schema(value_type = String, example = "150000.00")]
    #[serde(with = "rust_decimal::serde::str")]
    pub cost: Decimal,
}

/// How the drug stock was managed over a period.
#[derive(Debug, Serialize, ToSchema)]
pub struct DrugIndicators {
    #[schema(value_type = String, format = Date)]
    #[serde(with = "iso_date")]
    pub from: Date,
    #[schema(value_type = String, format = Date)]
    #[serde(with = "iso_date")]
    pub to: Date,
    /// Active entries of the drug list.
    pub drugs: i64,
    pub in_stock: i64,
    pub below_minimum: i64,
    /// In stock but not used for 90 days.
    pub idle: i64,
    #[schema(value_type = String, example = "150000.00")]
    #[serde(with = "rust_decimal::serde::str")]
    pub stock_value: Decimal,
    #[schema(value_type = String, example = "150000.00")]
    #[serde(with = "rust_decimal::serde::str")]
    pub expired_value: Decimal,
    #[schema(value_type = String, example = "150000.00")]
    #[serde(with = "rust_decimal::serde::str")]
    pub used_value: Decimal,
    /// Value used over the average value in stock.
    #[schema(value_type = Option<String>, example = "150000.00")]
    #[serde(with = "rust_decimal::serde::str_option")]
    pub turnover: Option<Decimal>,
    /// How long the stock lasts at the use of the period.
    #[schema(value_type = Option<String>, example = "150000.00")]
    #[serde(with = "rust_decimal::serde::str_option")]
    pub months_of_stock: Option<Decimal>,
}
