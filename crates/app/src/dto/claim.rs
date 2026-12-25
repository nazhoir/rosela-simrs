// SPDX-License-Identifier: AGPL-3.0-or-later
//! Shapes of INA-CBG claims: the E-Klaim connection, claims and the BPJS
//! visits that are ready to be claimed.

use super::iso_date;
use rosela_domain::bpjs::SepService;
use rosela_domain::claim::{CareKind, ClaimStatus, TariffCategory};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use time::{Date, OffsetDateTime};
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

#[derive(Debug, Serialize, ToSchema)]
pub struct EklaimSettings {
    pub configured: bool,
    pub enabled: bool,
    pub url: String,
    pub coder_nik: String,
    pub tariff_code: String,
    pub has_key: bool,
    #[serde(with = "time::serde::rfc3339::option")]
    pub updated_at: Option<OffsetDateTime>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct EklaimSettingsInput {
    pub enabled: bool,
    /// The web service of the hospital's E-Klaim, for example
    /// `http://eklaim.local/E-Klaim/ws.php`.
    pub url: String,
    /// The encryption key of E-Klaim (64 hex characters); empty keeps the
    /// stored key.
    #[serde(default)]
    pub encryption_key: Option<String>,
    pub coder_nik: String,
    pub tariff_code: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ClaimTariff {
    pub category: TariffCategory,
    #[schema(value_type = String)]
    pub amount: Decimal,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct Claim {
    pub id: Uuid,
    pub visit_id: Uuid,
    pub patient_id: Uuid,
    pub patient_name: String,
    pub mrn: String,
    pub sep_number: String,
    pub card_number: String,
    pub care_kind: CareKind,
    pub status: ClaimStatus,
    #[serde(with = "iso_date")]
    #[schema(value_type = String, format = Date)]
    pub admitted_on: Date,
    #[serde(with = "iso_date")]
    #[schema(value_type = String, format = Date)]
    pub discharged_on: Date,
    /// Care class of the claim, 1 to 3.
    pub care_class: i16,
    /// E-Klaim's discharge status, 1 to 5.
    pub discharge_status: i16,
    pub dpjp_name: String,
    /// ICD-10 codes, primary first.
    pub diagnoses: Vec<String>,
    /// ICD-9-CM codes.
    pub procedures: Vec<String>,
    pub tariffs: Vec<ClaimTariff>,
    /// The hospital's charges (tarif rumah sakit).
    #[schema(value_type = String)]
    pub total: Decimal,
    pub cbg_code: Option<String>,
    pub cbg_description: Option<String>,
    #[schema(value_type = Option<String>)]
    pub cbg_tariff: Option<Decimal>,
    #[serde(with = "time::serde::rfc3339::option")]
    pub grouped_at: Option<OffsetDateTime>,
    #[serde(with = "time::serde::rfc3339::option")]
    pub final_at: Option<OffsetDateTime>,
    #[serde(with = "time::serde::rfc3339::option")]
    pub sent_at: Option<OffsetDateTime>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ClaimCandidate {
    pub visit_id: Uuid,
    pub patient_name: String,
    pub mrn: String,
    pub sep_number: String,
    pub service: SepService,
    /// Day of discharge, or of the visit.
    #[serde(with = "iso_date")]
    #[schema(value_type = String, format = Date)]
    pub day: Date,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ClaimTotal {
    pub status: ClaimStatus,
    pub count: i64,
    #[schema(value_type = String)]
    pub total: Decimal,
    #[schema(value_type = String)]
    pub cbg_tariff: Decimal,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ClaimOverview {
    #[serde(with = "iso_date")]
    #[schema(value_type = String, format = Date)]
    pub from: Date,
    #[serde(with = "iso_date")]
    #[schema(value_type = String, format = Date)]
    pub to: Date,
    pub totals: Vec<ClaimTotal>,
    pub claims: Vec<Claim>,
    pub candidates: Vec<ClaimCandidate>,
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ClaimQuery {
    pub status: Option<ClaimStatus>,
    /// First discharge day (`YYYY-MM-DD`); the first of this month by
    /// default.
    #[serde(default, with = "iso_date::option")]
    #[param(value_type = Option<String>, format = Date)]
    pub from: Option<Date>,
    /// Last discharge day (`YYYY-MM-DD`); today by default.
    #[serde(default, with = "iso_date::option")]
    #[param(value_type = Option<String>, format = Date)]
    pub to: Option<Date>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct ClaimPrepareInput {
    pub visit_id: Uuid,
}
