// SPDX-License-Identifier: AGPL-3.0-or-later
//! BPJS Kesehatan (JKN): card numbers, BPJS codes and what a SEP rests on.

use crate::DomainError;
use crate::code_enum;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

code_enum! {
    /// What a visit's SEP rests on.
    pub enum SepBasis {
        /// A referral from primary care (FKTP).
        PrimaryReferral => "primary_referral",
        /// A referral from another hospital (FKRTL).
        HospitalReferral => "hospital_referral",
        /// A control letter (surat kontrol) from an earlier visit here.
        Control => "control",
        /// An emergency, which needs no referral.
        Emergency => "emergency",
        /// An inpatient admission, on the order letter (SPRI) and referred
        /// from the SEP of the visit the patient came from.
        Admission => "admission",
    }
}

code_enum! {
    pub enum SepService {
        Outpatient => "outpatient",
        Emergency => "emergency",
        Inpatient => "inpatient",
    }
}

impl SepService {
    /// `jnsPelayanan` of VClaim: 1 inpatient, 2 outpatient (emergency
    /// included).
    pub fn vclaim_code(self) -> &'static str {
        match self {
            SepService::Inpatient => "1",
            _ => "2",
        }
    }
}

impl SepBasis {
    /// `asalRujukan` of VClaim: 1 primary care, 2 hospital.
    pub fn referral_level(self) -> &'static str {
        match self {
            SepBasis::PrimaryReferral => "1",
            _ => "2",
        }
    }
}

code_enum! {
    /// What BPJS issues for a visit besides the SEP and the control letter.
    pub enum LetterKind {
        /// Surat perintah rawat inap (SPRI).
        AdmissionOrder => "admission_order",
        /// To another facility.
        Referral => "referral",
        /// Dialysis, thalassaemia, haemophilia and other care for which a
        /// primary care referral lasts longer.
        SpecialReferral => "special_referral",
        /// Program rujuk balik: chronic medicines from primary care.
        BackReferral => "back_referral",
    }
}

code_enum! {
    /// `tipeRujukan` of VClaim.
    pub enum ReferralExtent {
        Full => "full",
        Partial => "partial",
        /// Back to primary care.
        Return => "return",
    }
}

impl ReferralExtent {
    pub fn vclaim_code(self) -> &'static str {
        match self {
            ReferralExtent::Full => "0",
            ReferralExtent::Partial => "1",
            ReferralExtent::Return => "2",
        }
    }
}

code_enum! {
    /// Gateways beside VClaim, the online queue and Aplicares.
    pub enum BpjsService {
        /// The participant's care history.
        Icare => "icare",
        /// Primary care facilities.
        Pcare => "pcare",
        /// The online queue of primary care facilities.
        PrimaryQueue => "primary_queue",
        /// Apotek Online.
        Pharmacy => "pharmacy",
        /// The medical record of a claim (e-RM of Smart Klaim).
        MedicalRecord => "medical_record",
    }
}

code_enum! {
    /// What a SNOMED CT term is given to.
    pub enum SnomedKind {
        /// ICD-10.
        Diagnosis => "diagnosis",
        /// ICD-9-CM.
        Procedure => "procedure",
    }
}

code_enum! {
    /// Something sent to a BPJS service after the visit it belongs to.
    pub enum SentState {
        Sent => "sent",
        /// BPJS said no; its words are kept.
        Refused => "refused",
        /// It has no code there.
        Unmapped => "unmapped",
    }
}

/// One medicine of the back-referral programme.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct BackReferralDrug {
    pub code: String,
    pub name: String,
    /// Times a day and how many each time.
    pub times: i32,
    pub each: i32,
    pub quantity: i32,
}

/// What a letter says, by kind.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[schema(as = BpjsLetterContent)]
pub enum LetterContent {
    AdmissionOrder {
        poli_code: String,
        doctor_name: String,
    },
    Referral {
        to_code: String,
        to_name: String,
        extent: ReferralExtent,
        diagnosis_code: String,
        #[serde(default)]
        poli_code: Option<String>,
        #[serde(default)]
        note: Option<String>,
    },
    SpecialReferral {
        /// The primary care referral it extends.
        referral_number: String,
        /// The first is the primary diagnosis.
        diagnoses: Vec<String>,
        procedures: Vec<String>,
        /// The id BPJS deletes it by.
        #[serde(default)]
        reference: Option<String>,
    },
    BackReferral {
        programme_code: String,
        programme_name: String,
        drugs: Vec<BackReferralDrug>,
        #[serde(default)]
        note: Option<String>,
        #[serde(default)]
        advice: Option<String>,
    },
}

/// A BPJS card number: 13 digits.
pub fn check_card(value: &str) -> Result<String, DomainError> {
    let v = value.trim();
    if v.len() == 13 && v.bytes().all(|b| b.is_ascii_digit()) {
        Ok(v.to_owned())
    } else {
        Err(DomainError::InvalidValue {
            field: "card_number",
            code: "bpjs.card_invalid",
        })
    }
}

/// A BPJS polyclinic code: 2 to 10 capital letters or digits.
pub fn check_poli_code(value: &str) -> Result<String, DomainError> {
    let v = value.trim().to_ascii_uppercase();
    if (2..=10).contains(&v.len()) && v.bytes().all(|b| b.is_ascii_alphanumeric()) {
        Ok(v)
    } else {
        Err(DomainError::InvalidValue {
            field: "poli_code",
            code: "bpjs.poli_code_invalid",
        })
    }
}

/// A BPJS doctor code (kode DPJP): digits only.
pub fn check_dpjp_code(value: &str) -> Result<String, DomainError> {
    let v = value.trim();
    if (1..=12).contains(&v.len()) && v.bytes().all(|b| b.is_ascii_digit()) {
        Ok(v.to_owned())
    } else {
        Err(DomainError::InvalidValue {
            field: "dpjp_code",
            code: "bpjs.dpjp_code_invalid",
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes() {
        assert_eq!(check_card(" 0001234567890 ").unwrap(), "0001234567890");
        assert!(check_card("000123456789").is_err());
        assert!(check_card("00012345678ab").is_err());
        assert_eq!(check_poli_code("int").unwrap(), "INT");
        assert!(check_poli_code("I").is_err());
        assert!(check_dpjp_code("12345").is_ok());
        assert!(check_dpjp_code("12a").is_err());
        assert_eq!(SepBasis::PrimaryReferral.referral_level(), "1");
        assert_eq!(SepBasis::HospitalReferral.referral_level(), "2");
    }
}
