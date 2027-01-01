// SPDX-License-Identifier: AGPL-3.0-or-later
//! Rules for the electronic medical record (rekam medis elektronik).

use crate::DomainError;
use crate::code_enum;

code_enum! {
    pub enum DiagnosisKind {
        Primary => "primary",
        Secondary => "secondary",
    }
}

code_enum! {
    /// A new case, or a control visit for a case already known.
    pub enum CaseStatus {
        New => "new",
        Old => "old",
    }
}

code_enum! {
    pub enum AllergySeverity {
        Mild => "mild",
        Moderate => "moderate",
        Severe => "severe",
    }
}

code_enum! {
    /// What kind of thing a patient reacts to.
    pub enum AllergyCategory {
        Medication => "medication",
        Food => "food",
        Environment => "environment",
        /// Vaccines, serum and blood products.
        Biologic => "biologic",
    }
}

code_enum! {
    /// How the doctor expects the illness to go.
    pub enum Prognosis {
        Good => "good",
        /// Dubia et bonam.
        Fair => "fair",
        /// Dubia et malam.
        Guarded => "guarded",
        Poor => "poor",
    }
}

code_enum! {
    pub enum NoteStatus {
        Draft => "draft",
        Signed => "signed",
    }
}

code_enum! {
    /// A clinical form record. A voided one was entered in error.
    pub enum FormStatus {
        Draft => "draft",
        Signed => "signed",
        Voided => "voided",
    }
}

code_enum! {
    /// What an entry of the drug list is.
    pub enum DrugKind {
        Drug => "drug",
        /// Medical supplies that are used up (BMHP).
        Supply => "supply",
        /// Devices (alkes).
        Device => "device",
    }
}

code_enum! {
    /// Who may get a drug and how (golongan obat).
    pub enum DrugClass {
        /// Obat bebas.
        Otc => "otc",
        /// Obat bebas terbatas.
        LimitedOtc => "limited_otc",
        /// Obat keras.
        Prescription => "prescription",
        Psychotropic => "psychotropic",
        Narcotic => "narcotic",
        Precursor => "precursor",
        /// Obat tradisional, herbal.
        Traditional => "traditional",
    }
}

code_enum! {
    pub enum DrugForm {
        Tablet => "tablet",
        Capsule => "capsule",
        Syrup => "syrup",
        Suspension => "suspension",
        Injection => "injection",
        Infusion => "infusion",
        Cream => "cream",
        Ointment => "ointment",
        Drops => "drops",
        Inhaler => "inhaler",
        Suppository => "suppository",
        Powder => "powder",
        Other => "other",
    }
}

code_enum! {
    pub enum Route {
        Oral => "oral",
        Topical => "topical",
        Inhalation => "inhalation",
        Ophthalmic => "ophthalmic",
        Otic => "otic",
        Nasal => "nasal",
        Rectal => "rectal",
        Vaginal => "vaginal",
        Injection => "injection",
        Other => "other",
    }
}

code_enum! {
    /// Where a prescription stands between the doctor and the pharmacy.
    pub enum PrescriptionStatus {
        /// Still being written during the examination.
        Draft => "draft",
        /// Sent to the pharmacy when the examination was signed.
        Submitted => "submitted",
        /// Checked by the pharmacist (telaah resep).
        Reviewed => "reviewed",
        /// Handed to the patient.
        Dispensed => "dispensed",
        Cancelled => "cancelled",
    }
}

code_enum! {
    /// Who took the drugs at the pharmacy counter.
    pub enum ReceiverRelation {
        Patient => "patient",
        Family => "family",
        Other => "other",
    }
}

/// How long the author of a signed entry may still correct it
/// (Permenkes 24/2022 article 30: corrections within 2 x 24 hours).
pub const CORRECTION_WINDOW_HOURS: i64 = 48;

/// Plausible ranges for vital signs. Values outside are typing mistakes,
/// not clinical findings, so they are refused.
pub struct VitalRange {
    pub field: &'static str,
    pub min: f64,
    pub max: f64,
}

pub const VITAL_RANGES: &[VitalRange] = &[
    VitalRange {
        field: "systolic",
        min: 30.0,
        max: 300.0,
    },
    VitalRange {
        field: "diastolic",
        min: 10.0,
        max: 200.0,
    },
    VitalRange {
        field: "pulse",
        min: 10.0,
        max: 300.0,
    },
    VitalRange {
        field: "respiratory_rate",
        min: 3.0,
        max: 80.0,
    },
    VitalRange {
        field: "temperature",
        min: 25.0,
        max: 45.0,
    },
    VitalRange {
        field: "oxygen_saturation",
        min: 30.0,
        max: 100.0,
    },
    VitalRange {
        field: "weight",
        min: 0.3,
        max: 400.0,
    },
    VitalRange {
        field: "height",
        min: 20.0,
        max: 260.0,
    },
    VitalRange {
        field: "pain_score",
        min: 0.0,
        max: 10.0,
    },
];

/// Checks one vital sign against its range.
pub fn check_vital(field: &'static str, value: Option<f64>) -> Result<(), DomainError> {
    let Some(v) = value else { return Ok(()) };
    let range = VITAL_RANGES.iter().find(|r| r.field == field);
    match range {
        Some(r) if v >= r.min && v <= r.max => Ok(()),
        _ => Err(DomainError::InvalidValue {
            field,
            code: "emr.vital_out_of_range",
        }),
    }
}

/// Body mass index from kilograms and centimetres, one decimal.
pub fn body_mass_index(weight_kg: f64, height_cm: f64) -> Option<f64> {
    if weight_kg <= 0.0 || height_cm <= 0.0 {
        return None;
    }
    let m = height_cm / 100.0;
    Some((weight_kg / (m * m) * 10.0).round() / 10.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vital_ranges() {
        assert!(check_vital("systolic", Some(130.0)).is_ok());
        assert!(check_vital("systolic", Some(1300.0)).is_err());
        assert!(check_vital("temperature", None).is_ok());
        assert!(check_vital("unknown", Some(1.0)).is_err());
    }

    #[test]
    fn bmi() {
        assert_eq!(body_mass_index(70.0, 170.0), Some(24.2));
        assert_eq!(body_mass_index(70.0, 0.0), None);
    }
}
