// SPDX-License-Identifier: AGPL-3.0-or-later
//! Shapes of finance: accounts, posting rules, journals and reports.

use super::iso_date;
use rosela_domain::finance::{AccountKind, JournalSource};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use time::{Date, OffsetDateTime};
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

#[derive(Debug, Serialize, ToSchema)]
pub struct Account {
    pub id: Uuid,
    pub code: String,
    pub name: String,
    pub kind: AccountKind,
    pub is_active: bool,
    /// Cash in hand or at the bank.
    pub is_cash: bool,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct AccountInput {
    /// Ignored when changing an account, like its kind.
    pub code: String,
    pub name: String,
    pub kind: AccountKind,
    #[serde(default = "crate::dto::yes")]
    pub is_active: bool,
    /// Cash in hand or at the bank; unchanged when left out.
    #[serde(default)]
    pub is_cash: Option<bool>,
}

#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct PostingRule {
    /// `payment.cash`, `line.drug`, ...
    pub key: String,
    /// None: not posted yet.
    pub account_id: Option<Uuid>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct PostingRulesInput {
    pub rules: Vec<PostingRule>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct JournalLineInput {
    pub account_id: Uuid,
    #[schema(value_type = String, example = "150000.00")]
    #[serde(with = "rust_decimal::serde::str", default)]
    pub debit: Decimal,
    #[schema(value_type = String, example = "0")]
    #[serde(with = "rust_decimal::serde::str", default)]
    pub credit: Decimal,
    #[serde(default)]
    pub memo: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct JournalInput {
    #[serde(with = "iso_date")]
    #[schema(value_type = String, format = Date)]
    pub entry_date: Date,
    pub description: String,
    pub lines: Vec<JournalLineInput>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct ReverseInput {
    /// The date of the reversal; the original's date when left out.
    #[serde(default, with = "iso_date::option")]
    #[schema(value_type = Option<String>, format = Date)]
    pub entry_date: Option<Date>,
    pub reason: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct JournalLine {
    pub account_id: Uuid,
    pub account_code: String,
    pub account_name: String,
    #[schema(value_type = String)]
    #[serde(with = "rust_decimal::serde::str")]
    pub debit: Decimal,
    #[schema(value_type = String)]
    #[serde(with = "rust_decimal::serde::str")]
    pub credit: Decimal,
    pub memo: Option<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct Journal {
    pub id: Uuid,
    /// JU-2026-000001.
    pub number: String,
    #[serde(with = "iso_date")]
    #[schema(value_type = String, format = Date)]
    pub entry_date: Date,
    pub description: String,
    pub source: JournalSource,
    /// The invoice, or the journal a reversal reverses.
    pub source_id: Option<Uuid>,
    #[schema(value_type = String)]
    #[serde(with = "rust_decimal::serde::str")]
    pub total: Decimal,
    pub reversed_by: Option<Uuid>,
    /// None for journals made by Rosela itself.
    pub posted_by_name: Option<String>,
    #[serde(with = "time::serde::rfc3339")]
    pub posted_at: OffsetDateTime,
    pub lines: Vec<JournalLine>,
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct PeriodQuery {
    /// First day (`YYYY-MM-DD`); the first of this month by default.
    #[serde(default, with = "iso_date::option")]
    #[param(value_type = Option<String>, format = Date)]
    pub from: Option<Date>,
    /// Last day (`YYYY-MM-DD`); today by default.
    #[serde(default, with = "iso_date::option")]
    #[param(value_type = Option<String>, format = Date)]
    pub to: Option<Date>,
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct AccountLedgerQuery {
    pub account_id: Uuid,
    #[serde(default, with = "iso_date::option")]
    #[param(value_type = Option<String>, format = Date)]
    pub from: Option<Date>,
    #[serde(default, with = "iso_date::option")]
    #[param(value_type = Option<String>, format = Date)]
    pub to: Option<Date>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct PendingPosting {
    /// The invoice, or the deposit or receivable.
    pub invoice_id: Uuid,
    /// The invoice's number, or a description of what waits.
    pub invoice_number: String,
    /// `paid` or `void` for an invoice, otherwise the kind of journal.
    pub event: String,
    /// The posting rule key that is missing.
    pub reason: String,
    #[serde(with = "time::serde::rfc3339")]
    pub noted_at: OffsetDateTime,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct FinanceStatus {
    pub has_accounts: bool,
    #[serde(with = "iso_date::option")]
    #[schema(value_type = Option<String>, format = Date)]
    pub closed_to: Option<Date>,
    /// Invoices not journalised yet, and why.
    pub pending: Vec<PendingPosting>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct CloseInput {
    #[serde(with = "iso_date")]
    #[schema(value_type = String, format = Date)]
    pub closed_to: Date,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct BalanceRow {
    pub account_id: Uuid,
    pub code: String,
    pub name: String,
    pub kind: AccountKind,
    #[schema(value_type = String)]
    #[serde(with = "rust_decimal::serde::str")]
    pub debit: Decimal,
    #[schema(value_type = String)]
    #[serde(with = "rust_decimal::serde::str")]
    pub credit: Decimal,
    /// On the account's normal side.
    #[schema(value_type = String)]
    #[serde(with = "rust_decimal::serde::str")]
    pub balance: Decimal,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct TrialBalance {
    #[serde(with = "iso_date")]
    #[schema(value_type = String, format = Date)]
    pub to: Date,
    pub rows: Vec<BalanceRow>,
    #[schema(value_type = String)]
    #[serde(with = "rust_decimal::serde::str")]
    pub debit_total: Decimal,
    #[schema(value_type = String)]
    #[serde(with = "rust_decimal::serde::str")]
    pub credit_total: Decimal,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct IncomeStatement {
    #[serde(with = "iso_date")]
    #[schema(value_type = String, format = Date)]
    pub from: Date,
    #[serde(with = "iso_date")]
    #[schema(value_type = String, format = Date)]
    pub to: Date,
    pub revenue: Vec<BalanceRow>,
    pub expense: Vec<BalanceRow>,
    #[schema(value_type = String)]
    #[serde(with = "rust_decimal::serde::str")]
    pub revenue_total: Decimal,
    #[schema(value_type = String)]
    #[serde(with = "rust_decimal::serde::str")]
    pub expense_total: Decimal,
    /// Revenue less expense.
    #[schema(value_type = String)]
    #[serde(with = "rust_decimal::serde::str")]
    pub net: Decimal,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct BalanceSheet {
    #[serde(with = "iso_date")]
    #[schema(value_type = String, format = Date)]
    pub to: Date,
    pub assets: Vec<BalanceRow>,
    pub liabilities: Vec<BalanceRow>,
    pub equity: Vec<BalanceRow>,
    /// Revenue less expense of all time up to the day, not yet closed into
    /// equity.
    #[schema(value_type = String)]
    #[serde(with = "rust_decimal::serde::str")]
    pub retained_earnings: Decimal,
    #[schema(value_type = String)]
    #[serde(with = "rust_decimal::serde::str")]
    pub assets_total: Decimal,
    /// Liabilities, equity and retained earnings: equal to the assets.
    #[schema(value_type = String)]
    #[serde(with = "rust_decimal::serde::str")]
    pub liabilities_and_equity_total: Decimal,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct CashAccountBalance {
    pub account_id: Uuid,
    pub code: String,
    pub name: String,
    #[schema(value_type = String)]
    #[serde(with = "rust_decimal::serde::str")]
    pub opening: Decimal,
    #[schema(value_type = String)]
    #[serde(with = "rust_decimal::serde::str")]
    pub closing: Decimal,
}

/// What came in from and went out to one account.
#[derive(Debug, Serialize, ToSchema)]
pub struct CashFlowLine {
    pub account_id: Uuid,
    pub code: String,
    pub name: String,
    pub kind: AccountKind,
    #[schema(value_type = String)]
    #[serde(with = "rust_decimal::serde::str")]
    pub money_in: Decimal,
    #[schema(value_type = String)]
    #[serde(with = "rust_decimal::serde::str")]
    pub money_out: Decimal,
}

/// The movement of cash: the opening plus what came in less what went out is
/// the closing.
#[derive(Debug, Serialize, ToSchema)]
pub struct CashFlow {
    #[serde(with = "iso_date")]
    #[schema(value_type = String, format = Date)]
    pub from: Date,
    #[serde(with = "iso_date")]
    #[schema(value_type = String, format = Date)]
    pub to: Date,
    pub accounts: Vec<CashAccountBalance>,
    pub lines: Vec<CashFlowLine>,
    #[schema(value_type = String)]
    #[serde(with = "rust_decimal::serde::str")]
    pub opening: Decimal,
    #[schema(value_type = String)]
    #[serde(with = "rust_decimal::serde::str")]
    pub money_in: Decimal,
    #[schema(value_type = String)]
    #[serde(with = "rust_decimal::serde::str")]
    pub money_out: Decimal,
    #[schema(value_type = String)]
    #[serde(with = "rust_decimal::serde::str")]
    pub closing: Decimal,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct LedgerEntry {
    pub journal_id: Uuid,
    pub number: String,
    #[serde(with = "iso_date")]
    #[schema(value_type = String, format = Date)]
    pub entry_date: Date,
    pub description: String,
    pub memo: Option<String>,
    #[schema(value_type = String)]
    #[serde(with = "rust_decimal::serde::str")]
    pub debit: Decimal,
    #[schema(value_type = String)]
    #[serde(with = "rust_decimal::serde::str")]
    pub credit: Decimal,
    /// Running balance on the account's normal side.
    #[schema(value_type = String)]
    #[serde(with = "rust_decimal::serde::str")]
    pub balance: Decimal,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct Ledger {
    pub account: Account,
    #[serde(with = "iso_date")]
    #[schema(value_type = String, format = Date)]
    pub from: Date,
    #[serde(with = "iso_date")]
    #[schema(value_type = String, format = Date)]
    pub to: Date,
    #[schema(value_type = String)]
    #[serde(with = "rust_decimal::serde::str")]
    pub opening: Decimal,
    pub entries: Vec<LedgerEntry>,
    #[schema(value_type = String)]
    #[serde(with = "rust_decimal::serde::str")]
    pub closing: Decimal,
}
