// SPDX-License-Identifier: AGPL-3.0-or-later
//! Claims of medicines at Apotek Online.

use super::iso_date;
use rosela_domain::bpjs::SentState;
use rosela_domain::pcare::DrugClaimKind;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use time::Date;
use utoipa::ToSchema;
use uuid::Uuid;

/// A medicine handed over that could be claimed.
#[derive(Debug, Serialize, ToSchema)]
pub struct ClaimableMedicine {
    /// The item handed over.
    pub id: Uuid,
    pub name: String,
    /// Its code at Apotek Online.
    pub code: Option<String>,
    pub quantity: i32,
    /// How many a day, read from the prescription.
    #[schema(value_type = String, example = "3")]
    #[serde(with = "rust_decimal::serde::str")]
    pub a_day: Decimal,
    /// How many to claim as chronic medicine; the package pays the first
    /// week.
    pub chronic_quantity: i32,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct DrugClaimItem {
    pub id: Uuid,
    pub name: String,
    pub quantity: i32,
    /// How many days it lasts.
    pub days: i32,
    pub state: SentState,
    /// What BPJS said when it refused.
    pub message: Option<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct DrugClaim {
    pub claim_number: String,
    pub receipt_number: String,
    pub kind: DrugClaimKind,
    pub repeatable: bool,
    pub items: Vec<DrugClaimItem>,
}

/// A prescription at Apotek Online.
#[derive(Debug, Serialize, ToSchema)]
pub struct PrescriptionClaim {
    /// The facility uses Apotek Online and the medicines of this visit with
    /// a SEP were handed over.
    pub available: bool,
    pub claim: Option<DrugClaim>,
    pub medicines: Vec<ClaimableMedicine>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct DrugClaimItemInput {
    pub id: Uuid,
    pub quantity: i32,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct DrugClaimInput {
    pub kind: DrugClaimKind,
    /// May be handed over again without a new prescription (iterasi).
    pub repeatable: bool,
    pub items: Vec<DrugClaimItemInput>,
}

/// A claim in the list.
#[derive(Debug, Serialize, ToSchema)]
pub struct DrugClaimEntry {
    pub prescription_id: Uuid,
    pub patient_name: String,
    pub mrn: String,
    pub phone: Option<String>,
    pub sep_number: String,
    pub claim_number: String,
    pub kind: DrugClaimKind,
    pub repeatable: bool,
    #[serde(with = "iso_date")]
    #[schema(value_type = String, format = Date)]
    pub handed_on: Date,
    pub items: i64,
    /// Items BPJS does not have yet.
    pub unsent: i64,
    /// At the pharmacy's own prices.
    #[schema(value_type = String, example = "150000.00")]
    #[serde(with = "rust_decimal::serde::str")]
    pub amount: Decimal,
    #[serde(with = "iso_date::option")]
    #[schema(value_type = Option<String>, format = Date)]
    pub runs_out_on: Option<Date>,
    /// The patient has a later claim of the same kind.
    pub repeated: bool,
}
