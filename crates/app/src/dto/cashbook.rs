// SPDX-License-Identifier: AGPL-3.0-or-later
//! The daily cash book and requests for a budget.

use super::iso_date;
use rosela_domain::finance::{CashKind, CostRequestStatus, CostUrgency, PayMethod};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use time::{Date, OffsetDateTime};
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

#[derive(Debug, Serialize, ToSchema)]
pub struct CashCategory {
    pub id: Uuid,
    pub kind: CashKind,
    pub code: String,
    pub name: String,
    pub account_id: Uuid,
    pub is_active: bool,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct CashCategoryInput {
    /// Ignored when changing a category.
    pub kind: CashKind,
    pub code: String,
    pub name: String,
    pub account_id: Uuid,
    #[serde(default = "crate::dto::yes")]
    pub is_active: bool,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct CashEntry {
    pub id: Uuid,
    pub number: String,
    pub kind: CashKind,
    pub category_id: Uuid,
    pub category_name: String,
    #[schema(value_type = String, format = Date)]
    #[serde(with = "iso_date")]
    pub entry_date: Date,
    #[schema(value_type = String, example = "150000.00")]
    #[serde(with = "rust_decimal::serde::str")]
    pub amount: Decimal,
    pub method: PayMethod,
    pub account_id: Option<Uuid>,
    pub account_name: Option<String>,
    pub party: Option<String>,
    pub description: String,
    pub reference: Option<String>,
    pub request_id: Option<Uuid>,
    pub request_number: Option<String>,
    pub created_by_name: String,
    #[serde(with = "time::serde::rfc3339")]
    pub created_at: OffsetDateTime,
    #[serde(with = "time::serde::rfc3339::option")]
    pub voided_at: Option<OffsetDateTime>,
    pub void_reason: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct CashEntryInput {
    pub category_id: Uuid,
    /// Today when left out.
    #[serde(default, with = "iso_date::option")]
    #[schema(value_type = Option<String>, format = Date)]
    pub entry_date: Option<Date>,
    #[schema(value_type = String, example = "150000.00")]
    #[serde(with = "rust_decimal::serde::str")]
    pub amount: Decimal,
    pub method: PayMethod,
    /// The cash account it went through. Left out, it is that of the method and counts for the cashier's drawer.
    #[serde(default)]
    pub account_id: Option<Uuid>,
    /// Who paid or was paid.
    #[serde(default)]
    pub party: Option<String>,
    pub description: String,
    #[serde(default)]
    pub reference: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct CashEntryVoid {
    pub reason: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct CostRequestLine {
    pub description: String,
    #[schema(value_type = String, example = "150000.00")]
    #[serde(with = "rust_decimal::serde::str")]
    pub quantity: Decimal,
    pub unit: Option<String>,
    #[schema(value_type = String, example = "150000.00")]
    #[serde(with = "rust_decimal::serde::str")]
    pub unit_price: Decimal,
    #[schema(value_type = String, example = "150000.00")]
    #[serde(with = "rust_decimal::serde::str")]
    pub amount: Decimal,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct CostRequestLineInput {
    pub description: String,
    #[schema(value_type = String, example = "150000.00")]
    #[serde(with = "rust_decimal::serde::str")]
    pub quantity: Decimal,
    #[serde(default)]
    pub unit: Option<String>,
    #[schema(value_type = String, example = "150000.00")]
    #[serde(with = "rust_decimal::serde::str")]
    pub unit_price: Decimal,
}

/// A request for a budget.
#[derive(Debug, Serialize, ToSchema)]
pub struct CostRequest {
    pub id: Uuid,
    pub number: String,
    pub unit_id: Option<Uuid>,
    pub unit_name: Option<String>,
    pub urgency: CostUrgency,
    pub purpose: String,
    pub reason: Option<String>,
    #[serde(with = "iso_date::option")]
    #[schema(value_type = Option<String>, format = Date)]
    pub needed_on: Option<Date>,
    pub status: CostRequestStatus,
    #[schema(value_type = String, example = "150000.00")]
    #[serde(with = "rust_decimal::serde::str")]
    pub amount: Decimal,
    #[schema(value_type = Option<String>, example = "150000.00")]
    #[serde(with = "rust_decimal::serde::str_option")]
    pub approved_amount: Option<Decimal>,
    pub is_mine: bool,
    pub created_by_name: String,
    #[serde(with = "time::serde::rfc3339")]
    pub created_at: OffsetDateTime,
    pub decided_by_name: Option<String>,
    #[serde(with = "time::serde::rfc3339::option")]
    pub decided_at: Option<OffsetDateTime>,
    pub decision_note: Option<String>,
    /// The cash book entry that paid it out.
    pub paid_number: Option<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct CostRequestDetail {
    pub request: CostRequest,
    pub lines: Vec<CostRequestLine>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct CostRequestInput {
    #[serde(default)]
    pub unit_id: Option<Uuid>,
    pub urgency: CostUrgency,
    pub purpose: String,
    /// What it brings or why it is needed.
    #[serde(default)]
    pub reason: Option<String>,
    #[serde(default, with = "iso_date::option")]
    #[schema(value_type = Option<String>, format = Date)]
    pub needed_on: Option<Date>,
    #[serde(default)]
    pub lines: Vec<CostRequestLineInput>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct CostRequestDecision {
    pub approve: bool,
    /// At most what was asked for; all of it when left out.
    #[schema(value_type = Option<String>, example = "150000.00")]
    #[serde(default, with = "rust_decimal::serde::str_option")]
    pub amount: Option<Decimal>,
    /// Required when refusing.
    #[serde(default)]
    pub note: Option<String>,
}

/// Pays out an approved request through the cash book.
#[derive(Debug, Deserialize, ToSchema)]
pub struct CostRequestPayment {
    pub category_id: Uuid,
    pub method: PayMethod,
    #[serde(default)]
    pub account_id: Option<Uuid>,
    #[serde(default, with = "iso_date::option")]
    #[schema(value_type = Option<String>, format = Date)]
    pub paid_on: Option<Date>,
    #[serde(default)]
    pub reference: Option<String>,
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct CostRequestQuery {
    pub status: Option<CostRequestStatus>,
}
