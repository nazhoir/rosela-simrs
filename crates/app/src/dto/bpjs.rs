// SPDX-License-Identifier: AGPL-3.0-or-later
//! Shapes of BPJS VClaim: settings, code mappings, participants, referrals,
//! SEP and control letters.

use super::iso_date;
use rosela_domain::bpjs::{SepBasis, SepService};
use rosela_domain::integration::BpjsEnvironment;
use serde::{Deserialize, Serialize};
use time::{Date, OffsetDateTime};
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

#[derive(Debug, Serialize, ToSchema)]
pub struct BpjsSettings {
    pub configured: bool,
    pub enabled: bool,
    pub environment: Option<BpjsEnvironment>,
    pub vclaim_url: String,
    pub cons_id: String,
    /// The facility's BPJS code (kode PPK).
    pub ppk_code: String,
    pub has_secret: bool,
    pub has_user_key: bool,
    #[serde(with = "time::serde::rfc3339::option")]
    pub updated_at: Option<OffsetDateTime>,
}

/// The secret and user key are kept when left empty.
#[derive(Debug, Deserialize, ToSchema)]
pub struct BpjsSettingsInput {
    pub enabled: bool,
    pub environment: BpjsEnvironment,
    pub vclaim_url: String,
    pub cons_id: String,
    pub ppk_code: String,
    #[serde(default)]
    pub secret: Option<String>,
    #[serde(default)]
    pub user_key: Option<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct BpjsMapping {
    pub id: Uuid,
    pub name: String,
    pub code: Option<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct BpjsMappings {
    /// Polyclinics and emergency units with their BPJS polyclinic code.
    pub units: Vec<BpjsMapping>,
    /// Doctors with their BPJS doctor code (kode DPJP).
    pub doctors: Vec<BpjsMapping>,
}

/// An empty code removes the mapping.
#[derive(Debug, Deserialize, ToSchema)]
pub struct BpjsCodeInput {
    #[serde(default)]
    pub code: Option<String>,
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ParticipantQuery {
    /// BPJS card number, 13 digits.
    #[serde(default)]
    pub card: Option<String>,
    #[serde(default)]
    pub nik: Option<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct Participant {
    pub card_number: String,
    pub nik: Option<String>,
    pub name: String,
    /// `L` or `P`, as BPJS gives it.
    pub sex: Option<String>,
    pub birth_date: Option<String>,
    pub active: bool,
    /// BPJS's own words for the status, such as AKTIF.
    pub status: String,
    pub kind: Option<String>,
    pub class_code: Option<String>,
    pub class_name: Option<String>,
    pub primary_care_code: Option<String>,
    pub primary_care_name: Option<String>,
    pub phone: Option<String>,
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ReferralQuery {
    pub card: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct Referral {
    pub number: String,
    /// `primary_referral` or `hospital_referral`.
    pub basis: SepBasis,
    #[serde(with = "iso_date")]
    #[schema(value_type = String, format = Date)]
    pub date: Date,
    /// A referral is valid for 90 days.
    #[serde(with = "iso_date")]
    #[schema(value_type = String, format = Date)]
    pub valid_until: Date,
    pub expired: bool,
    pub from_code: String,
    pub from_name: String,
    pub poli_code: Option<String>,
    pub poli_name: Option<String>,
    pub diagnosis_code: Option<String>,
    pub diagnosis_name: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct SepInput {
    pub card_number: String,
    pub basis: SepBasis,
    #[serde(default)]
    pub referral_number: Option<String>,
    #[serde(default, with = "iso_date::option")]
    #[schema(value_type = Option<String>, format = Date)]
    pub referral_date: Option<Date>,
    /// BPJS code of the referring facility.
    #[serde(default)]
    pub referral_ppk: Option<String>,
    /// Control letter number, for a control visit.
    #[serde(default)]
    pub control_number: Option<String>,
    /// ICD-10 code of the initial diagnosis.
    pub diagnosis_code: String,
    pub phone: String,
    #[serde(default)]
    pub note: Option<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct Sep {
    pub id: Uuid,
    pub visit_id: Uuid,
    pub number: String,
    pub card_number: String,
    #[serde(with = "iso_date")]
    #[schema(value_type = String, format = Date)]
    pub sep_date: Date,
    pub service: SepService,
    pub basis: SepBasis,
    pub referral_number: Option<String>,
    pub control_number: Option<String>,
    pub poli_code: String,
    pub dpjp_code: String,
    pub diagnosis_code: String,
    pub class_entitled: Option<String>,
    pub participant_name: String,
    pub participant_kind: Option<String>,
    #[serde(with = "time::serde::rfc3339")]
    pub created_at: OffsetDateTime,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct SepDeleteInput {
    pub reason: String,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct ControlLetterInput {
    #[serde(with = "iso_date")]
    #[schema(value_type = String, format = Date)]
    pub planned_date: Date,
    pub unit_id: Uuid,
    pub practitioner_id: Uuid,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ControlLetter {
    pub id: Uuid,
    pub visit_id: Uuid,
    pub number: String,
    pub sep_number: String,
    #[serde(with = "iso_date")]
    #[schema(value_type = String, format = Date)]
    pub planned_date: Date,
    pub unit_id: Uuid,
    pub unit_name: String,
    pub doctor_name: String,
    #[serde(with = "time::serde::rfc3339")]
    pub created_at: OffsetDateTime,
}

/// The BPJS side of a visit.
#[derive(Debug, Serialize, ToSchema)]
pub struct VisitBpjs {
    pub sep: Option<Sep>,
    pub control_letters: Vec<ControlLetter>,
    /// Control letters of this patient for today or later, to issue a
    /// control visit's SEP from.
    pub open_control_letters: Vec<ControlLetter>,
}
