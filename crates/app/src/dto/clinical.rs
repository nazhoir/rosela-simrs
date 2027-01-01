// SPDX-License-Identifier: AGPL-3.0-or-later
//! Shapes for the examination: CPPT/SOAP notes, diagnoses, procedures,
//! allergies, the drug list and prescriptions.

use super::{PatientSummary, Visit, VitalSigns, iso_date};
use rosela_domain::emr::{
    AllergyCategory, AllergySeverity, CaseStatus, DiagnosisKind, DrugClass, DrugForm, DrugKind,
    NoteStatus, PrescriptionStatus, Prognosis, Route,
};
use rosela_domain::medication::PrescriptionPurpose;
use rosela_domain::visit::Payer;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use time::{Date, OffsetDateTime};
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

#[derive(Debug, Serialize, ToSchema)]
pub struct Allergy {
    pub id: Uuid,
    pub substance: String,
    pub reaction: Option<String>,
    pub severity: Option<AllergySeverity>,
    pub category: Option<AllergyCategory>,
    #[serde(with = "time::serde::rfc3339")]
    pub recorded_at: OffsetDateTime,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct AllergyInput {
    /// A drug, food or other substance, for example "Amoxicillin".
    pub substance: String,
    #[serde(default)]
    pub reaction: Option<String>,
    #[serde(default)]
    pub severity: Option<AllergySeverity>,
    /// What it is; allergies without one stay out of SATUSEHAT.
    #[serde(default)]
    pub category: Option<AllergyCategory>,
}

/// Why an entry is set aside. It stays in the record.
#[derive(Debug, Deserialize, ToSchema)]
pub struct RemoveEntry {
    pub reason: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct Note {
    pub id: Uuid,
    pub visit_id: Uuid,
    pub author_name: String,
    /// The author's practitioner kind (doctor, nurse, ...), if any.
    pub author_profession: Option<String>,
    /// True for the signed-in user's own notes.
    pub is_mine: bool,
    pub subjective: Option<String>,
    pub objective: Option<String>,
    pub assessment: Option<String>,
    pub plan: Option<String>,
    pub prognosis: Option<Prognosis>,
    pub status: NoteStatus,
    #[serde(with = "time::serde::rfc3339")]
    pub created_at: OffsetDateTime,
    #[serde(with = "time::serde::rfc3339")]
    pub updated_at: OffsetDateTime,
    #[serde(with = "time::serde::rfc3339::option")]
    pub signed_at: Option<OffsetDateTime>,
    /// The note this one corrects.
    pub replaces: Option<Uuid>,
    /// Set when a later note corrected this one.
    pub replaced_by: Option<Uuid>,
    pub correction_reason: Option<String>,
}

/// SOAP text of a note. Empty parts may be left out.
#[derive(Debug, Default, Deserialize, ToSchema)]
pub struct NoteInput {
    #[serde(default)]
    pub subjective: Option<String>,
    #[serde(default)]
    pub objective: Option<String>,
    #[serde(default)]
    pub assessment: Option<String>,
    #[serde(default)]
    pub plan: Option<String>,
    #[serde(default)]
    pub prognosis: Option<Prognosis>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct SignNote {
    /// Also finish the examination: the visit leaves the queue and the
    /// prescription goes to the pharmacy. Needs a primary diagnosis.
    #[serde(default)]
    pub finish: bool,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct NoteCorrection {
    #[serde(flatten)]
    pub text: NoteInput,
    pub reason: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct Diagnosis {
    pub id: Uuid,
    pub code: String,
    pub display: String,
    pub code_version: String,
    pub kind: DiagnosisKind,
    pub case_status: CaseStatus,
    #[serde(with = "time::serde::rfc3339")]
    pub recorded_at: OffsetDateTime,
    #[serde(with = "time::serde::rfc3339::option")]
    pub removed_at: Option<OffsetDateTime>,
    pub removed_reason: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct DiagnosisInput {
    /// An ICD-10 code of the active version, for example "I10".
    pub code: String,
    pub kind: DiagnosisKind,
    #[serde(default = "new_case")]
    pub case_status: CaseStatus,
}

fn new_case() -> CaseStatus {
    CaseStatus::New
}

#[derive(Debug, Serialize, ToSchema)]
pub struct Procedure {
    pub id: Uuid,
    pub code: String,
    pub display: String,
    pub code_version: String,
    pub tariff_id: Option<Uuid>,
    pub doctor_id: Option<Uuid>,
    pub nurse_id: Option<Uuid>,
    pub quantity: i32,
    pub note: Option<String>,
    #[serde(with = "time::serde::rfc3339")]
    pub recorded_at: OffsetDateTime,
    #[serde(with = "time::serde::rfc3339::option")]
    pub removed_at: Option<OffsetDateTime>,
    pub removed_reason: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct ProcedureInput {
    /// An ICD-9-CM code of the active version, for example "96.04".
    pub code: String,
    #[serde(default = "one")]
    pub quantity: i32,
    /// The tariff the cashier charges for it.
    #[serde(default)]
    pub tariff_id: Option<Uuid>,
    /// The doctor who did it; whoever records it, when a doctor, or the
    /// doctor of the visit when left out.
    #[serde(default)]
    pub doctor_id: Option<Uuid>,
    /// The nurse or other staff who did it or assisted; whoever records it,
    /// when not a doctor, when left out.
    #[serde(default)]
    pub nurse_id: Option<Uuid>,
    #[serde(default)]
    pub note: Option<String>,
}

fn one() -> i32 {
    1
}

// ----- drugs and prescriptions -------------------------------------------------

#[derive(Debug, Serialize, ToSchema)]
pub struct Drug {
    pub id: Uuid,
    pub code: String,
    pub name: String,
    pub generic_name: Option<String>,
    pub form: DrugForm,
    pub strength: Option<String>,
    pub unit: String,
    #[schema(value_type = String, example = "1500.00")]
    #[serde(with = "rust_decimal::serde::str")]
    pub price: Decimal,
    pub kfa_code: Option<String>,
    pub is_active: bool,
    /// Below this quantity, across all stores, the drug shows as low.
    #[schema(value_type = String, example = "100")]
    #[serde(with = "rust_decimal::serde::str")]
    pub min_stock: Decimal,
    pub kind: DrugKind,
    pub drug_class: Option<DrugClass>,
    pub category: Option<String>,
    pub manufacturer: Option<String>,
    /// What it is bought in, such as a box.
    pub purchase_unit: Option<String>,
    /// How many units make one purchase unit.
    #[schema(value_type = String, example = "100")]
    #[serde(with = "rust_decimal::serde::str")]
    pub per_purchase: Decimal,
    /// Needs a second check before it is given.
    pub high_alert: bool,
    /// Who it may be prescribed to; empty for everyone.
    pub payers: Vec<Payer>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct DrugInput {
    pub code: String,
    pub name: String,
    #[serde(default)]
    pub generic_name: Option<String>,
    pub form: DrugForm,
    #[serde(default)]
    pub strength: Option<String>,
    pub unit: String,
    #[schema(value_type = String, example = "1500.00")]
    #[serde(with = "rust_decimal::serde::str")]
    pub price: Decimal,
    #[serde(default)]
    pub kfa_code: Option<String>,
    #[serde(default = "active")]
    pub is_active: bool,
    #[schema(value_type = Option<String>, example = "100")]
    #[serde(default, with = "rust_decimal::serde::str_option")]
    pub min_stock: Option<Decimal>,
    /// `drug` for a new entry; unchanged when left out.
    #[serde(default)]
    pub kind: Option<DrugKind>,
    #[serde(default)]
    pub drug_class: Option<DrugClass>,
    #[serde(default)]
    pub category: Option<String>,
    #[serde(default)]
    pub manufacturer: Option<String>,
    #[serde(default)]
    pub purchase_unit: Option<String>,
    #[schema(value_type = Option<String>, example = "100")]
    #[serde(default, with = "rust_decimal::serde::str_option")]
    pub per_purchase: Option<Decimal>,
    #[serde(default)]
    pub high_alert: bool,
    #[serde(default)]
    pub payers: Vec<Payer>,
}

fn active() -> bool {
    true
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct DrugQuery {
    pub q: Option<String>,
    /// Include drugs that are no longer used.
    #[serde(default)]
    pub all: bool,
    /// Only drugs that may be prescribed to a patient of this payer.
    pub payer: Option<Payer>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct PrescriptionItem {
    pub id: Uuid,
    pub drug_id: Uuid,
    pub drug_name: String,
    pub dose: String,
    pub frequency: String,
    pub route: Route,
    #[schema(value_type = String, example = "30")]
    #[serde(with = "rust_decimal::serde::str")]
    pub quantity: Decimal,
    pub instructions: Option<String>,
    /// The compounded drug it goes into.
    pub compound_id: Option<Uuid>,
    /// How much of it goes into one unit of the compounded drug.
    pub per_unit: Option<String>,
}

/// Several drugs mixed into capsules, powders or a pot (racikan).
#[derive(Debug, Serialize, ToSchema)]
pub struct Compound {
    pub id: Uuid,
    pub name: String,
    pub method: String,
    #[schema(value_type = String, example = "12")]
    #[serde(with = "rust_decimal::serde::str")]
    pub quantity: Decimal,
    pub unit: String,
    pub dose: String,
    pub frequency: String,
    pub route: Route,
    pub instructions: Option<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct Prescription {
    pub id: Uuid,
    pub visit_id: Uuid,
    pub status: PrescriptionStatus,
    pub purpose: PrescriptionPurpose,
    pub note: Option<String>,
    /// Every drug, those that go into a compounded one included.
    pub items: Vec<PrescriptionItem>,
    pub compounds: Vec<Compound>,
    #[serde(with = "time::serde::rfc3339")]
    pub created_at: OffsetDateTime,
    #[serde(with = "time::serde::rfc3339::option")]
    pub submitted_at: Option<OffsetDateTime>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct PrescriptionItemInput {
    pub drug_id: Uuid,
    /// "500 mg", "1 tablet"
    pub dose: String,
    /// "3 x 1", "1 x 1 pagi"
    pub frequency: String,
    pub route: Route,
    #[schema(value_type = String, example = "30")]
    #[serde(with = "rust_decimal::serde::str")]
    pub quantity: Decimal,
    #[serde(default)]
    pub instructions: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct CompoundInput {
    pub name: String,
    pub method: String,
    #[schema(value_type = String, example = "12")]
    #[serde(with = "rust_decimal::serde::str")]
    pub quantity: Decimal,
    pub unit: String,
    pub dose: String,
    pub frequency: String,
    pub route: Route,
    #[serde(default)]
    pub instructions: Option<String>,
    pub items: Vec<IngredientInput>,
}

/// A drug that goes into a compounded one.
#[derive(Debug, Deserialize, ToSchema)]
pub struct IngredientInput {
    pub drug_id: Uuid,
    /// "1/2 tablet", "50 mg"
    pub per_unit: String,
    /// Units taken for the whole compound.
    #[schema(value_type = String, example = "6")]
    #[serde(with = "rust_decimal::serde::str")]
    pub quantity: Decimal,
}

/// The whole draft prescription; items replace the earlier list.
#[derive(Debug, Deserialize, ToSchema)]
pub struct PrescriptionInput {
    pub items: Vec<PrescriptionItemInput>,
    #[serde(default)]
    pub compounds: Vec<CompoundInput>,
    /// Treatment when left out; anything else is for inpatients.
    #[serde(default)]
    pub purpose: Option<PrescriptionPurpose>,
    #[serde(default)]
    pub note: Option<String>,
}

// ----- the record of a visit ---------------------------------------------------

#[derive(Debug, Serialize, ToSchema)]
pub struct HistoryVisit {
    pub visit_id: Uuid,
    #[schema(value_type = String, format = Date)]
    #[serde(with = "iso_date")]
    pub visit_date: Date,
    pub unit_name: String,
    pub practitioner_name: Option<String>,
    pub primary_code: Option<String>,
    pub primary_display: Option<String>,
}

/// One finished visit in the overview of a patient.
#[derive(Debug, Serialize, ToSchema)]
pub struct OverviewVisit {
    pub visit_id: Uuid,
    #[schema(value_type = String, format = Date)]
    #[serde(with = "iso_date")]
    pub visit_date: Date,
    pub unit_name: String,
    pub practitioner_name: Option<String>,
    pub inpatient: bool,
    /// Code and name, the primary one first.
    pub diagnoses: Vec<String>,
    pub procedures: Vec<String>,
    pub drugs: Vec<String>,
}

/// The course of a patient's care on one page, for whoever sees them next.
#[derive(Debug, Serialize, ToSchema)]
pub struct PatientOverview {
    pub patient: PatientSummary,
    pub allergies: Vec<Allergy>,
    /// The latest finished visits, newest first, at most a hundred.
    pub visits: Vec<OverviewVisit>,
}

/// Everything the examination screen shows. Opening it is recorded in the
/// audit log.
#[derive(Debug, Serialize, ToSchema)]
pub struct ClinicalRecord {
    pub visit: Visit,
    pub patient: PatientSummary,
    pub allergies: Vec<Allergy>,
    /// Newest first; the first is the current entry.
    pub vitals: Vec<VitalSigns>,
    pub notes: Vec<Note>,
    pub diagnoses: Vec<Diagnosis>,
    pub procedures: Vec<Procedure>,
    /// The latest prescription.
    pub prescription: Option<Prescription>,
    /// For an inpatient: the prescriptions written before the latest one,
    /// newest first.
    pub earlier_prescriptions: Vec<Prescription>,
    /// True for an inpatient stay: prescriptions go to the pharmacy one by
    /// one, and only the discharge ends the visit.
    pub inpatient: bool,
    /// Earlier finished visits, newest first.
    pub history: Vec<HistoryVisit>,
    /// False once the visit is closed and the correction window has passed.
    pub editable: bool,
}
