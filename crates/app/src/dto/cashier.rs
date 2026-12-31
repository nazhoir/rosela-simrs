// SPDX-License-Identifier: AGPL-3.0-or-later
//! Extra charges, deposits, guarantors, receivables and cashier shifts.

use super::iso_date;
use rosela_domain::billing::{
    AdjustmentKind, CollectionStatus, Debtor, DepositKind, GuarantorKind, MoneyMethod,
    PaymentMethod, ReceivableKind, ReceivableStatus,
};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use time::{Date, OffsetDateTime};
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

/// A charge or discount added by hand to what a visit owes.
#[derive(Debug, Serialize, ToSchema)]
pub struct Adjustment {
    pub id: Uuid,
    pub kind: AdjustmentKind,
    pub description: String,
    #[schema(value_type = String, example = "150000.00")]
    #[serde(with = "rust_decimal::serde::str")]
    pub amount: Decimal,
    pub created_by_name: String,
    #[serde(with = "time::serde::rfc3339")]
    pub created_at: OffsetDateTime,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct AdjustmentInput {
    pub kind: AdjustmentKind,
    /// What it is for; patients read it on the invoice.
    pub description: String,
    /// Above zero, for a discount too.
    #[schema(value_type = String, example = "150000.00")]
    #[serde(with = "rust_decimal::serde::str")]
    pub amount: Decimal,
}

/// Settings of the facility's invoices.
#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct InvoiceSettings {
    /// Text at the foot of every invoice, such as the bank account.
    #[serde(default)]
    pub note: Option<String>,
}

