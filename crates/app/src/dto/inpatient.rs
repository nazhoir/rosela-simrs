// SPDX-License-Identifier: AGPL-3.0-or-later
//! Shapes of inpatient care: rooms, beds, class tariffs, the bed board,
//! admissions, transfers and discharges.

use super::Visit;
use rosela_domain::inpatient::{
    AdmissionOrigin, BedStatus, CareClass, DischargeCondition, DischargeKind, EntitledClass,
    RoomSex,
};
use rosela_domain::patient::Sex;
use rosela_domain::visit::Payer;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

#[derive(Debug, Serialize, ToSchema)]
pub struct Bed {
    pub id: Uuid,
    pub code: String,
    pub status: BedStatus,
    #[serde(with = "time::serde::rfc3339")]
    pub status_at: OffsetDateTime,
    pub is_active: bool,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct Room {
    pub id: Uuid,
    /// The ward (a unit of kind inpatient).
    pub unit_id: Uuid,
    pub unit_name: String,
    pub code: String,
    pub name: String,
    pub care_class: CareClass,
    pub sex: RoomSex,
    pub is_active: bool,
    pub beds: Vec<Bed>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct RoomInput {
    pub unit_id: Uuid,
    pub code: String,
    pub name: String,
    pub care_class: CareClass,
    #[serde(default = "mixed")]
    pub sex: RoomSex,
    /// Codes of the beds to create with the room, for example A, B, C.
    #[serde(default)]
    pub beds: Vec<String>,
}

fn mixed() -> RoomSex {
    RoomSex::Mixed
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct RoomUpdate {
    pub name: String,
    pub care_class: CareClass,
    pub sex: RoomSex,
    pub is_active: bool,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct BedInput {
    pub code: String,
}

/// Cleaning to available, available or cleaning to maintenance,
/// maintenance to available, or taking a free bed out of use.
#[derive(Debug, Deserialize, ToSchema)]
pub struct BedUpdate {
    #[serde(default)]
    pub status: Option<BedStatus>,
    #[serde(default)]
    pub is_active: Option<bool>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ClassTariff {
    pub care_class: CareClass,
    pub tariff_id: Option<Uuid>,
    pub tariff_name: Option<String>,
    pub amount: Option<Decimal>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct ClassTariffInput {
    /// The daily tariff of the class; empty to charge nothing for it.
    #[serde(default)]
    pub tariff_id: Option<Uuid>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct BedOccupant {
    pub visit_id: Uuid,
    pub patient_id: Uuid,
    pub mrn: String,
    pub patient_name: String,
    pub sex: Sex,
    #[serde(with = "time::serde::rfc3339")]
    pub admitted_at: OffsetDateTime,
    pub attending_name: String,
    pub payer: Payer,
    /// Days since admission, as counted for the length of stay.
    pub length_of_stay: i64,
}

/// One bed on the board.
#[derive(Debug, Serialize, ToSchema)]
pub struct BoardBed {
    pub bed_id: Uuid,
    pub bed_code: String,
    pub status: BedStatus,
    #[serde(with = "time::serde::rfc3339")]
    pub status_at: OffsetDateTime,
    pub room_id: Uuid,
    pub room_code: String,
    pub room_name: String,
    pub care_class: CareClass,
    pub room_sex: RoomSex,
    pub unit_id: Uuid,
    pub unit_name: String,
    pub occupant: Option<BedOccupant>,
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct WardQuery {
    /// Only this ward.
    #[serde(default)]
    pub unit_id: Option<Uuid>,
    /// Also patients discharged in the last 7 days.
    #[serde(default)]
    pub recent: bool,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct AdmissionInput {
    pub patient_id: Uuid,
    /// A free bed; its room gives the ward and the care class.
    pub bed_id: Uuid,
    /// Dokter penanggung jawab pelayanan (DPJP).
    pub attending_id: Uuid,
    pub origin: AdmissionOrigin,
    /// The emergency visit with the disposition "admitted", or the
    /// outpatient visit the doctor admitted from.
    #[serde(default)]
    pub origin_visit_id: Option<Uuid>,
    #[serde(default = "self_pay")]
    pub payer: Payer,
    /// For a BPJS participant: the class they are entitled to.
    #[serde(default)]
    pub entitled_class: Option<EntitledClass>,
    /// The working diagnosis on admission.
    pub admission_diagnosis: String,
    #[serde(default)]
    pub note: Option<String>,
}

fn self_pay() -> Payer {
    Payer::SelfPay
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct BedTransferInput {
    /// A free bed, in the same ward or another.
    pub bed_id: Uuid,
    pub reason: String,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct AttendingInput {
    pub attending_id: Uuid,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct DischargeInput {
    pub kind: DischargeKind,
    pub condition: DischargeCondition,
    #[serde(default, with = "time::serde::rfc3339::option")]
    #[schema(value_type = Option<String>, format = DateTime)]
    pub time_of_death: Option<OffsetDateTime>,
    /// The facility, for a referral.
    #[serde(default)]
    pub referred_to: Option<String>,
    /// Why the patient was referred or left against advice.
    #[serde(default)]
    pub reason: Option<String>,
    /// The course of the stay (ringkasan perawatan).
    pub hospital_course: String,
    /// Instructions for the patient at home.
    #[serde(default)]
    pub instructions: Option<String>,
    /// The follow-up visit, for example the polyclinic and date.
    #[serde(default)]
    pub follow_up: Option<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct BedStay {
    pub id: Uuid,
    pub bed_id: Uuid,
    pub bed_code: String,
    pub room_name: String,
    pub unit_name: String,
    pub care_class: CareClass,
    #[serde(with = "time::serde::rfc3339")]
    pub started_at: OffsetDateTime,
    #[serde(with = "time::serde::rfc3339::option")]
    pub ended_at: Option<OffsetDateTime>,
    pub reason: Option<String>,
    pub moved_by_name: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct Discharge {
    pub kind: DischargeKind,
    pub condition: DischargeCondition,
    #[serde(with = "time::serde::rfc3339")]
    pub discharged_at: OffsetDateTime,
    #[serde(with = "time::serde::rfc3339::option")]
    pub time_of_death: Option<OffsetDateTime>,
    pub referred_to: Option<String>,
    pub reason: Option<String>,
    pub hospital_course: Option<String>,
    pub instructions: Option<String>,
    pub follow_up: Option<String>,
    pub discharged_by_name: Option<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct Admission {
    pub visit: Visit,
    pub origin: AdmissionOrigin,
    pub origin_visit_id: Option<Uuid>,
    #[serde(with = "time::serde::rfc3339")]
    pub admitted_at: OffsetDateTime,
    pub attending_id: Uuid,
    pub attending_name: String,
    pub care_class: CareClass,
    pub entitled_class: Option<EntitledClass>,
    pub admission_diagnosis: String,
    pub admission_note: Option<String>,
    pub admitted_by_name: String,
    pub bed_id: Option<Uuid>,
    pub bed_code: Option<String>,
    pub room_name: Option<String>,
    /// Days so far, or of the whole stay once discharged.
    pub length_of_stay: i64,
    pub discharge: Option<Discharge>,
    /// Every bed of the stay, oldest first; filled when one admission is
    /// opened.
    pub stays: Vec<BedStay>,
}

/// An emergency patient whose disposition was "admitted" and who has no
/// bed yet.
#[derive(Debug, Serialize, ToSchema)]
pub struct PendingAdmission {
    pub visit_id: Uuid,
    pub patient_id: Uuid,
    pub mrn: String,
    pub patient_name: String,
    pub sex: Sex,
    pub payer: Payer,
    /// The ward the emergency doctor wrote down.
    pub destination: Option<String>,
    #[serde(with = "time::serde::rfc3339")]
    pub disposition_at: OffsetDateTime,
    pub practitioner_id: Option<Uuid>,
    pub practitioner_name: Option<String>,
    /// The primary diagnosis of the emergency visit, if any.
    pub diagnosis: Option<String>,
}

// ----- bed availability (Aplicares) ----------------------------------------------------

#[derive(Debug, Serialize, ToSchema)]
pub struct AplicaresClass {
    pub care_class: CareClass,
    /// The code sent to BPJS.
    pub code: String,
    /// The code Rosela assumes when none is set.
    pub default_code: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct AplicaresSettings {
    /// False until the VClaim settings are saved.
    pub available: bool,
    pub enabled: bool,
    pub aplicares_url: Option<String>,
    /// False when the VClaim user key is used.
    pub has_user_key: bool,
    pub classes: Vec<AplicaresClass>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct AplicaresClassInput {
    pub care_class: CareClass,
    /// Empty to go back to the default code.
    #[serde(default)]
    pub code: Option<String>,
}

/// The user key is kept when left empty.
#[derive(Debug, Deserialize, ToSchema)]
pub struct AplicaresSettingsInput {
    pub enabled: bool,
    #[serde(default)]
    pub aplicares_url: Option<String>,
    #[serde(default)]
    pub user_key: Option<String>,
    #[serde(default)]
    pub classes: Vec<AplicaresClassInput>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum AplicaresStatus {
    /// Not sent yet, or waiting for the worker.
    Pending,
    Sent,
    /// BPJS refused it; see the error.
    Failed,
    /// Taken out at BPJS because the room is out of use.
    Deleted,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct AplicaresRoom {
    pub room_id: Uuid,
    pub code: String,
    pub name: String,
    pub unit_name: String,
    pub care_class: CareClass,
    pub class_code: String,
    pub is_active: bool,
    pub capacity: i64,
    pub available: i64,
    /// Absent until the room was first queued.
    pub status: Option<AplicaresStatus>,
    /// What BPJS was last told.
    pub sent_capacity: Option<i32>,
    pub sent_available: Option<i32>,
    #[serde(with = "time::serde::rfc3339::option")]
    pub sent_at: Option<OffsetDateTime>,
    pub last_error: Option<String>,
}

/// Beds of a care class, without any patient data.
#[derive(Debug, Serialize, ToSchema)]
pub struct BedAvailability {
    pub care_class: CareClass,
    pub capacity: i64,
    pub available: i64,
    pub occupied: i64,
}
