// SPDX-License-Identifier: AGPL-3.0-or-later
//! Shapes of bank payments: SNAP settings, virtual accounts and dynamic
//! QRIS for an invoice, and reconciliation with the bank statement.

use super::iso_date;
use rosela_domain::billing::{BankMethod, BankPaymentStatus};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use time::{Date, OffsetDateTime};
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

#[derive(Debug, Serialize, ToSchema)]
pub struct PaymentGatewaySettings {
    pub configured: bool,
    pub enabled: bool,
    pub bank_name: String,
    pub base_url: String,
    pub client_key: String,
    pub channel_id: String,
    /// The bank's prefix of the facility's virtual accounts.
    pub partner_service_id: String,
    pub merchant_id: String,
    pub account_no: String,
    pub va_enabled: bool,
    pub qris_enabled: bool,
    pub valid_minutes: i32,
    /// Payments to suppliers go out through this bank too.
    pub transfer_enabled: bool,
    pub has_client_secret: bool,
    pub has_private_key: bool,
    pub has_notify_secret: bool,
    /// Where the bank sends its notifications, relative to Rosela's address.
    pub notify_path: String,
    #[serde(with = "time::serde::rfc3339::option")]
    pub updated_at: Option<OffsetDateTime>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct PaymentGatewayInput {
    pub enabled: bool,
    pub bank_name: String,
    pub base_url: String,
    pub client_key: String,
    /// Empty keeps the stored value.
    #[serde(default)]
    pub client_secret: Option<String>,
    /// PKCS#8 PEM; empty keeps the stored key.
    #[serde(default)]
    pub private_key: Option<String>,
    /// Empty keeps the stored value.
    #[serde(default)]
    pub notify_secret: Option<String>,
    pub channel_id: String,
    pub partner_service_id: String,
    #[serde(default)]
    pub merchant_id: String,
    #[serde(default)]
    pub account_no: String,
    pub va_enabled: bool,
    pub qris_enabled: bool,
    pub valid_minutes: i32,
    #[serde(default)]
    pub transfer_enabled: bool,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct BankPaymentInput {
    pub method: BankMethod,
    /// The total the cashier sees; refused when the invoice changed since.
    #[schema(value_type = String, example = "409000.00")]
    #[serde(with = "rust_decimal::serde::str")]
    pub expected_total: Decimal,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct BankPayment {
    pub id: Uuid,
    pub invoice_id: Uuid,
    pub invoice_number: String,
    pub visit_id: Uuid,
    pub patient_name: String,
    pub reference: String,
    pub method: BankMethod,
    #[schema(value_type = String, example = "409000.00")]
    #[serde(with = "rust_decimal::serde::str")]
    pub amount: Decimal,
    pub status: BankPaymentStatus,
    pub virtual_account_no: Option<String>,
    /// The QRIS payload to draw as a QR code.
    pub qr_content: Option<String>,
    #[serde(with = "time::serde::rfc3339")]
    pub expires_at: OffsetDateTime,
    #[serde(with = "time::serde::rfc3339")]
    pub created_at: OffsetDateTime,
    #[serde(with = "time::serde::rfc3339::option")]
    pub checked_at: Option<OffsetDateTime>,
    #[serde(with = "time::serde::rfc3339::option")]
    pub paid_at: Option<OffsetDateTime>,
    /// Paid at the bank, but the invoice total had changed: the cashier
    /// settles the difference.
    pub mismatch: bool,
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct BankPaymentQuery {
    pub invoice_id: Option<Uuid>,
    /// Day (`YYYY-MM-DD`) the requests were made.
    #[serde(default, with = "iso_date::option")]
    #[param(value_type = Option<String>, format = Date)]
    pub date: Option<Date>,
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ReconciliationQuery {
    /// Day (`YYYY-MM-DD`); today in the facility's time zone by default.
    #[serde(default, with = "iso_date::option")]
    #[param(value_type = Option<String>, format = Date)]
    pub date: Option<Date>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct StatementFetchInput {
    #[serde(with = "iso_date")]
    #[schema(value_type = String, format = Date)]
    pub date: Date,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct BankStatementLine {
    pub id: Uuid,
    pub bank_reference: String,
    #[serde(with = "time::serde::rfc3339")]
    pub booked_at: OffsetDateTime,
    /// Positive for money in.
    #[schema(value_type = String, example = "409000.00")]
    #[serde(with = "rust_decimal::serde::str")]
    pub amount: Decimal,
    pub description: String,
    pub request_id: Option<Uuid>,
    pub request_reference: Option<String>,
    pub invoice_number: Option<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct Reconciliation {
    #[serde(with = "iso_date")]
    #[schema(value_type = String, format = Date)]
    pub date: Date,
    pub lines: Vec<BankStatementLine>,
    /// Bank payments confirmed that day that no statement line matches yet.
    pub unmatched_payments: Vec<BankPayment>,
    #[schema(value_type = String)]
    #[serde(with = "rust_decimal::serde::str")]
    pub money_in: Decimal,
    #[schema(value_type = String)]
    #[serde(with = "rust_decimal::serde::str")]
    pub matched: Decimal,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct MatchInput {
    /// The bank payment the line belongs to; none removes the match.
    #[serde(default)]
    pub request_id: Option<Uuid>,
}