/// Someone who pays for patients besides themselves and BPJS.
#[derive(Debug, Serialize, ToSchema)]
pub struct Guarantor {
    pub id: Uuid,
    pub kind: GuarantorKind,
    pub code: String,
    pub name: String,
    pub contact: Option<String>,
    pub phone: Option<String>,
    pub email: Option<String>,
    pub address: Option<String>,
    /// Days it has to pay a bill.
    pub payment_days: i16,
    pub is_active: bool,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct GuarantorInput {
    pub kind: GuarantorKind,
    pub code: String,
    pub name: String,
    #[serde(default)]
    pub contact: Option<String>,
    #[serde(default)]
    pub phone: Option<String>,
    #[serde(default)]
    pub email: Option<String>,
    #[serde(default)]
    pub address: Option<String>,
    #[schema(minimum = 0, maximum = 365)]
    pub payment_days: i16,
    pub is_active: bool,
}

/// One time a deposit went up or down.
#[derive(Debug, Serialize, ToSchema)]
pub struct Deposit {
    pub id: Uuid,
    pub number: String,
    pub patient_id: Uuid,
    pub mrn: String,
    pub patient_name: String,
    pub kind: DepositKind,
    /// Below zero when the deposit shrank.
    #[schema(value_type = String, example = "150000.00")]
    #[serde(with = "rust_decimal::serde::str")]
    pub amount: Decimal,
    pub method: Option<MoneyMethod>,
    pub reference: Option<String>,
    pub invoice_number: Option<String>,
    pub note: Option<String>,
    pub created_by_name: String,
    #[serde(with = "time::serde::rfc3339")]
    pub created_at: OffsetDateTime,
}

/// A patient's deposit with everything that happened to it.
#[derive(Debug, Serialize, ToSchema)]
pub struct PatientDeposit {
    pub patient_id: Uuid,
    pub mrn: String,
    pub patient_name: String,
    #[schema(value_type = String, example = "150000.00")]
    #[serde(with = "rust_decimal::serde::str")]
    pub balance: Decimal,
    pub entries: Vec<Deposit>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct DepositBalance {
    pub patient_id: Uuid,
    pub mrn: String,
    pub patient_name: String,
    #[schema(value_type = String, example = "150000.00")]
    #[serde(with = "rust_decimal::serde::str")]
    pub balance: Decimal,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct DepositInput {
    /// Gives money back instead of taking it.
    #[serde(default)]
    pub refund: bool,
    #[schema(value_type = String, example = "150000.00")]
    #[serde(with = "rust_decimal::serde::str")]
    pub amount: Decimal,
    pub method: MoneyMethod,
    /// The approval code of the EDC terminal or the transfer reference.
    #[serde(default)]
    pub reference: Option<String>,
    #[serde(default)]
    pub note: Option<String>,
}

/// Days, both inclusive; this month by default.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct CashPeriodQuery {
    #[serde(default, with = "iso_date::option")]
    #[param(value_type = Option<String>, format = Date)]
    pub from: Option<Date>,
    #[serde(default, with = "iso_date::option")]
    #[param(value_type = Option<String>, format = Date)]
    pub to: Option<Date>,
}

/// Something someone owes the facility.
#[derive(Debug, Serialize, ToSchema)]
pub struct Receivable {
    pub id: Uuid,
    pub number: String,
    pub kind: ReceivableKind,
    pub debtor: Debtor,
    /// The guarantor, the person, the patient or BPJS Kesehatan.
    pub debtor_name: String,
    pub patient_id: Option<Uuid>,
    pub mrn: Option<String>,
    pub patient_name: Option<String>,
    pub guarantor_id: Option<Uuid>,
    pub invoice_id: Option<Uuid>,
    pub invoice_number: Option<String>,
    pub collection_id: Option<Uuid>,
    pub collection_number: Option<String>,
    pub category: Option<String>,
    pub description: String,
    #[schema(value_type = String, example = "150000.00")]
    #[serde(with = "rust_decimal::serde::str")]
    pub amount: Decimal,
    /// Paid or written off so far.
    #[schema(value_type = String, example = "150000.00")]
    #[serde(with = "rust_decimal::serde::str")]
    pub settled: Decimal,
    #[schema(value_type = String, example = "150000.00")]
    #[serde(with = "rust_decimal::serde::str")]
    pub outstanding: Decimal,
    pub status: ReceivableStatus,
    #[schema(value_type = String, format = Date)]
    #[serde(with = "iso_date")]
    pub issued_on: Date,
    #[schema(value_type = String, format = Date)]
    #[serde(with = "iso_date")]
    pub due_on: Date,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ReceivablePayment {
    pub id: Uuid,
    pub number: String,
    #[schema(value_type = String, format = Date)]
    #[serde(with = "iso_date")]
    pub paid_on: Date,
    pub method: Option<MoneyMethod>,
    #[schema(value_type = String, example = "150000.00")]
    #[serde(with = "rust_decimal::serde::str")]
    pub amount: Decimal,
    /// Written off when above zero; paid on top when below.
    #[schema(value_type = String, example = "150000.00")]
    #[serde(with = "rust_decimal::serde::str")]
    pub difference: Decimal,
    pub reference: Option<String>,
    pub note: Option<String>,
    pub received_by_name: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ReceivableDetail {
    pub receivable: Receivable,
    pub payments: Vec<ReceivablePayment>,
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ReceivableQuery {
    #[param(inline)]
    pub kind: Option<ReceivableKind>,
    #[param(inline)]
    pub debtor: Option<Debtor>,
    #[param(inline)]
    pub status: Option<ReceivableStatus>,
    pub guarantor_id: Option<Uuid>,
    pub patient_id: Option<Uuid>,
    /// Days of issue.
    #[serde(default, with = "iso_date::option")]
    #[param(value_type = Option<String>, format = Date)]
    pub from: Option<Date>,
    #[serde(default, with = "iso_date::option")]
    #[param(value_type = Option<String>, format = Date)]
    pub to: Option<Date>,
}

/// A service billed outside a visit, or money lent.
#[derive(Debug, Deserialize, ToSchema)]
pub struct ReceivableInput {
    /// `service` or `loan`; an invoice makes its own.
    pub kind: ReceivableKind,
    /// Who owes it: a guarantor, or a person by name.
    #[serde(default)]
    pub guarantor_id: Option<Uuid>,
    #[serde(default)]
    pub person_name: Option<String>,
    #[serde(default)]
    pub category: Option<String>,
    pub description: String,
    #[schema(value_type = String, example = "150000.00")]
    #[serde(with = "rust_decimal::serde::str")]
    pub amount: Decimal,
    /// How the money of a loan was handed out.
    #[serde(default)]
    pub method: Option<MoneyMethod>,
    #[serde(default, with = "iso_date::option")]
    #[schema(value_type = Option<String>, format = Date)]
    pub issued_on: Option<Date>,
    #[serde(default, with = "iso_date::option")]
    #[schema(value_type = Option<String>, format = Date)]
    pub due_on: Option<Date>,
}

/// Money received for a receivable, or what is written off.
#[derive(Debug, Deserialize, ToSchema)]
pub struct ReceivablePaymentInput {
    #[serde(default, with = "iso_date::option")]
    #[schema(value_type = Option<String>, format = Date)]
    pub paid_on: Option<Date>,
    #[serde(default)]
    pub method: Option<MoneyMethod>,
    #[schema(value_type = String, example = "150000.00")]
    #[serde(with = "rust_decimal::serde::str")]
    pub amount: Decimal,
    /// Above zero to write off a part, below when more was paid than owed.
    #[schema(value_type = Option<String>, example = "150000.00")]
    #[serde(default, with = "rust_decimal::serde::str_option")]
    pub difference: Option<Decimal>,
    #[serde(default)]
    pub reference: Option<String>,
    #[serde(default)]
    pub note: Option<String>,
}

/// A bill to a guarantor or BPJS for several receivables.
#[derive(Debug, Serialize, ToSchema)]
pub struct Collection {
    pub id: Uuid,
    pub number: String,
    pub debtor: Debtor,
    pub guarantor_id: Option<Uuid>,
    pub debtor_name: String,
    pub debtor_address: Option<String>,
    pub status: CollectionStatus,
    #[schema(value_type = String, format = Date)]
    #[serde(with = "iso_date")]
    pub issued_on: Date,
    #[schema(value_type = String, format = Date)]
    #[serde(with = "iso_date")]
    pub due_on: Date,
    pub note: Option<String>,
    pub items: i64,
    #[schema(value_type = String, example = "150000.00")]
    #[serde(with = "rust_decimal::serde::str")]
    pub amount: Decimal,
    #[schema(value_type = String, example = "150000.00")]
    #[serde(with = "rust_decimal::serde::str")]
    pub settled: Decimal,
    pub created_by_name: String,
    pub approved_by_name: Option<String>,
    #[serde(with = "time::serde::rfc3339::option")]
    pub approved_at: Option<OffsetDateTime>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct CollectionDetail {
    pub collection: Collection,
    pub receivables: Vec<Receivable>,
    /// The facility's text for the foot of bills.
    pub invoice_note: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct CollectionInput {
    /// Empty for a bill to BPJS Kesehatan.
    #[serde(default)]
    pub guarantor_id: Option<Uuid>,
    pub receivable_ids: Vec<Uuid>,
    #[serde(default, with = "iso_date::option")]
    #[schema(value_type = Option<String>, format = Date)]
    pub due_on: Option<Date>,
    #[serde(default)]
    pub note: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct CollectionDecision {
    /// Cancels the draft instead; its receivables can be billed again.
    #[serde(default)]
    pub cancel: bool,
}

/// Payment of everything still open on a bill at once.
#[derive(Debug, Deserialize, ToSchema)]
pub struct CollectionPaymentInput {
    #[serde(default, with = "iso_date::option")]
    #[schema(value_type = Option<String>, format = Date)]
    pub paid_on: Option<Date>,
    pub method: MoneyMethod,
    #[serde(default)]
    pub reference: Option<String>,
    /// What came in; it must be all that is open.
    #[schema(value_type = String, example = "150000.00")]
    #[serde(with = "rust_decimal::serde::str")]
    pub amount: Decimal,
}

/// What came in and went out during a shift, by source and method.
#[derive(Debug, Serialize, ToSchema)]
pub struct CashSum {
    /// `invoice`, `deposit` or `receivable`.
    pub source: String,
    pub method: PaymentMethod,
    pub count: i64,
    #[schema(value_type = String, example = "150000.00")]
    #[serde(with = "rust_decimal::serde::str")]
    pub amount: Decimal,
}

/// A cashier's turn at the counter, from the opening cash to the count.
#[derive(Debug, Serialize, ToSchema)]
pub struct CashierShift {
    pub id: Uuid,
    pub user_name: String,
    #[serde(with = "time::serde::rfc3339")]
    pub opened_at: OffsetDateTime,
    #[schema(value_type = String, example = "150000.00")]
    #[serde(with = "rust_decimal::serde::str")]
    pub opening_cash: Decimal,
    #[serde(with = "time::serde::rfc3339::option")]
    pub closed_at: Option<OffsetDateTime>,
    /// The cash there should be: now for an open shift, at closing otherwise.
    #[schema(value_type = String, example = "150000.00")]
    #[serde(with = "rust_decimal::serde::str")]
    pub expected_cash: Decimal,
    #[schema(value_type = Option<String>, example = "150000.00")]
    #[serde(with = "rust_decimal::serde::str_option")]
    pub counted_cash: Option<Decimal>,
    pub note: Option<String>,
    pub sums: Vec<CashSum>,
}

/// The shift of the signed-in user, if one is open.
#[derive(Debug, Serialize, ToSchema)]
pub struct CurrentCashierShift {
    pub shift: Option<CashierShift>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct OpenShiftInput {
    #[schema(value_type = String, example = "150000.00")]
    #[serde(with = "rust_decimal::serde::str")]
    pub opening_cash: Decimal,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct CloseShiftInput {
    #[schema(value_type = String, example = "150000.00")]
    #[serde(with = "rust_decimal::serde::str")]
    pub counted_cash: Decimal,
    #[serde(default)]
    pub note: Option<String>,
}
