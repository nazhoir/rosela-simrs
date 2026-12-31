// SPDX-License-Identifier: AGPL-3.0-or-later
//! Medical service fees: who earned what and what was paid of it.

use super::iso_date;
use rosela_domain::fee::FeePart;
use rosela_domain::finance::PayMethod;
use rosela_domain::visit::Payer;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use time::{Date, OffsetDateTime};
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

/// A share of a paid invoice line that belongs to a person.
#[derive(Debug, Serialize, ToSchema)]
pub struct Fee {
    pub id: Uuid,
    /// The day the invoice was paid.
    #[schema(value_type = String, format = Date)]
    #[serde(with = "iso_date")]
    pub fee_date: Date,
    pub part: FeePart,
    /// None until someone is named.
    pub employee_id: Option<Uuid>,
    pub employee_name: Option<String>,
    /// Below zero for one taken back after its invoice was voided.
    #[schema(value_type = String, example = "150000.00")]
    #[serde(with = "rust_decimal::serde::str")]
    pub amount: Decimal,
    pub payment_number: Option<String>,
    pub invoice_number: String,
    pub description: String,
    #[schema(value_type = String, example = "150000.00")]
    #[serde(with = "rust_decimal::serde::str")]
    pub quantity: Decimal,
    #[schema(value_type = String, example = "150000.00")]
    #[serde(with = "rust_decimal::serde::str")]
    pub line_amount: Decimal,
    pub unit_name: String,
    pub mrn: String,
    pub patient_name: String,
    pub payer: Payer,
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct FeeQuery {
    /// The first of the month when left out.
    #[serde(default, with = "iso_date::option")]
    #[param(value_type = Option<String>, format = Date)]
    pub from: Option<Date>,
    /// Today when left out.
    #[serde(default, with = "iso_date::option")]
    #[param(value_type = Option<String>, format = Date)]
    pub to: Option<Date>,
    pub part: Option<FeePart>,
    pub employee_id: Option<Uuid>,
    /// Only shares that name nobody.
    #[serde(default)]
    pub nameless: bool,
    #[serde(default)]
    pub unpaid: bool,
}

/// What one person earned in a period.
#[derive(Debug, Serialize, ToSchema)]
pub struct FeeEarned {
    /// None for the shares that name nobody.
    pub employee_id: Option<Uuid>,
    pub employee_name: Option<String>,
    #[schema(value_type = String, example = "150000.00")]
    #[serde(with = "rust_decimal::serde::str")]
    pub doctor: Decimal,
    #[schema(value_type = String, example = "150000.00")]
    #[serde(with = "rust_decimal::serde::str")]
    pub nurse: Decimal,
    #[schema(value_type = String, example = "150000.00")]
    #[serde(with = "rust_decimal::serde::str")]
    pub anaesthetist: Decimal,
    #[schema(value_type = String, example = "150000.00")]
    #[serde(with = "rust_decimal::serde::str")]
    pub referral: Decimal,
    #[schema(value_type = String, example = "150000.00")]
    #[serde(with = "rust_decimal::serde::str")]
    pub total: Decimal,
    #[schema(value_type = String, example = "150000.00")]
    #[serde(with = "rust_decimal::serde::str")]
    pub unpaid: Decimal,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct FeeAssignInput {
    pub employee_id: Uuid,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct FeePayment {
    pub id: Uuid,
    pub number: String,
    pub employee_id: Uuid,
    pub employee_name: String,
    #[schema(value_type = String, format = Date)]
    #[serde(with = "iso_date")]
    pub period_from: Date,
    #[schema(value_type = String, format = Date)]
    #[serde(with = "iso_date")]
    pub period_to: Date,
    #[schema(value_type = String, format = Date)]
    #[serde(with = "iso_date")]
    pub paid_on: Date,
    #[schema(value_type = String, example = "150000.00")]
    #[serde(with = "rust_decimal::serde::str")]
    pub gross: Decimal,
    #[schema(value_type = String, example = "150000.00")]
    #[serde(with = "rust_decimal::serde::str")]
    pub tax: Decimal,
    #[schema(value_type = String, example = "150000.00")]
    #[serde(with = "rust_decimal::serde::str")]
    pub net: Decimal,
    pub method: PayMethod,
    pub account_name: Option<String>,
    pub reference: Option<String>,
    pub note: Option<String>,
    pub paid_by_name: String,
    #[serde(with = "time::serde::rfc3339")]
    pub created_at: OffsetDateTime,
    #[serde(with = "time::serde::rfc3339::option")]
    pub voided_at: Option<OffsetDateTime>,
    pub void_reason: Option<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct FeePaymentDetail {
    pub payment: FeePayment,
    pub fees: Vec<Fee>,
}

/// Pays what a person earned in a period and has not been paid yet.
#[derive(Debug, Deserialize, ToSchema)]
pub struct FeePaymentInput {
    pub employee_id: Uuid,
    #[schema(value_type = String, format = Date)]
    #[serde(with = "iso_date")]
    pub period_from: Date,
    #[schema(value_type = String, format = Date)]
    #[serde(with = "iso_date")]
    pub period_to: Date,
    /// The unpaid total that was shown; nothing is paid when it changed.
    #[schema(value_type = String, example = "150000.00")]
    #[serde(with = "rust_decimal::serde::str")]
    pub expected_gross: Decimal,
    /// Income tax the facility keeps back.
    #[schema(value_type = Option<String>, example = "150000.00")]
    #[serde(default, with = "rust_decimal::serde::str_option")]
    pub tax: Option<Decimal>,
    /// Today when left out.
    #[serde(default, with = "iso_date::option")]
    #[schema(value_type = Option<String>, format = Date)]
    pub paid_on: Option<Date>,
    pub method: PayMethod,
    /// The cash account it goes through; that of the method when left out.
    #[serde(default)]
    pub account_id: Option<Uuid>,
    /// Required for a transfer.
    #[serde(default)]
    pub reference: Option<String>,
    #[serde(default)]
    pub note: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct FeePaymentVoid {
    pub reason: String,
}
