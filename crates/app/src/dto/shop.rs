// SPDX-License-Identifier: AGPL-3.0-or-later
//! The shop of the facility.

use super::iso_date;
use rosela_domain::billing::MoneyMethod;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use time::{Date, OffsetDateTime};
use utoipa::ToSchema;
use uuid::Uuid;

/// Goods of the shop with their price.
#[derive(Debug, Serialize, ToSchema)]
pub struct ShopItem {
    pub id: Uuid,
    pub code: String,
    pub name: String,
    pub kind: Option<String>,
    pub unit: String,
    #[schema(value_type = String)]
    pub quantity: Decimal,
    #[schema(value_type = String)]
    pub unit_cost: Decimal,
    /// Its own price; without one the price follows the purchase price.
    #[schema(value_type = Option<String>)]
    pub sell_price: Option<Decimal>,
    /// What it sells for now.
    #[schema(value_type = String)]
    pub price: Decimal,
    pub is_active: bool,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ShopPrices {
    /// Added to the purchase price of goods without a price.
    #[schema(value_type = String)]
    pub markup_percent: Decimal,
    pub items: Vec<ShopItem>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct ShopMarkupInput {
    #[schema(value_type = String)]
    pub markup_percent: Decimal,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct ShopPriceInput {
    /// Left out, the price follows the purchase price again.
    #[serde(default)]
    #[schema(value_type = Option<String>)]
    pub sell_price: Option<Decimal>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ShopMember {
    pub id: Uuid,
    pub code: String,
    pub name: String,
    pub phone: Option<String>,
    pub address: Option<String>,
    /// Off every sale.
    #[schema(value_type = String)]
    pub discount_percent: Decimal,
    pub is_active: bool,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct ShopMemberInput {
    pub code: String,
    pub name: String,
    #[serde(default)]
    pub phone: Option<String>,
    #[serde(default)]
    pub address: Option<String>,
    #[schema(value_type = String)]
    pub discount_percent: Decimal,
    pub is_active: bool,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ShopSale {
    pub id: Uuid,
    pub number: String,
    pub buyer_name: String,
    pub member_name: Option<String>,
    #[schema(value_type = String)]
    pub total: Decimal,
    /// What the goods taken back were worth.
    #[schema(value_type = String)]
    pub returned: Decimal,
    #[schema(value_type = String)]
    pub owed: Decimal,
    /// None while it is owed.
    pub method: Option<MoneyMethod>,
    #[serde(with = "iso_date")]
    #[schema(value_type = String, format = Date)]
    pub sold_on: Date,
    #[serde(with = "time::serde::rfc3339")]
    pub sold_at: OffsetDateTime,
    pub sold_by_name: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ShopSaleLine {
    pub id: Uuid,
    pub item_id: Uuid,
    pub code: String,
    pub name: String,
    pub unit: String,
    #[schema(value_type = String)]
    pub quantity: Decimal,
    #[schema(value_type = String)]
    pub returned: Decimal,
    #[schema(value_type = String)]
    pub unit_price: Decimal,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ShopReturn {
    pub id: Uuid,
    pub number: String,
    pub reason: Option<String>,
    #[schema(value_type = String)]
    pub amount: Decimal,
    #[schema(value_type = String)]
    pub refund: Decimal,
    pub method: Option<MoneyMethod>,
    pub created_by_name: String,
    #[serde(with = "time::serde::rfc3339")]
    pub created_at: OffsetDateTime,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ShopSaleDetail {
    pub sale: ShopSale,
    #[schema(value_type = String)]
    pub items_total: Decimal,
    #[schema(value_type = String)]
    pub discount: Decimal,
    pub reference: Option<String>,
    pub receivable_number: Option<String>,
    pub note: Option<String>,
    pub lines: Vec<ShopSaleLine>,
    pub returns: Vec<ShopReturn>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct ShopLineInput {
    pub item_id: Uuid,
    #[schema(value_type = String)]
    pub quantity: Decimal,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct ShopSaleInput {
    #[serde(default)]
    pub member_id: Option<Uuid>,
    /// Needed when it is not a member and stays owed.
    #[serde(default)]
    pub buyer_name: Option<String>,
    pub lines: Vec<ShopLineInput>,
    /// Besides the member's own.
    #[serde(default)]
    #[schema(value_type = Option<String>)]
    pub discount: Option<Decimal>,
    /// Left out, the buyer owes it.
    #[serde(default)]
    pub method: Option<MoneyMethod>,
    #[serde(default)]
    pub reference: Option<String>,
    #[serde(default, with = "iso_date::option")]
    #[schema(value_type = Option<String>, format = Date)]
    pub due_on: Option<Date>,
    #[serde(default)]
    pub note: Option<String>,
    /// The total the buyer was told; the sale fails when a price changed.
    #[schema(value_type = String)]
    pub expected_total: Decimal,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct ShopReturnInput {
    pub reason: String,
    pub lines: Vec<ShopLineInput>,
    /// How money is paid back, when any is.
    #[serde(default)]
    pub method: Option<MoneyMethod>,
    #[serde(default)]
    pub reference: Option<String>,
}
