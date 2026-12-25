// SPDX-License-Identifier: AGPL-3.0-or-later
//! Shapes of the outpatient cashier.

use super::{PatientSummary, Visit, iso_date};
use rosela_domain::billing::{BillingWait, InvoiceStatus, LineKind, PaymentMethod};
use rosela_domain::emr::PrescriptionStatus;
use rosela_domain::visit::{Payer, VisitStatus};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use time::{Date, OffsetDateTime};
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

/// The tariffs a polyclinic charges by itself for every visit.
#[derive(Debug, Serialize, ToSchema)]
pub struct UnitTariff {
    pub unit_id: Uuid,
    pub unit_name: String,
    pub registration_tariff_id: Option<Uuid>,
    pub consultation_tariff_id: Option<Uuid>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct UnitTariffInput {
    #[serde(default)]
    pub registration_tariff_id: Option<Uuid>,
    /// Charged once the examination has started.
    #[serde(default)]
    pub consultation_tariff_id: Option<Uuid>,
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct CashierQuery {
    /// Day of the visits (`YYYY-MM-DD`); today in the facility's time zone by default.
    #[serde(default, with = "iso_date::option")]
    #[param(value_type = Option<String>, format = Date)]
    pub date: Option<Date>,
}

/// A visit of the day as the cashier sees it.
#[derive(Debug, Serialize, ToSchema)]
pub struct CashierEntry {
    pub visit_id: Uuid,
    pub patient_id: Uuid,
    pub mrn: String,
    pub patient_name: String,
    pub payer: Payer,
    pub unit_name: String,
    pub queue_code: String,
    pub visit_status: VisitStatus,
    pub prescription_status: Option<PrescriptionStatus>,
    /// What the visit still waits for before payment; none when it is ready.
    pub waiting_for: Option<BillingWait>,
    pub invoice_id: Option<Uuid>,
    pub invoice_number: Option<String>,
    pub invoice_status: Option<InvoiceStatus>,
    #[schema(value_type = Option<String>, example = "409000.00")]
    #[serde(with = "rust_decimal::serde::str_option")]
    pub total: Option<Decimal>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct Received {
    pub method: PaymentMethod,
    pub count: i64,
    #[schema(value_type = String, example = "8415000.00")]
    #[serde(with = "rust_decimal::serde::str")]
    pub amount: Decimal,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct CashierDay {
    #[schema(value_type = String, format = Date)]
    #[serde(with = "iso_date")]
    pub date: Date,
    pub entries: Vec<CashierEntry>,
    /// Money received that day, by method (paid invoices only).
    pub received: Vec<Received>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct InvoiceLine {
    pub kind: LineKind,
    pub description: String,
    #[schema(value_type = String, example = "1")]
    #[serde(with = "rust_decimal::serde::str")]
    pub quantity: Decimal,
    #[schema(value_type = String, example = "25000.00")]
    #[serde(with = "rust_decimal::serde::str")]
    pub unit_price: Decimal,
    #[schema(value_type = String, example = "25000.00")]
    #[serde(with = "rust_decimal::serde::str")]
    pub amount: Decimal,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct Payment {
    pub method: PaymentMethod,
    #[schema(value_type = String, example = "409000.00")]
    #[serde(with = "rust_decimal::serde::str")]
    pub amount: Decimal,
    #[schema(value_type = Option<String>, example = "500000.00")]
    #[serde(with = "rust_decimal::serde::str_option")]
    pub tendered: Option<Decimal>,
    #[schema(value_type = Option<String>, example = "91000.00")]
    #[serde(with = "rust_decimal::serde::str_option")]
    pub change: Option<Decimal>,
    pub edc_reference: Option<String>,
    /// The virtual account number or QRIS reference of a bank payment.
    pub bank_reference: Option<String>,
    pub receiver_name: String,
    #[serde(with = "time::serde::rfc3339")]
    pub received_at: OffsetDateTime,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct Invoice {
    pub id: Uuid,
    pub number: String,
    pub status: InvoiceStatus,
    pub facility_name: String,
    pub patient: PatientSummary,
    pub visit: Visit,
    pub lines: Vec<InvoiceLine>,
    #[schema(value_type = String, example = "409000.00")]
    #[serde(with = "rust_decimal::serde::str")]
    pub total: Decimal,
    #[serde(with = "time::serde::rfc3339")]
    pub created_at: OffsetDateTime,
    #[serde(with = "time::serde::rfc3339::option")]
    pub paid_at: Option<OffsetDateTime>,
    pub payment: Option<Payment>,
    #[serde(with = "time::serde::rfc3339::option")]
    pub voided_at: Option<OffsetDateTime>,
    pub void_reason: Option<String>,
}

/// Payment in full. Cash needs what the patient handed over; a card needs
/// the approval code the EDC terminal printed (never the card number).
#[derive(Debug, Deserialize, ToSchema)]
pub struct PaymentInput {
    pub method: PaymentMethod,
    /// The total the cashier showed the patient; payment stops if the
    /// invoice changed since.
    #[schema(value_type = String, example = "409000.00")]
    #[serde(with = "rust_decimal::serde::str")]
    pub expected_total: Decimal,
    #[schema(value_type = Option<String>, example = "500000")]
    #[serde(default, with = "rust_decimal::serde::str_option")]
    pub tendered: Option<Decimal>,
    #[serde(default)]
    pub edc_reference: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct VoidInvoice {
    pub reason: String,
}
