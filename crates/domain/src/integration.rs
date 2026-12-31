// SPDX-License-Identifier: AGPL-3.0-or-later
//! What Rosela sends to other systems, starting with SATUSEHAT.

use crate::code_enum;

code_enum! {
    pub enum SatusehatEnvironment {
        Development => "development",
        Staging => "staging",
        Production => "production",
    }
}

code_enum! {
    /// Where a visit stands with SATUSEHAT.
    pub enum SubmissionStatus {
        Queued => "queued",
        Sent => "sent",
        /// Waiting for a person (see the problem) or for the next attempt.
        Failed => "failed",
        /// SATUSEHAT cannot take this visit, for example a patient without NIK.
        Skipped => "skipped",
    }
}

code_enum! {
    /// Why a visit was not sent; the screen explains each one.
    pub enum SubmissionProblem {
        NotConfigured => "not_configured",
        PatientWithoutNik => "patient_without_nik",
        PatientNotFound => "patient_not_found",
        PractitionerMissing => "practitioner_missing",
        PractitionerNotFound => "practitioner_not_found",
        LocationMissing => "location_missing",
        Unauthorized => "unauthorized",
        Rejected => "rejected",
        Unreachable => "unreachable",
        /// A vaccine here has no code of theirs yet.
        CodeMissing => "code_missing",
        /// A JKN visit without a SEP: no card number to name.
        SepMissing => "sep_missing",
    }
}

code_enum! {
    /// BPJS gateway environment.
    pub enum BpjsEnvironment {
        Development => "development",
        Production => "production",
    }
}

code_enum! {
    /// What follows a visit to SATUSEHAT, each in a message of its own.
    pub enum ReportKind {
        Laboratory => "laboratory",
        Radiology => "radiology",
        Microbiology => "microbiology",
        Pathology => "pathology",
        Allergies => "allergies",
        /// The doctor's assessment with the prognosis.
        Impression => "impression",
        CarePlan => "care_plan",
        /// Who pays for the visit.
        Coverage => "coverage",
        /// The summary of the visit as a document.
        Summary => "summary",
        /// Medicines handed over for a prescription.
        Dispense => "dispense",
        Immunization => "immunization",
        Diets => "diets",
        /// The pharmacist's review of a prescription.
        Review => "review",
        /// Medicines the patient takes: at home, or given during a stay.
        Statement => "statement",
    }
}

impl ReportKind {
    /// The FHIR resource whose id is kept.
    pub fn resource(self) -> &'static str {
        match self {
            ReportKind::Laboratory
            | ReportKind::Radiology
            | ReportKind::Microbiology
            | ReportKind::Pathology => "DiagnosticReport",
            ReportKind::Allergies => "AllergyIntolerance",
            ReportKind::Impression => "ClinicalImpression",
            ReportKind::CarePlan => "CarePlan",
            ReportKind::Coverage => "Coverage",
            ReportKind::Summary => "Composition",
            ReportKind::Dispense => "MedicationDispense",
            ReportKind::Immunization => "Immunization",
            ReportKind::Diets => "NutritionOrder",
            ReportKind::Review => "QuestionnaireResponse",
            ReportKind::Statement => "MedicationStatement",
        }
    }
}

code_enum! {
    /// Names of this facility that SATUSEHAT has a code for.
    pub enum TermKind {
        Vaccine => "vaccine",
        Diet => "diet",
    }
}

/// A diet SATUSEHAT has a code for.
#[derive(Debug, PartialEq, Eq)]
pub struct DietTerm {
    pub system: &'static str,
    pub code: &'static str,
    /// The name in the code system.
    pub display: &'static str,
    /// The name people pick from.
    pub name: &'static str,
}

const CLINICAL_TERM: &str = "http://terminology.kemkes.go.id/CodeSystem/clinical-term";
const SNOMED: &str = "http://snomed.info/sct";

