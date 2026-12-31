// SPDX-License-Identifier: AGPL-3.0-or-later
//! Shapes of the pharmacy store: stores, suppliers, stock, receipts,
//! transfers, stock counts and the stock card.

use super::iso_date;
use rosela_domain::stock::{MovementKind, StockDocument, StoreKind};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use time::{Date, OffsetDateTime};
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

#[derive(Debug, Serialize, ToSchema)]
pub struct Store {
    pub id: Uuid,
    pub code: String,
    pub name: String,
    pub kind: StoreKind,
    /// The outpatient pharmacy dispenses from this store, and so does every
    /// unit no other store serves.
    pub serves_outpatient: bool,
    pub is_active: bool,
    /// The units this store dispenses for.
    pub unit_ids: Vec<Uuid>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct StoreInput {
    /// Ignored when changing a store.
    pub code: String,
    pub name: String,
    pub kind: StoreKind,
    /// At most one store serves the outpatient pharmacy; setting it here
    /// takes it from the other store.
    #[serde(default)]
    pub serves_outpatient: bool,
    #[serde(default = "crate::dto::yes")]
    pub is_active: bool,
    /// The units it dispenses for, taken from other stores; unchanged when
    /// left out.
    #[serde(default)]
    pub unit_ids: Option<Vec<Uuid>>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct Supplier {
    pub id: Uuid,
    pub code: String,
    pub name: String,
    pub phone: Option<String>,
    pub address: Option<String>,
    pub is_active: bool,
    /// Days to pay an invoice.
    pub payment_days: i16,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct SupplierInput {
    /// Ignored when changing a supplier.
    pub code: String,
    pub name: String,
    #[serde(default)]
    pub phone: Option<String>,
    #[serde(default)]
    pub address: Option<String>,
    #[serde(default = "crate::dto::yes")]
    pub is_active: bool,
    /// Days to pay an invoice; 30 for a new supplier and unchanged for
    /// another when left out.
    #[serde(default)]
    #[schema(minimum = 0, maximum = 365)]
    pub payment_days: Option<i16>,
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct StockQuery {
    /// One store; all stores when left out.
    pub store_id: Option<Uuid>,
    pub q: Option<String>,
    /// Only drugs at or below their minimum stock.
    #[serde(default)]
    pub low: bool,
    /// Stock at the end of this day; now when left out.
    #[serde(default, with = "iso_date::option")]
    #[param(value_type = Option<String>, format = Date)]
    pub on: Option<Date>,
}

/// Stock of one drug, summed over the chosen stores.
#[derive(Debug, Serialize, ToSchema)]
pub struct StockLine {
    pub drug_id: Uuid,
    pub code: String,
    pub name: String,
    pub strength: Option<String>,
    pub unit: String,
    /// Usable stock: batches that have not expired.
    #[schema(value_type = String, example = "120")]
    #[serde(with = "rust_decimal::serde::str")]
    pub quantity: Decimal,
    /// Stock of expired batches, still on the shelf until counted out.
    #[schema(value_type = String, example = "0")]
    #[serde(with = "rust_decimal::serde::str")]
    pub expired: Decimal,
    #[schema(value_type = String, example = "100")]
    #[serde(with = "rust_decimal::serde::str")]
    pub min_stock: Decimal,
    /// At or below the minimum stock.
    pub low: bool,
    #[serde(default, with = "iso_date::option")]
    #[schema(value_type = Option<String>, format = Date)]
    pub nearest_expiry: Option<Date>,
}

/// Stock of one batch in one store.
#[derive(Debug, Serialize, ToSchema)]
pub struct StockLot {
    pub store_id: Uuid,
    pub batch_id: Uuid,
    pub batch_no: String,
    #[serde(with = "iso_date")]
    #[schema(value_type = String, format = Date)]
    pub expiry_date: Date,
    pub expired: bool,
    #[schema(value_type = String, example = "40")]
    #[serde(with = "rust_decimal::serde::str")]
    pub quantity: Decimal,
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct LedgerQuery {
    pub store_id: Uuid,
}

/// One line of the stock card (kartu stok).
#[derive(Debug, Serialize, ToSchema)]
pub struct LedgerLine {
    pub id: Uuid,
    pub kind: MovementKind,
    pub batch_no: String,
    #[serde(with = "iso_date")]
    #[schema(value_type = String, format = Date)]
    pub expiry_date: Date,
    /// Signed: stock in is positive.
    #[schema(value_type = String, example = "-10")]
    #[serde(with = "rust_decimal::serde::str")]
    pub quantity: Decimal,
    /// Balance of this batch in this store after the movement.
    #[schema(value_type = String, example = "30")]
    #[serde(with = "rust_decimal::serde::str")]
    pub balance_after: Decimal,
    pub reference_no: String,
    pub user_name: String,
    #[serde(with = "time::serde::rfc3339")]
    pub created_at: OffsetDateTime,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct ReceiptItemInput {
    pub drug_id: Uuid,
    pub batch_no: String,
    #[serde(with = "iso_date")]
    #[schema(value_type = String, format = Date)]
    pub expiry_date: Date,
    #[schema(value_type = String, example = "100")]
    #[serde(with = "rust_decimal::serde::str")]
    pub quantity: Decimal,
    /// Purchase price per unit.
    #[schema(value_type = String, example = "250.00")]
    #[serde(with = "rust_decimal::serde::str")]
    pub unit_cost: Decimal,
}

/// Goods received from a supplier into a store.
#[derive(Debug, Deserialize, ToSchema)]
pub struct ReceiptInput {
    pub store_id: Uuid,
    pub supplier_id: Uuid,
    pub invoice_no: String,
    #[serde(with = "iso_date")]
    #[schema(value_type = String, format = Date)]
    pub invoice_date: Date,
    #[serde(default)]
    pub note: Option<String>,
    pub items: Vec<ReceiptItemInput>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct BatchQuantity {
    pub batch_id: Uuid,
    #[schema(value_type = String, example = "20")]
    #[serde(with = "rust_decimal::serde::str")]
    pub quantity: Decimal,
}

/// Batches moved from one store to another.
#[derive(Debug, Deserialize, ToSchema)]
pub struct TransferInput {
    pub from_store_id: Uuid,
    pub to_store_id: Uuid,
    #[serde(default)]
    pub note: Option<String>,
    pub items: Vec<BatchQuantity>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct CountItemInput {
    pub batch_id: Uuid,
    /// What is on the shelf.
    #[schema(value_type = String, example = "38")]
    #[serde(with = "rust_decimal::serde::str")]
    pub counted_qty: Decimal,
    /// Required when the count differs from the system.
    #[serde(default)]
    pub reason: Option<String>,
}

/// A stock count (stok opname) of some batches of one store, posted at once.
#[derive(Debug, Deserialize, ToSchema)]
pub struct StockCountInput {
    pub store_id: Uuid,
    #[serde(default)]
    pub note: Option<String>,
    pub items: Vec<CountItemInput>,
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct StockDocumentQuery {
    pub kind: Option<StockDocument>,
}

/// A document of the pharmacy store.
#[derive(Debug, Serialize, ToSchema)]
pub struct StockDocumentEntry {
    pub id: Uuid,
    pub kind: StockDocument,
    pub number: String,
    /// The receiving store; for a transfer, the store it left.
    pub store_name: String,
    /// The supplier, whoever gave the goods, or the store or unit that got
    /// them.
    pub other_name: Option<String>,
    /// The supplier's invoice number of a receipt, or the number of the
    /// request or receipt a document follows.
    pub reference: Option<String>,
    pub note: Option<String>,
    pub user_name: String,
    #[serde(with = "time::serde::rfc3339")]
    pub created_at: OffsetDateTime,
    pub item_count: i64,
    /// Why goods were destroyed or returned.
    pub reason: Option<String>,
    /// Who checked a receipt; none until someone did.
    pub verified_by_name: Option<String>,
    #[serde(with = "time::serde::rfc3339::option")]
    pub verified_at: Option<OffsetDateTime>,
    pub verify_note: Option<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct StockDocumentLine {
    pub batch_id: Uuid,
    pub drug_id: Uuid,
    pub drug_name: String,
    pub unit: String,
    pub batch_no: String,
    #[serde(with = "iso_date")]
    #[schema(value_type = String, format = Date)]
    pub expiry_date: Date,
    /// Received, moved or counted.
    #[schema(value_type = String, example = "100")]
    #[serde(with = "rust_decimal::serde::str")]
    pub quantity: Decimal,
    #[schema(value_type = Option<String>, example = "250.00")]
    #[serde(with = "rust_decimal::serde::str_option")]
    pub unit_cost: Option<Decimal>,
    /// What the system held when a stock count was posted.
    #[schema(value_type = Option<String>, example = "40")]
    #[serde(with = "rust_decimal::serde::str_option")]
    pub system_qty: Option<Decimal>,
    pub reason: Option<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct StockDocumentDetail {
    pub document: StockDocumentEntry,
    pub lines: Vec<StockDocumentLine>,
}
