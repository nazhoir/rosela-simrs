// SPDX-License-Identifier: AGPL-3.0-or-later
//! The environmental laboratory.

use super::iso_date;
use rosela_domain::envlab::{EnvCategory, EnvStatus};
use rosela_domain::finance::PayMethod;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use time::{Date, OffsetDateTime};
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

#[derive(Debug, Serialize, ToSchema)]
pub struct EnvCustomer {
    pub id: Uuid,
    pub name: String,
    /// What the customer does, such as a bakery.
    pub business: Option<String>,
    pub address: Option<String>,
    pub phone: Option<String>,
    /// Whom to ask for.
    pub contact: Option<String>,
    pub is_active: bool,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct EnvCustomerInput {
    pub name: String,
    /// What the customer does, such as a bakery.
    #[serde(default)]
    pub business: Option<String>,
    #[serde(default)]
    pub address: Option<String>,
    #[serde(default)]
    pub phone: Option<String>,
    /// Whom to ask for.
    #[serde(default)]
    pub contact: Option<String>,
    #[serde(default = "crate::dto::yes")]
    pub is_active: bool,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct EnvParameter {
    pub id: Uuid,
    pub name: String,
    pub category: EnvCategory,
    pub method: Option<String>,
    pub unit: Option<String>,
    #[schema(value_type = String, example = "150000.00")]
    #[serde(with = "rust_decimal::serde::str")]
    pub price: Decimal,
    pub is_active: bool,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct EnvParameterInput {
    pub name: String,
    pub category: EnvCategory,
    #[serde(default)]
    pub method: Option<String>,
    #[serde(default)]
    pub unit: Option<String>,
    #[schema(value_type = String, example = "150000.00")]
    #[serde(with = "rust_decimal::serde::str")]
    pub price: Decimal,
    #[serde(default = "crate::dto::yes")]
    pub is_active: bool,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct EnvLimit {
    pub parameter_id: Uuid,
    #[schema(value_type = Option<String>, example = "8.5")]
    #[serde(default, with = "rust_decimal::serde::str_option")]
    pub lower_limit: Option<Decimal>,
    #[schema(value_type = Option<String>, example = "8.5")]
    #[serde(default, with = "rust_decimal::serde::str_option")]
    pub upper_limit: Option<Decimal>,
    /// For a result in words, such as "tidak berbau".
    pub expected: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct EnvLimitInput {
    pub parameter_id: Uuid,
    #[schema(value_type = Option<String>, example = "8.5")]
    #[serde(default, with = "rust_decimal::serde::str_option")]
    pub lower_limit: Option<Decimal>,
    #[schema(value_type = Option<String>, example = "8.5")]
    #[serde(default, with = "rust_decimal::serde::str_option")]
    pub upper_limit: Option<Decimal>,
    /// For a result in words, such as "tidak berbau".
    #[serde(default)]
    pub expected: Option<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct EnvSampleKind {
    pub id: Uuid,
    pub name: String,
    /// The regulation the limits come from.
    pub standard: Option<String>,
    pub is_active: bool,
    /// What it is usually tested for.
    pub limits: Vec<EnvLimit>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct EnvSampleKindInput {
    pub name: String,
    #[serde(default)]
    pub standard: Option<String>,
    #[serde(default = "crate::dto::yes")]
    pub is_active: bool,
    #[serde(default)]
    pub limits: Vec<EnvLimitInput>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct EnvSample {
    pub id: Uuid,
    pub number: String,
    pub customer: String,
    pub customer_address: Option<String>,
    pub sample_kind: String,
    pub customer_id: Uuid,
    pub sample_kind_id: Uuid,
    #[serde(with = "iso_date::option")]
    #[schema(value_type = Option<String>, format = Date)]
    pub sampled_on: Option<Date>,
    pub sampled_by: Option<String>,
    pub location: Option<String>,
    pub description: Option<String>,
    /// Such as "2 botol, 1 L".
    pub quantity: Option<String>,
    pub container: Option<String>,
    /// Of the container when it came in.
    pub condition: Option<String>,
    pub note: Option<String>,
    #[schema(value_type = String, format = Date)]
    #[serde(with = "iso_date")]
    pub received_on: Date,
    pub status: EnvStatus,
    pub refuse_reason: Option<String>,
    pub analyst_id: Option<Uuid>,
    pub analyst_name: Option<String>,
    #[serde(with = "iso_date::option")]
    #[schema(value_type = Option<String>, format = Date)]
    pub due_on: Option<Date>,
    /// Why the results went back to the analyst.
    pub return_reason: Option<String>,
    pub standard: Option<String>,
    pub conclusion: Option<String>,
    #[schema(value_type = String, example = "150000.00")]
    #[serde(with = "rust_decimal::serde::str")]
    pub total: Decimal,
    pub tests: i64,
    /// Tests with a result.
    pub tested: i64,
    /// Results outside their limit.
    pub failed: i64,
    pub verified_by_name: Option<String>,
    #[serde(with = "time::serde::rfc3339::option")]
    pub released_at: Option<OffsetDateTime>,
    pub released_by_name: Option<String>,
    /// None while it is not paid.
    pub payment_number: Option<String>,
    #[serde(with = "iso_date::option")]
    #[schema(value_type = Option<String>, format = Date)]
    pub paid_on: Option<Date>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct EnvSampleInput {
    pub customer_id: Uuid,
    pub sample_kind_id: Uuid,
    #[serde(default, with = "iso_date::option")]
    #[schema(value_type = Option<String>, format = Date)]
    pub sampled_on: Option<Date>,
    #[serde(default)]
    pub sampled_by: Option<String>,
    #[serde(default)]
    pub location: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
    /// Such as "2 botol, 1 L".
    #[serde(default)]
    pub quantity: Option<String>,
    #[serde(default)]
    pub container: Option<String>,
    /// Of the container when it came in.
    #[serde(default)]
    pub condition: Option<String>,
    #[serde(default)]
    pub note: Option<String>,
    /// Today by default.
    #[serde(default, with = "iso_date::option")]
    #[schema(value_type = Option<String>, format = Date)]
    pub received_on: Option<Date>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct EnvTest {
    pub parameter_id: Uuid,
    pub name: String,
    pub category: EnvCategory,
    pub method: Option<String>,
    pub unit: Option<String>,
    #[schema(value_type = String, example = "150000.00")]
    #[serde(with = "rust_decimal::serde::str")]
    pub price: Decimal,
    #[schema(value_type = Option<String>, example = "8.5")]
    #[serde(default, with = "rust_decimal::serde::str_option")]
    pub lower_limit: Option<Decimal>,
    #[schema(value_type = Option<String>, example = "8.5")]
    #[serde(default, with = "rust_decimal::serde::str_option")]
    pub upper_limit: Option<Decimal>,
    pub expected: Option<String>,
    pub result: Option<String>,
    /// None without a limit, or when the result does not say.
    pub meets: Option<bool>,
    pub tested_by_name: Option<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct EnvSampleDetail {
    pub sample: EnvSample,
    pub tests: Vec<EnvTest>,
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct EnvSampleQuery {
    pub status: Option<EnvStatus>,
    pub customer_id: Option<Uuid>,
    pub unpaid: Option<bool>,
    #[serde(default, with = "iso_date::option")]
    #[param(value_type = Option<String>, format = Date)]
    pub from: Option<Date>,
    #[serde(default, with = "iso_date::option")]
    #[param(value_type = Option<String>, format = Date)]
    pub to: Option<Date>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct EnvReason {
    pub reason: String,
}

/// What an accepted sample is tested for, by whom and by when.
#[derive(Debug, Deserialize, ToSchema)]
pub struct EnvAcceptance {
    #[serde(default)]
    pub parameter_ids: Vec<Uuid>,
    #[serde(default)]
    pub analyst_id: Option<Uuid>,
    #[serde(default, with = "iso_date::option")]
    #[schema(value_type = Option<String>, format = Date)]
    pub due_on: Option<Date>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct EnvResultInput {
    pub parameter_id: Uuid,
    /// Such as "7,2" or "< 0,01"; nothing clears it.
    #[serde(default)]
    pub result: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct EnvResults {
    #[serde(default)]
    pub results: Vec<EnvResultInput>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct EnvRelease {
    #[serde(default)]
    pub conclusion: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct EnvPaymentInput {
    #[serde(default, with = "iso_date::option")]
    #[schema(value_type = Option<String>, format = Date)]
    pub paid_on: Option<Date>,
    pub method: PayMethod,
    #[serde(default)]
    pub account_id: Option<Uuid>,
    #[serde(default)]
    pub reference: Option<String>,
}
