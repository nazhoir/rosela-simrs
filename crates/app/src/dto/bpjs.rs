// SPDX-License-Identifier: AGPL-3.0-or-later
//! Shapes of BPJS VClaim: settings, code mappings, participants, referrals,
//! SEP and control letters.

use super::iso_date;
use rosela_domain::bpjs::{
    BackReferralDrug, BpjsService, LetterContent, LetterKind, ReferralExtent, SepBasis, SepService,
};
use rosela_domain::bpjs_lookup::{BpjsLookup, LookupGroup, LookupParam};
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
    /// Order letters for admission, referrals and back-referrals.
    pub letters: Vec<BpjsLetter>,
    /// Order letters for admission of this patient for today or later.
    pub open_admission_orders: Vec<BpjsLetter>,
}

// ----- other letters -------------------------------------------------------------

/// A letter BPJS issued for a visit besides the SEP and the control letter.
#[derive(Debug, Serialize, ToSchema)]
pub struct BpjsLetter {
    pub id: Uuid,
    pub kind: LetterKind,
    pub number: String,
    pub card_number: String,
    #[serde(with = "iso_date::option")]
    #[schema(value_type = Option<String>, format = Date)]
    pub planned_date: Option<Date>,
    pub content: LetterContent,
    pub created_by_name: String,
    #[serde(with = "time::serde::rfc3339")]
    pub created_at: OffsetDateTime,
}

/// An order letter for admission (SPRI).
#[derive(Debug, Deserialize, ToSchema)]
pub struct AdmissionOrderInput {
    /// Needed only when the visit has no SEP.
    #[serde(default)]
    pub card_number: Option<String>,
    #[serde(with = "iso_date")]
    #[schema(value_type = String, format = Date)]
    pub planned_date: Date,
    /// The unit whose BPJS polyclinic code names the specialty.
    pub unit_id: Uuid,
    pub practitioner_id: Uuid,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct BpjsReferralInput {
    /// The BPJS code and name of the facility.
    pub to_code: String,
    pub to_name: String,
    pub extent: ReferralExtent,
    #[serde(with = "iso_date")]
    #[schema(value_type = String, format = Date)]
    pub planned_date: Date,
    /// ICD-10.
    pub diagnosis_code: String,
    #[serde(default)]
    pub poli_code: Option<String>,
    #[serde(default)]
    pub note: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct SpecialReferralInput {
    /// ICD-10 codes, the primary diagnosis first.
    pub diagnoses: Vec<String>,
    /// ICD-9-CM codes.
    #[serde(default)]
    pub procedures: Vec<String>,
}

/// Program rujuk balik. Codes come from the references of BPJS.
#[derive(Debug, Deserialize, ToSchema)]
pub struct BackReferralInput {
    pub programme_code: String,
    pub programme_name: String,
    #[serde(default)]
    pub email: Option<String>,
    pub drugs: Vec<BackReferralDrug>,
    #[serde(default)]
    pub note: Option<String>,
    #[serde(default)]
    pub advice: Option<String>,
}

// ----- questions -----------------------------------------------------------------

#[derive(Debug, Serialize, ToSchema)]
pub struct BpjsLookupInfo {
    pub lookup: BpjsLookup,
    pub group: LookupGroup,
    pub params: Vec<LookupParam>,
}

/// What a question is told; each asks only for what it needs.
#[derive(Debug, Default, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct BpjsLookupQuery {
    #[serde(default)]
    pub keyword: Option<String>,
    #[serde(default)]
    pub number: Option<String>,
    #[serde(default)]
    pub card: Option<String>,
    #[serde(default, with = "iso_date::option")]
    #[param(value_type = Option<String>, format = Date)]
    pub date: Option<Date>,
    #[serde(default, with = "iso_date::option")]
    #[param(value_type = Option<String>, format = Date)]
    pub from: Option<Date>,
    #[serde(default, with = "iso_date::option")]
    #[param(value_type = Option<String>, format = Date)]
    pub to: Option<Date>,
    #[serde(default)]
    pub month: Option<i32>,
    #[serde(default)]
    pub year: Option<i32>,
    /// 1 inpatient, 2 outpatient.
    #[serde(default)]
    pub service: Option<String>,
    /// 1 being verified, 2 pending, 3 paid.
    #[serde(default)]
    pub claim_status: Option<String>,
    /// 1 primary care, 2 hospital.
    #[serde(default)]
    pub level: Option<String>,
    #[serde(default)]
    pub polyclinic: Option<String>,
    /// The code of a province or a regency.
    #[serde(default)]
    pub area: Option<String>,
    /// PCare: 10 outpatient, 20 inpatient, 50 health promotion.
    #[serde(default)]
    pub care: Option<String>,
    /// PCare: `true` or `false`.
    #[serde(default)]
    pub inpatient: Option<String>,
    /// PCare: 01 food, 02 air, 03 medicine.
    #[serde(default)]
    pub allergy: Option<String>,
    /// Codes of the references of PCare.
    #[serde(default)]
    pub specialty: Option<String>,
    #[serde(default)]
    pub subspecialty: Option<String>,
    #[serde(default)]
    pub facility_type: Option<String>,
    #[serde(default)]
    pub special: Option<String>,
    /// Apotek Online: 1 back-referral programme, 2 chronic, 3 chemotherapy;
    /// 0 for all where BPJS allows it.
    #[serde(default)]
    pub drug_kind: Option<String>,
    /// Apotek Online: 0 not verified, 1 verified.
    #[serde(default)]
    pub drug_claim_status: Option<String>,
    /// PCare: 01 diabetes, 02 hypertension.
    #[serde(default)]
    pub club: Option<String>,
}

/// An answer of BPJS as a table; columns keep the names BPJS uses.
#[derive(Debug, Serialize, ToSchema)]
pub struct BpjsTable {
    pub columns: Vec<String>,
    pub rows: Vec<Vec<String>>,
}

// ----- the other gateways ----------------------------------------------------------

#[derive(Debug, Serialize, ToSchema)]
pub struct BpjsServiceSettings {
    pub service: BpjsService,
    pub configured: bool,
    pub enabled: bool,
    pub base_url: String,
    /// Empty when the VClaim consumer id is used.
    pub cons_id: Option<String>,
    pub has_secret: bool,
    pub has_user_key: bool,
    pub username: Option<String>,
    pub has_password: bool,
    pub ppk_code: Option<String>,
    #[serde(with = "time::serde::rfc3339::option")]
    pub updated_at: Option<OffsetDateTime>,
}

/// Secrets are kept when left empty.
#[derive(Debug, Deserialize, ToSchema)]
pub struct BpjsServiceInput {
    pub enabled: bool,
    pub base_url: String,
    #[serde(default)]
    pub cons_id: Option<String>,
    #[serde(default)]
    pub secret: Option<String>,
    #[serde(default)]
    pub user_key: Option<String>,
    #[serde(default)]
    pub username: Option<String>,
    #[serde(default)]
    pub password: Option<String>,
    #[serde(default)]
    pub ppk_code: Option<String>,
}

/// Where the participant's care history opens, at BPJS.
#[derive(Debug, Serialize, ToSchema)]
pub struct CareHistoryLink {
    pub url: String,
}
