// SPDX-License-Identifier: AGPL-3.0-or-later
//! Facilities (fasilitas pelayanan kesehatan) and their units.

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

/// Kind of health facility. Hospital classes follow the A to D grading.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum FacilityKind {
    Clinic,
    HospitalA,
    HospitalB,
    HospitalC,
    HospitalD,
    Other,
}

impl FacilityKind {
    pub fn as_str(self) -> &'static str {
        match self {
            FacilityKind::Clinic => "clinic",
            FacilityKind::HospitalA => "hospital_a",
            FacilityKind::HospitalB => "hospital_b",
            FacilityKind::HospitalC => "hospital_c",
            FacilityKind::HospitalD => "hospital_d",
            FacilityKind::Other => "other",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        Some(match value {
            "clinic" => FacilityKind::Clinic,
            "hospital_a" => FacilityKind::HospitalA,
            "hospital_b" => FacilityKind::HospitalB,
            "hospital_c" => FacilityKind::HospitalC,
            "hospital_d" => FacilityKind::HospitalD,
            "other" => FacilityKind::Other,
            _ => return None,
        })
    }
}

/// Kind of service unit inside a facility.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum UnitKind {
    Registration,
    Outpatient,
    Inpatient,
    Emergency,
    Pharmacy,
    Laboratory,
    Radiology,
    Cashier,
    Administration,
    Other,
}

impl UnitKind {
    pub fn as_str(self) -> &'static str {
        match self {
            UnitKind::Registration => "registration",
            UnitKind::Outpatient => "outpatient",
            UnitKind::Inpatient => "inpatient",
            UnitKind::Emergency => "emergency",
            UnitKind::Pharmacy => "pharmacy",
            UnitKind::Laboratory => "laboratory",
            UnitKind::Radiology => "radiology",
            UnitKind::Cashier => "cashier",
            UnitKind::Administration => "administration",
            UnitKind::Other => "other",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        Some(match value {
            "registration" => UnitKind::Registration,
            "outpatient" => UnitKind::Outpatient,
            "inpatient" => UnitKind::Inpatient,
            "emergency" => UnitKind::Emergency,
            "pharmacy" => UnitKind::Pharmacy,
            "laboratory" => UnitKind::Laboratory,
            "radiology" => UnitKind::Radiology,
            "cashier" => UnitKind::Cashier,
            "administration" => UnitKind::Administration,
            "other" => UnitKind::Other,
            _ => return None,
        })
    }
}

crate::code_enum! {
    /// Services with a responsible doctor whose name is on their reports.
    pub enum SupportService {
        Laboratory => "laboratory",
        /// Anatomical pathology.
        Pathology => "pathology",
        Microbiology => "microbiology",
        Radiology => "radiology",
        Dialysis => "dialysis",
        BloodBank => "blood_bank",
    }
}

crate::code_enum! {
    /// Clinical role of an employee who serves patients, if any.
    pub enum PractitionerKind {
        Doctor => "doctor",
        Specialist => "specialist",
        Dentist => "dentist",
        Nurse => "nurse",
        Midwife => "midwife",
        Pharmacist => "pharmacist",
        Other => "other",
    }
}

/// A short code used by people and reports (for example `POLI-UMUM`).
/// Upper-case letters, digits and dashes, 2 to 32 characters.
pub fn validate_code(field: &'static str, value: &str) -> Result<(), crate::DomainError> {
    let ok = (2..=32).contains(&value.len())
        && value
            .bytes()
            .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'-')
        && !value.starts_with('-')
        && !value.ends_with('-');
    if ok {
        Ok(())
    } else {
        Err(crate::DomainError::InvalidValue {
            field,
            code: "common.code_invalid",
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kinds_round_trip() {
        for kind in [
            FacilityKind::Clinic,
            FacilityKind::HospitalA,
            FacilityKind::Other,
        ] {
            assert_eq!(FacilityKind::parse(kind.as_str()), Some(kind));
        }
        for kind in [UnitKind::Outpatient, UnitKind::Cashier] {
            assert_eq!(UnitKind::parse(kind.as_str()), Some(kind));
        }
    }

    #[test]
    fn codes() {
        assert!(validate_code("code", "POLI-UMUM").is_ok());
        assert!(validate_code("code", "poli").is_err());
        assert!(validate_code("code", "-X").is_err());
        assert!(validate_code("code", "A").is_err());
    }
}

crate::code_enum! {
    /// The facility's clock: it decides which day a visit belongs to and
    /// which weekday's practice schedules apply.
    pub enum FacilityTimeZone {
        /// Western Indonesia (WIB).
        Wib => "Asia/Jakarta",
        /// Central Indonesia (WITA).
        Wita => "Asia/Makassar",
        /// Eastern Indonesia (WIT).
        Wit => "Asia/Jayapura",
    }
}

impl FacilityTimeZone {
    /// The stored zone; `Asia/Pontianak` is WIB as well.
    pub fn from_db(zone: &str) -> Self {
        match zone {
            "Asia/Makassar" => FacilityTimeZone::Wita,
            "Asia/Jayapura" => FacilityTimeZone::Wit,
            _ => FacilityTimeZone::Wib,
        }
    }
}