/// The diets of the SATUSEHAT nutrition terminology.
pub const DIET_TERMS: [DietTerm; 24] = [
    DietTerm {
        system: CLINICAL_TERM,
        code: "OV000370",
        display: "Diet Diabetes Melitus (DM)",
        name: "Diabetes melitus (DM)",
    },
    DietTerm {
        system: CLINICAL_TERM,
        code: "OV000371",
        display: "Diet Diabetes Melitus (DM) Rendah Garam (RG)",
        name: "Diabetes melitus rendah garam",
    },
    DietTerm {
        system: CLINICAL_TERM,
        code: "OV000377",
        display: "Diet Diabetes Melitus Rendah Protein (DMRP/protein 20 - 40 g)",
        name: "Diabetes melitus rendah protein (20 - 40 g)",
    },
    DietTerm {
        system: CLINICAL_TERM,
        code: "OV000378",
        display: "Diet Diabetes Melitus Rendah Protein (DMRP/protein 50 g)",
        name: "Diabetes melitus rendah protein (50 g)",
    },
    DietTerm {
        system: CLINICAL_TERM,
        code: "OV000379",
        display: "Diet Diabetes Melitus Rendah Protein (DMRP/protein 60 g)",
        name: "Diabetes melitus rendah protein (60 g)",
    },
    DietTerm {
        system: SNOMED,
        code: "386619000",
        display: "Low salt diet",
        name: "Rendah garam",
    },
    DietTerm {
        system: SNOMED,
        code: "1055207008",
        display: "Decreased fat and oil diet",
        name: "Rendah lemak",
    },
    DietTerm {
        system: SNOMED,
        code: "1055200005",
        display: "Increased protein and/or protein derivative diet",
        name: "Tinggi protein",
    },
    DietTerm {
        system: CLINICAL_TERM,
        code: "OV000374",
        display: "Diet Rendah Protein (RP/protein 20 - 40 g)",
        name: "Rendah protein (20 - 40 g)",
    },
    DietTerm {
        system: CLINICAL_TERM,
        code: "OV000375",
        display: "Diet Rendah Protein (RP/protein 50 g)",
        name: "Rendah protein (50 g)",
    },
    DietTerm {
        system: CLINICAL_TERM,
        code: "OV000376",
        display: "Diet Rendah Protein (RP/protein 60 g)",
        name: "Rendah protein (60 g)",
    },
    DietTerm {
        system: CLINICAL_TERM,
        code: "OV000372",
        display: "Diet Hati (DH)",
        name: "Hati",
    },
    DietTerm {
        system: CLINICAL_TERM,
        code: "OV000373",
        display: "Diet lambung (DL)",
        name: "Lambung",
    },
    DietTerm {
        system: CLINICAL_TERM,
        code: "OV000380",
        display: "Diet Jantung",
        name: "Jantung",
    },
    DietTerm {
        system: SNOMED,
        code: "437321000124104",
        display: "Decreased iodine diet",
        name: "Rendah iodium",
    },
    DietTerm {
        system: SNOMED,
        code: "278904002",
        display: "Hemodialysis diet",
        name: "Hemodialisis",
    },
    DietTerm {
        system: CLINICAL_TERM,
        code: "OV000382",
        display: "Diet Hemodialisis Diabetes Melitus",
        name: "Hemodialisis dengan diabetes melitus",
    },
    DietTerm {
        system: CLINICAL_TERM,
        code: "OV000383",
        display: "Diet Hemodialisis Rendah Garam",
        name: "Hemodialisis rendah garam",
    },
    DietTerm {
        system: SNOMED,
        code: "22745007",
        display: "Low purine diet",
        name: "Rendah purin",
    },
    DietTerm {
        system: SNOMED,
        code: "160675002",
        display: "Low residue diet",
        name: "Rendah sisa",
    },
    DietTerm {
        system: CLINICAL_TERM,
        code: "OV000385",
        display: "Diet Hiperemesis",
        name: "Hiperemesis",
    },
    DietTerm {
        system: CLINICAL_TERM,
        code: "OV000386",
        display: "Diet Preeklamsia",
        name: "Preeklamsia",
    },
    DietTerm {
        system: CLINICAL_TERM,
        code: "OV000387",
        display: "Diet Tes pemeriksaan",
        name: "Persiapan pemeriksaan",
    },
    DietTerm {
        system: SNOMED,
        code: "765021002",
        display: "Vegetarian diet",
        name: "Vegetarian",
    },
];

pub fn diet_term(code: &str) -> Option<&'static DietTerm> {
    DIET_TERMS.iter().find(|t| t.code == code)
}
