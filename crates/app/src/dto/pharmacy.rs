// SPDX-License-Identifier: AGPL-3.0-or-later
//! Shapes of the outpatient pharmacy: the work list, the review and the
//! handover.

use super::{Allergy, Diagnosis, PatientSummary, Prescription, iso_date};
use rosela_domain::emr::{PrescriptionStatus, ReceiverRelation};
use rosela_domain::medication::PrescriptionPurpose;
use rosela_domain::patient::Sex;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use time::{Date, OffsetDateTime};
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct PharmacyQuery {
    /// Day the prescriptions were sent (`YYYY-MM-DD`); today in the facility's time zone by default.
    #[serde(default, with = "iso_date::option")]
    #[param(value_type = Option<String>, format = Date)]
    pub date: Option<Date>,
    pub status: Option<PrescriptionStatus>,
}

/// A prescription in the pharmacy's work list.
#[derive(Debug, Serialize, ToSchema)]
pub struct PharmacyEntry {
    pub prescription_id: Uuid,
    pub visit_id: Uuid,
    pub patient_id: Uuid,
    pub status: PrescriptionStatus,
    pub mrn: String,
    pub patient_name: String,
    pub sex: Sex,
    pub age_years: i32,
    pub queue_code: String,
    pub unit_name: String,
    pub purpose: PrescriptionPurpose,
    pub prescriber_name: String,
    pub item_count: i64,
    #[serde(with = "time::serde::rfc3339::option")]
    pub submitted_at: Option<OffsetDateTime>,
    #[serde(with = "time::serde::rfc3339::option")]
    pub reviewed_at: Option<OffsetDateTime>,
    #[serde(with = "time::serde::rfc3339::option")]
    pub dispensed_at: Option<OffsetDateTime>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct PrescriptionReview {
    pub reviewer_name: String,
    #[serde(with = "time::serde::rfc3339")]
    pub reviewed_at: OffsetDateTime,
    pub note: Option<String>,
}

/// The pharmacist's checks (telaah resep). Each must be confirmed.
#[derive(Debug, Deserialize, ToSchema)]
pub struct ReviewInput {
    /// Patient, prescriber, date and signature are complete.
    pub administrative: bool,
    /// Dosage form, strength, stability and compatibility fit.
    pub pharmaceutical: bool,
    /// Dose, duplication, interactions, allergies and contraindications.
    pub clinical: bool,
    #[serde(default)]
    pub note: Option<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct DispensedItem {
    pub prescription_item_id: Uuid,
    pub drug_name: String,
    pub unit: String,
    #[schema(value_type = String, example = "10")]
    #[serde(with = "rust_decimal::serde::str")]
    pub quantity: Decimal,
    #[schema(value_type = String, example = "350.00")]
    #[serde(with = "rust_decimal::serde::str")]
    pub unit_price: Decimal,
    pub short_reason: Option<String>,
    /// The batches it was taken from, when the facility keeps stock.
    pub batches: Vec<DispensedBatch>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct DispensedBatch {
    pub batch_no: String,
    #[serde(with = "iso_date")]
    #[schema(value_type = String, format = Date)]
    pub expiry_date: Date,
    #[schema(value_type = String, example = "10")]
    #[serde(with = "rust_decimal::serde::str")]
    pub quantity: Decimal,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct Dispense {
    pub dispenser_name: String,
    #[serde(with = "time::serde::rfc3339")]
    pub dispensed_at: OffsetDateTime,
    pub received_by: String,
    pub receiver_relation: ReceiverRelation,
    pub counselled: bool,
    pub note: Option<String>,
    /// Embalase, tuslah and the fees of compounding.
    #[schema(value_type = String, example = "1500.00")]
    #[serde(with = "rust_decimal::serde::str")]
    pub service_fee: Decimal,
    pub items: Vec<DispensedItem>,
}

/// One item handed over. Less than prescribed needs a reason.
#[derive(Debug, Deserialize, ToSchema)]
pub struct DispenseItemInput {
    pub prescription_item_id: Uuid,
    #[schema(value_type = String, example = "10")]
    #[serde(with = "rust_decimal::serde::str")]
    pub quantity: Decimal,
    #[serde(default)]
    pub short_reason: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct DispenseInput {
    /// Every item of the prescription, once.
    pub items: Vec<DispenseItemInput>,
    pub received_by: String,
    pub receiver_relation: ReceiverRelation,
    /// Drug information (PIO) was given; required.
    pub counselled: bool,
    #[serde(default)]
    pub note: Option<String>,
}

/// What the pharmacist sees of a prescription.
#[derive(Debug, Serialize, ToSchema)]
pub struct PharmacyPrescription {
    pub entry: PharmacyEntry,
    pub patient: PatientSummary,
    pub allergies: Vec<Allergy>,
    /// Diagnoses still in force, for the clinical check.
    pub diagnoses: Vec<Diagnosis>,
    pub prescription: Prescription,
    /// Current price of each drug for this patient, by drug id, for the
    /// handover total.
    pub prices: Vec<DrugPrice>,
    /// Embalase, tuslah and the fees of compounding when everything is
    /// handed over.
    #[schema(value_type = String, example = "1500.00")]
    #[serde(with = "rust_decimal::serde::str")]
    pub service_fee: Decimal,
    pub review: Option<PrescriptionReview>,
    pub dispense: Option<Dispense>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct DrugPrice {
    pub drug_id: Uuid,
    pub unit: String,
    #[schema(value_type = String, example = "350.00")]
    #[serde(with = "rust_decimal::serde::str")]
    pub price: Decimal,
    /// Usable stock in the store that serves the outpatient pharmacy; left
    /// out while the facility keeps no stock.
    #[schema(value_type = Option<String>, example = "120")]
    #[serde(with = "rust_decimal::serde::str_option")]
    pub available: Option<Decimal>,
}
