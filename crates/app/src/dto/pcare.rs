// SPDX-License-Identifier: AGPL-3.0-or-later
//! PCare, for primary care facilities.

use super::iso_date;
use rosela_domain::bpjs::SentState;
use rosela_domain::pcare::{ActivityKind, ClubKind, Examination, MappedKind, PrimaryCare};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use time::{Date, OffsetDateTime};
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

/// Something here and its code at a BPJS service.
#[derive(Debug, Serialize, ToSchema)]
pub struct ServiceCode {
    pub id: Uuid,
    pub name: String,
    pub code: Option<String>,
    /// What BPJS calls it.
    pub code_name: Option<String>,
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ServiceCodeQuery {
    /// Part of the name, or the code.
    #[serde(default)]
    pub q: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct ServiceCodeInput {
    /// Empty removes the mapping.
    #[serde(default)]
    pub code: Option<String>,
    #[serde(default)]
    pub name: Option<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct PcareRegistration {
    pub card_number: String,
    #[serde(with = "iso_date")]
    #[schema(value_type = String, format = Date)]
    pub registered_on: Date,
    pub poli_code: String,
    pub care: PrimaryCare,
    pub sick: bool,
    /// The queue number PCare gave.
    pub queue_number: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct PcareItem {
    pub kind: MappedKind,
    pub name: String,
    pub state: SentState,
    /// What BPJS said when it refused.
    pub message: Option<String>,
}

/// A visit at PCare.
#[derive(Debug, Serialize, ToSchema)]
pub struct PcareVisit {
    /// The facility uses PCare.
    pub available: bool,
    pub registration: Option<PcareRegistration>,
    /// The visit's number at BPJS, once the examination is sent.
    pub visit_number: Option<String>,
    pub examination: Option<Examination>,
    #[serde(with = "time::serde::rfc3339::option")]
    pub sent_at: Option<OffsetDateTime>,
    pub items: Vec<PcareItem>,
    /// The prognosis of the last signed note, as a PCare code.
    pub suggested_prognosis: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct PcareRegistrationInput {
    pub card_number: String,
    pub care: PrimaryCare,
    /// Not a healthy visit, such as a check-up or counselling.
    pub sick: bool,
    #[serde(default)]
    pub complaint: Option<String>,
    #[serde(default)]
    pub waist_cm: Option<i16>,
}

// ----- group activities ------------------------------------------------------------------

#[derive(Debug, Serialize, ToSchema)]
pub struct PcareParticipant {
    pub card_number: String,
    pub full_name: String,
}

/// A group activity of the chronic disease programme (Prolanis).
#[derive(Debug, Serialize, ToSchema)]
pub struct PcareActivity {
    pub id: Uuid,
    pub number: String,
    pub club_name: String,
    pub club_kind: ClubKind,
    pub kind: ActivityKind,
    #[serde(with = "iso_date")]
    #[schema(value_type = String, format = Date)]
    pub held_on: Date,
    pub topic: String,
    pub speaker: String,
    pub location: String,
    pub note: Option<String>,
    #[schema(value_type = String, example = "150000.00")]
    #[serde(with = "rust_decimal::serde::str")]
    pub cost: Decimal,
    pub participants: Vec<PcareParticipant>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct PcareActivityInput {
    pub club_code: String,
    pub club_name: String,
    pub club_kind: ClubKind,
    pub kind: ActivityKind,
    #[serde(with = "iso_date")]
    #[schema(value_type = String, format = Date)]
    pub held_on: Date,
    pub topic: String,
    pub speaker: String,
    pub location: String,
    #[serde(default)]
    pub note: Option<String>,
    #[serde(default, with = "rust_decimal::serde::str_option")]
    #[schema(value_type = Option<String>, example = "150000.00")]
    pub cost: Option<Decimal>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct PcareParticipantInput {
    pub card_number: String,
}
