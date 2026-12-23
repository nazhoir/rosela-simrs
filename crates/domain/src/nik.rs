// SPDX-License-Identifier: AGPL-3.0-or-later
//! Nomor Induk Kependudukan (NIK), the 16-digit Indonesian national ID number.

use crate::DomainError;
use std::fmt;

/// A syntactically valid NIK. The value is never logged in full.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct Nik(String);

impl Nik {
    pub fn parse(input: &str) -> Result<Self, DomainError> {
        let trimmed = input.trim();
        let invalid = DomainError::InvalidValue {
            field: "nik",
            code: "patient.nik_invalid",
        };
        if trimmed.len() != 16 || !trimmed.bytes().all(|b| b.is_ascii_digit()) {
            return Err(invalid);
        }
        // The first six digits are the region code; it can never be all zeros.
        if trimmed[..6].bytes().all(|b| b == b'0') {
            return Err(invalid);
        }
        Ok(Self(trimmed.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for Nik {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // Mask everything except the last four digits.
        write!(f, "Nik(************{})", &self.0[12..])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_sixteen_digits() {
        assert!(Nik::parse("3201011234560001").is_ok());
    }

    #[test]
    fn rejects_bad_input() {
        for bad in [
            "",
            "123",
            "320101123456000A",
            "0000001234560001",
            "32010112345600011",
        ] {
            assert!(Nik::parse(bad).is_err(), "{bad} should be rejected");
        }
    }

    #[test]
    fn debug_masks_value() {
        let nik = Nik::parse("3201011234560001").unwrap();
        assert_eq!(format!("{nik:?}"), "Nik(************0001)");
    }
}
