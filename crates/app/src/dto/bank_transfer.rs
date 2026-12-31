// SPDX-License-Identifier: AGPL-3.0-or-later
//! The accounts suppliers and creditors are paid on, and payments through
//! the bank.

use rosela_domain::finance::{
    AccountHolderKind, BankTransferPurpose, BankTransferService, BankTransferStatus,
};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

/// Where a supplier or creditor is paid.
#[derive(Debug, Serialize, ToSchema)]
pub struct PayeeAccount {
    pub id: Uuid,
    pub supplier_id: Option<Uuid>,
    pub creditor_id: Option<Uuid>,
    pub payee_name: String,
    pub bank_code: String,
    pub bank_name: String,
    pub account_no: String,
    /// At the bank the facility pays from.
    pub same_bank: bool,
    pub holder_name: String,
    pub holder_kind: AccountHolderKind,
    /// The name the bank gave for this number.
    pub checked_name: Option<String>,
    #[serde(with = "time::serde::rfc3339::option")]
    pub checked_at: Option<OffsetDateTime>,
    #[serde(with = "time::serde::rfc3339")]
    pub updated_at: OffsetDateTime,
    pub updated_by_name: String,
}

/// The account of one supplier or one creditor.
#[derive(Debug, Deserialize, ToSchema)]
pub struct PayeeAccountInput {
    #[serde(default)]
    pub supplier_id: Option<Uuid>,
    #[serde(default)]
    pub creditor_id: Option<Uuid>,
    /// Three digits of the national list, or a BIC.
    pub bank_code: String,
    pub bank_name: String,
    pub account_no: String,
    /// At the bank the facility pays from.
    pub same_bank: bool,
    pub holder_name: String,
    pub holder_kind: AccountHolderKind,
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct BankTransferQuery {
    #[param(inline)]
    pub status: Option<BankTransferStatus>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct BankTransferLine {
    pub payable_id: Uuid,
    pub number: String,
    pub invoice_no: Option<String>,
    #[schema(value_type = String, example = "150000.00")]
    #[serde(with = "rust_decimal::serde::str")]
    pub amount: Decimal,
}

/// A payment that goes out through the bank.
#[derive(Debug, Serialize, ToSchema)]
pub struct BankTransfer {
    pub id: Uuid,
    pub number: String,
    pub payee_name: String,
    pub bank_code: String,
    pub bank_name: String,
    pub account_no: String,
    pub holder_name: String,
    /// The name the bank gave for this number.
    pub checked_name: Option<String>,
    /// When the account of the payee was last changed; none when it is
    /// another account by now.
    #[serde(with = "time::serde::rfc3339::option")]
    pub account_changed_at: Option<OffsetDateTime>,
    pub account_changed_by_name: Option<String>,
    pub service: BankTransferService,
    pub purpose: Option<BankTransferPurpose>,
    #[schema(value_type = String, example = "150000.00")]
    #[serde(with = "rust_decimal::serde::str")]
    pub amount: Decimal,
    pub remark: String,
    pub status: BankTransferStatus,
    /// What the bank knows it by.
    pub reference: String,
    pub bank_reference: Option<String>,
    /// What the bank said when it refused, or why there is no answer yet.
    pub error: Option<String>,
    pub requested_by: Uuid,
    pub requested_by_name: String,
    #[serde(with = "time::serde::rfc3339")]
    pub requested_at: OffsetDateTime,
    pub decided_by_name: Option<String>,
    #[serde(with = "time::serde::rfc3339::option")]
    pub decided_at: Option<OffsetDateTime>,
    pub decision_note: Option<String>,
    #[serde(with = "time::serde::rfc3339::option")]
    pub finished_at: Option<OffsetDateTime>,
    pub lines: Vec<BankTransferLine>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct BankTransferLineInput {
    pub payable_id: Uuid,
    #[schema(value_type = String, example = "150000.00")]
    #[serde(with = "rust_decimal::serde::str")]
    pub amount: Decimal,
}

/// Debts to one supplier or creditor to pay through the bank.
#[derive(Debug, Deserialize, ToSchema)]
pub struct BankTransferInput {
    /// `internal` for an account at the same bank, and only for that.
    pub service: BankTransferService,
    #[serde(default)]
    pub purpose: Option<BankTransferPurpose>,
    /// Shown on the statement of both sides.
    #[serde(default)]
    pub remark: Option<String>,
    /// The cash account of the books it is paid from.
    #[serde(default)]
    pub account_id: Option<Uuid>,
    pub lines: Vec<BankTransferLineInput>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct BankTransferDecision {
    /// Yes sends the money at once.
    pub approve: bool,
    /// Required for a no.
    #[serde(default)]
    pub note: Option<String>,
}
