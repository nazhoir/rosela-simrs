// SPDX-License-Identifier: AGPL-3.0-or-later
//! Patient identity as Permenkes 24/2022 article 14 asks for it, and the
//! medical record number (nomor rekam medis).

use crate::DomainError;
use crate::code_enum;

code_enum! {
    pub enum Sex {
        Male => "male",
        Female => "female",
        /// Not determined yet (for example ambiguous genitalia at birth).
        Unknown => "unknown",
    }
}

code_enum! {
    pub enum Religion {
        Islam => "islam",
        Protestant => "protestant",
        Catholic => "catholic",
        Hindu => "hindu",
        Buddhist => "buddhist",
        Confucian => "confucian",
        /// Kepercayaan terhadap Tuhan Yang Maha Esa, or another belief.
        Other => "other",
    }
}

code_enum! {
    pub enum Education {
        None => "none",
        Primary => "primary",
        JuniorHigh => "junior_high",
        SeniorHigh => "senior_high",
        Diploma => "diploma",
        Bachelor => "bachelor",
        Master => "master",
        Doctorate => "doctorate",
    }
}

code_enum! {
    pub enum MaritalStatus {
        Single => "single",
        Married => "married",
        Divorced => "divorced",
        Widowed => "widowed",
    }
}

code_enum! {
    pub enum Disability {
        Physical => "physical",
        Vision => "vision",
        Hearing => "hearing",
        Speech => "speech",
        Intellectual => "intellectual",
        Mental => "mental",
    }
}

code_enum! {
    /// The armed forces and the police, whose members some facilities serve
    /// and report apart.
    pub enum Force {
        Army => "army",
        Navy => "navy",
        AirForce => "air_force",
        Police => "police",
    }
}

code_enum! {
    /// What ties a patient to a force.
    pub enum ForceStatus {
        Active => "active",
        Retired => "retired",
        CivilServant => "civil_servant",
        Family => "family",
    }
}

code_enum! {
    /// Why a patient has no NIK on record.
    pub enum NikAbsentReason {
        Newborn => "newborn",
        ForeignNational => "foreign_national",
        /// The patient cannot be identified yet (unconscious, no papers).
        Unidentified => "unidentified",
        /// Imported from an old system that held no valid NIK; to be
        /// completed at the next visit.
        NotRecorded => "not_recorded",
    }
}

/// Medical record numbers have eight digits written in pairs: 00-12-48-35.
pub const MRN_MAX: i64 = 99_999_999;

/// Formats the n-th medical record number of a facility.
pub fn format_mrn(n: i64) -> Result<String, DomainError> {
    if !(1..=MRN_MAX).contains(&n) {
        return Err(DomainError::InvalidValue {
            field: "mrn",
            code: "patient.mrn_exhausted",
        });
    }
    let d = format!("{n:08}");
    Ok(format!(
        "{}-{}-{}-{}",
        &d[0..2],
        &d[2..4],
        &d[4..6],
        &d[6..8]
    ))
}

/// Accepts "00124835", "00-12-48-35" or "12-48-35" style input from a search
/// box or kiosk and returns the canonical form, or None when it is not a
/// medical record number.
pub fn normalize_mrn(input: &str) -> Option<String> {
    let digits: String = input
        .chars()
        .filter(|c| !matches!(c, '-' | ' ' | '.'))
        .collect();
    if digits.is_empty() || digits.len() > 8 || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let n: i64 = digits.parse().ok()?;
    format_mrn(n).ok()
}

/// A phone number as digits with an optional leading plus, 8 to 15 digits.
pub fn normalize_phone(input: &str) -> Result<String, DomainError> {
    let trimmed = input.trim();
    let plus = trimmed.starts_with('+');
    let digits: String = trimmed.chars().filter(char::is_ascii_digit).collect();
    let only_allowed = trimmed
        .chars()
        .all(|c| c.is_ascii_digit() || matches!(c, '+' | '-' | ' ' | '(' | ')'));
    if !only_allowed || !(8..=15).contains(&digits.len()) {
        return Err(DomainError::InvalidValue {
            field: "phone",
            code: "patient.phone_invalid",
        });
    }
    Ok(if plus { format!("+{digits}") } else { digits })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mrn_format_and_normalise() {
        assert_eq!(format_mrn(1).unwrap(), "00-00-00-01");
        assert_eq!(format_mrn(124_835).unwrap(), "00-12-48-35");
        assert!(format_mrn(0).is_err());
        assert!(format_mrn(MRN_MAX + 1).is_err());
        assert_eq!(normalize_mrn("124835").as_deref(), Some("00-12-48-35"));
        assert_eq!(normalize_mrn("00-12-48-35").as_deref(), Some("00-12-48-35"));
        assert_eq!(normalize_mrn("Siti"), None);
        assert_eq!(normalize_mrn("123456789"), None);
    }

    #[test]
    fn phone_numbers() {
        assert_eq!(normalize_phone("0812-3456-7890").unwrap(), "081234567890");
        assert_eq!(
            normalize_phone("+62 812 3456 7890").unwrap(),
            "+6281234567890"
        );
        assert!(normalize_phone("12345").is_err());
        assert!(normalize_phone("0812abc4567").is_err());
    }

    #[test]
    fn codes_round_trip() {
        for r in Religion::ALL {
            assert_eq!(Religion::parse(r.as_str()), Some(*r));
        }
        assert_eq!(Education::parse("junior_high"), Some(Education::JuniorHigh));
    }
}
