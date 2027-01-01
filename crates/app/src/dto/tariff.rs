// SPDX-License-Identifier: AGPL-3.0-or-later
//! How a tariff is shared and its prices per payer and care class.

use super::Tariff;
use rosela_domain::claim::TariffCategory;
use rosela_domain::fee::FeePart;
use rosela_domain::inpatient::CareClass;
use rosela_domain::visit::Payer;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

/// What a part gets of a tariff's amount.
#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct TariffShare {
    pub part: FeePart,
    #[schema(value_type = String, example = "150000.00")]
    #[serde(with = "rust_decimal::serde::str")]
    pub amount: Decimal,
}

/// The price of a tariff for a payer, a care class or both.
#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct TariffPrice {
    #[serde(default)]
    pub payer: Option<Payer>,
    #[serde(default)]
    pub care_class: Option<CareClass>,
    #[schema(value_type = String, example = "150000.00")]
    #[serde(with = "rust_decimal::serde::str")]
    pub amount: Decimal,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct TariffDetail {
    pub tariff: Tariff,
    /// The facility keeps the rest.
    pub shares: Vec<TariffShare>,
    pub prices: Vec<TariffPrice>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct TariffInput {
    pub name: String,
    #[schema(value_type = String, example = "150000.00")]
    #[serde(with = "rust_decimal::serde::str")]
    pub amount: Decimal,
    #[serde(default = "crate::dto::yes")]
    pub is_active: bool,
    #[serde(default)]
    pub shares: Vec<TariffShare>,
    #[serde(default)]
    pub prices: Vec<TariffPrice>,
    /// Where it goes in an INA-CBG claim; without one the kind of charge decides.
    #[serde(default)]
    pub claim_category: Option<TariffCategory>,
    /// Code in KPTL, the ministry's classification of procedures and services.
    #[serde(default)]
    pub kptl_code: Option<String>,
}
