// SPDX-License-Identifier: AGPL-3.0-or-later
//! Sisrute and SIRS Online.

use super::iso_date;
use rosela_domain::inpatient::CareClass;
use rosela_domain::kemkes::{KemkesService, SirsRoomStatus, SisruteKind, SisruteList};
use serde::{Deserialize, Serialize};
use time::{Date, OffsetDateTime};
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

#[derive(Debug, Serialize, ToSchema)]
pub struct KemkesSettings {
    pub service: KemkesService,
    pub configured: bool,
    pub enabled: bool,
    pub base_url: String,
    pub user_code: String,
    pub has_password: bool,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct KemkesSettingsInput {
    pub enabled: bool,
    pub base_url: String,
    pub user_code: String,
    /// Blank keeps the stored one.
    #[serde(default)]
    pub password: Option<String>,
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct SisruteListQuery {
    pub list: SisruteList,
    /// Words to look for; for `criterion`, the code of the diagnosis.
    #[serde(default)]
    pub q: String,
}

/// An entry of a code list, there and in what is sent.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct CodedName {
    pub code: String,
    pub name: String,
}

/// What the form of an outgoing referral starts with.
#[derive(Debug, Serialize, ToSchema)]
pub struct SisruteDraft {
    pub referral_id: Uuid,
    pub mrn: String,
    pub patient_name: String,
    pub nik: Option<String>,
    pub card_number: Option<String>,
    pub other_facility: String,
    pub diagnosis: String,
    pub reason: Option<String>,
    pub doctor_name: Option<String>,
    pub doctor_nik: Option<String>,
    pub officer_name: String,
    pub officer_nik: Option<String>,
    pub findings: String,
    pub blood_pressure: Option<String>,
    pub pulse: Option<String>,
    pub temperature: Option<String>,
    pub respiration: Option<String>,
    pub allergy: Option<String>,
    pub treatment: Option<String>,
}

/// Why this facility: codes of Sisrute's criteria, all optional.
#[derive(Debug, Default, Serialize, Deserialize, ToSchema)]
#[serde(default)]
pub struct SisruteCriteria {
    pub criterion: Option<String>,
    pub special_criterion: Option<String>,
    pub staff: Option<String>,
    pub service_category: Option<String>,
    pub care_class: Option<String>,
    pub care_kind: Option<String>,
    pub equipment: Option<String>,
    pub infrastructure: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct SisruteReferralInput {
    pub kind: SisruteKind,
    pub facility: CodedName,
    pub reason: CodedName,
    #[serde(default)]
    pub other_reason: Option<String>,
    pub diagnosis: CodedName,
    /// Code of the service asked for.
    #[serde(default)]
    pub service: Option<String>,
    #[serde(default)]
    pub criteria: SisruteCriteria,
    #[serde(default)]
    pub bpjs_referral_number: Option<String>,
    pub doctor_name: String,
    pub doctor_nik: String,
    pub officer_name: String,
    pub officer_nik: String,
    /// History and physical examination.
    pub findings: String,
    pub conscious: bool,
    pub blood_pressure: String,
    pub pulse: String,
    pub temperature: String,
    pub respiration: String,
    pub general_condition: String,
    /// 0 none, 1 mild, 2 moderate, 3 severe.
    pub pain: u8,
    #[serde(default)]
    pub allergy: Option<String>,
    #[serde(default)]
    pub laboratory: Option<String>,
    #[serde(default)]
    pub radiology: Option<String>,
    #[serde(default)]
    pub treatment: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct SisruteOfficerInput {
    pub officer_name: String,
    pub officer_nik: String,
}

/// An outgoing referral that Sisrute knows.
#[derive(Debug, Serialize, ToSchema)]
pub struct SisruteSent {
    pub referral_id: Uuid,
    pub number: String,
    #[serde(with = "time::serde::rfc3339")]
    pub sent_at: OffsetDateTime,
    #[serde(with = "time::serde::rfc3339::option")]
    pub cancelled_at: Option<OffsetDateTime>,
}

/// Whether Sisrute is on, and which referrals of the days it knows.
#[derive(Debug, Serialize, ToSchema)]
pub struct SisruteSentList {
    pub enabled: bool,
    pub items: Vec<SisruteSent>,
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct SisrutePeriod {
    #[serde(with = "iso_date")]
    #[param(value_type = String, format = Date)]
    pub from: Date,
    #[serde(with = "iso_date")]
    #[param(value_type = String, format = Date)]
    pub to: Date,
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct SisruteDayQuery {
    /// Today when left out.
    #[serde(default, with = "iso_date::option")]
    #[param(value_type = Option<String>, format = Date)]
    pub day: Option<Date>,
}

/// A referral that comes to the facility, as Sisrute shows it.
#[derive(Debug, Serialize, ToSchema)]
pub struct SisruteIncoming {
    pub number: String,
    pub sent_at: String,
    pub status: String,
    pub kind: String,
    pub from_facility: String,
    pub diagnosis: String,
    pub reason: String,
    pub patient_name: String,
    pub nik: Option<String>,
    pub card_number: Option<String>,
    pub sex: String,
    pub birth_date: String,
    pub address: String,
    pub phone: String,
    pub findings: String,
    pub consciousness: String,
    pub blood_pressure: String,
    pub pulse: String,
    pub temperature: String,
    pub respiration: String,
    pub pain: String,
    pub general_condition: String,
    pub allergy: String,
    pub laboratory: String,
    pub radiology: String,
    pub treatment: String,
    /// The patient here with the same NIK.
    pub patient_id: Option<Uuid>,
    pub mrn: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct SisruteAnswerInput {
    pub number: String,
    pub accepted: bool,
    #[serde(default)]
    pub note: Option<String>,
    pub officer_name: String,
    pub officer_nik: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct SirsRoom {
    pub room_id: Uuid,
    pub code: String,
    pub name: String,
    pub unit_name: String,
    pub care_class: CareClass,
    pub is_active: bool,
    pub beds: i64,
    /// Taken, being cleaned or out of use.
    pub occupied: i64,
    pub bed_type: Option<CodedName>,
    pub status: Option<SirsRoomStatus>,
    pub sent_beds: Option<i32>,
    pub sent_occupied: Option<i32>,
    #[serde(with = "time::serde::rfc3339::option")]
    pub sent_at: Option<OffsetDateTime>,
    pub last_error: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct SirsRoomInput {
    /// Null: the room is not reported.
    pub bed_type: Option<CodedName>,
}
