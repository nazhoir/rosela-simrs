// SPDX-License-Identifier: AGPL-3.0-or-later
//! What the facility owes, payments to suppliers and invoices handed in.

use super::iso_date;
use rosela_domain::finance::{
    LodgingStatus, PayMethod, PayableKind, PayableStatus, PurchaseDomain,
};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use time::{Date, OffsetDateTime};
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

/// Someone owed money who is not a supplier of goods.
#[derive(Debug, Serialize, ToSchema)]
pub struct Creditor {
    pub id: Uuid,
    pub code: String,
    pub name: String,
    pub phone: Option<String>,
    pub address: Option<String>,
    pub is_active: bool,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct CreditorInput {
    pub code: String,
    pub name: String,
    #[serde(default)]
    pub phone: Option<String>,
    #[serde(default)]
    pub address: Option<String>,
    #[serde(default = "crate::dto::yes")]
    pub is_active: bool,
}

/// A debt to a supplier or a creditor.
#[derive(Debug, Serialize, ToSchema)]
pub struct Payable {
    pub id: Uuid,
    pub number: String,
    pub kind: PayableKind,
    /// The goods bought, for a purchase.
    pub domain: Option<PurchaseDomain>,
    pub supplier_id: Option<Uuid>,
    pub creditor_id: Option<Uuid>,
    pub owed_to: String,
    /// The goods receipt it follows from.
    pub receipt_number: Option<String>,
    pub lodging_id: Option<Uuid>,
    pub lodging_number: Option<String>,
    pub lodging_status: Option<LodgingStatus>,
    pub invoice_no: Option<String>,
    pub description: String,
    #[schema(value_type = String, example = "150000.00")]
    #[serde(with = "rust_decimal::serde::str")]
    pub amount: Decimal,
    #[schema(value_type = String, example = "150000.00")]
    #[serde(with = "rust_decimal::serde::str")]
    pub settled: Decimal,
    #[schema(value_type = String, example = "150000.00")]
    #[serde(with = "rust_decimal::serde::str")]
    pub outstanding: Decimal,
    pub status: PayableStatus,
    #[schema(value_type = String, format = Date)]
    #[serde(with = "iso_date")]
    pub issued_on: Date,
    #[schema(value_type = String, format = Date)]
    #[serde(with = "iso_date")]
    pub due_on: Date,
    pub overdue: bool,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct PayableDetail {
    pub payable: Payable,
    pub payments: Vec<PayablePayment>,
}

/// A debt that does not come from a goods receipt.
#[derive(Debug, Deserialize, ToSchema)]
pub struct PayableInput {
    pub kind: PayableKind,
    /// Required for a purchase.
    #[serde(default)]
    pub domain: Option<PurchaseDomain>,
    /// Required for a purchase.
    #[serde(default)]
    pub supplier_id: Option<Uuid>,
    /// Required for anything else.
    #[serde(default)]
    pub creditor_id: Option<Uuid>,
    /// What it is booked on: the cash account that got a loan, or the expense. A purchase uses its posting rule when left out.
    #[serde(default)]
    pub account_id: Option<Uuid>,
    #[serde(default)]
    pub invoice_no: Option<String>,
    pub description: String,
    #[schema(value_type = String, example = "150000.00")]
    #[serde(with = "rust_decimal::serde::str")]
    pub amount: Decimal,
    /// Today when left out.
    #[serde(default, with = "iso_date::option")]
    #[schema(value_type = Option<String>, format = Date)]
    pub issued_on: Option<Date>,
    /// Follows the supplier's terms when left out.
    #[serde(default, with = "iso_date::option")]
    #[schema(value_type = Option<String>, format = Date)]
    pub due_on: Option<Date>,
}

/// Corrects an open debt, such as after the supplier's invoice came with tax.
#[derive(Debug, Deserialize, ToSchema)]
pub struct PayableChangeInput {
    #[serde(default)]
    pub invoice_no: Option<String>,
    #[schema(value_type = String, example = "150000.00")]
    #[serde(with = "rust_decimal::serde::str")]
    pub amount: Decimal,
    #[schema(value_type = String, format = Date)]
    #[serde(with = "iso_date")]
    pub due_on: Date,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct PayableVoid {
    pub reason: String,
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct PayableQuery {
    pub status: Option<PayableStatus>,
    pub kind: Option<PayableKind>,
    pub domain: Option<PurchaseDomain>,
    pub supplier_id: Option<Uuid>,
    pub creditor_id: Option<Uuid>,
    /// First day of issue.
    #[serde(default, with = "iso_date::option")]
    #[param(value_type = Option<String>, format = Date)]
    pub from: Option<Date>,
    /// Last day of issue.
    #[serde(default, with = "iso_date::option")]
    #[param(value_type = Option<String>, format = Date)]
    pub to: Option<Date>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct PayablePayment {
    pub id: Uuid,
    pub payable_id: Uuid,
    pub payable_number: String,
    pub invoice_no: Option<String>,
    pub owed_to: String,
    /// Payments made at one time share their number.
    pub number: String,
    #[schema(value_type = String, format = Date)]
    #[serde(with = "iso_date")]
    pub paid_on: Date,
    pub method: PayMethod,
    /// The account it was paid from, when not that of the method.
    pub account_name: Option<String>,
    #[schema(value_type = String, example = "150000.00")]
    #[serde(with = "rust_decimal::serde::str")]
    pub amount: Decimal,
    #[schema(value_type = String, example = "150000.00")]
    #[serde(with = "rust_decimal::serde::str")]
    pub deduction: Decimal,
    pub reference: Option<String>,
    pub note: Option<String>,
    pub paid_by_name: String,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct PayablePaymentLine {
    pub payable_id: Uuid,
    #[schema(value_type = String, example = "150000.00")]
    #[serde(with = "rust_decimal::serde::str")]
    pub amount: Decimal,
    /// What the supplier let off: a discount, or goods sent back.
    #[schema(value_type = Option<String>, example = "150000.00")]
    #[serde(default, with = "rust_decimal::serde::str_option")]
    pub deduction: Option<Decimal>,
}

/// One payment for one or more debts to the same supplier or creditor.
#[derive(Debug, Deserialize, ToSchema)]
pub struct PayablePaymentInput {
    #[serde(default)]
    pub lines: Vec<PayablePaymentLine>,
    pub method: PayMethod,
    /// The cash account it is paid from; that of the method's posting rule when left out.
    #[serde(default)]
    pub account_id: Option<Uuid>,
    /// Today when left out.
    #[serde(default, with = "iso_date::option")]
    #[schema(value_type = Option<String>, format = Date)]
    pub paid_on: Option<Date>,
    /// Required for a transfer.
    #[serde(default)]
    pub reference: Option<String>,
    #[serde(default)]
    pub note: Option<String>,
}

/// Invoices a supplier handed in at one time.
#[derive(Debug, Serialize, ToSchema)]
pub struct InvoiceLodging {
    pub id: Uuid,
    pub number: String,
    pub supplier_id: Uuid,
    pub supplier_name: String,
    #[schema(value_type = String, format = Date)]
    #[serde(with = "iso_date")]
    pub lodged_on: Date,
    pub handed_by: String,
    pub note: Option<String>,
    pub status: LodgingStatus,
    pub items: i64,
    #[schema(value_type = String, example = "150000.00")]
    #[serde(with = "rust_decimal::serde::str")]
    pub amount: Decimal,
    pub created_by_name: String,
    pub decided_by_name: Option<String>,
    #[serde(with = "time::serde::rfc3339::option")]
    pub decided_at: Option<OffsetDateTime>,
    pub decision_note: Option<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct InvoiceLodgingDetail {
    pub lodging: InvoiceLodging,
    pub payables: Vec<Payable>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct InvoiceLodgingInput {
    pub supplier_id: Uuid,
    #[serde(default)]
    pub payable_ids: Vec<Uuid>,
    /// Who brought the invoices.
    pub handed_by: String,
    /// Today when left out.
    #[serde(default, with = "iso_date::option")]
    #[schema(value_type = Option<String>, format = Date)]
    pub lodged_on: Option<Date>,
    #[serde(default)]
    pub note: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct InvoiceLodgingDecision {
    /// False sends the invoices back.
    pub validate: bool,
    /// Required when they are sent back.
    #[serde(default)]
    pub note: Option<String>,
}
