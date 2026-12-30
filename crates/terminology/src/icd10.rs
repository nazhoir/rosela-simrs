// SPDX-License-Identifier: AGPL-3.0-or-later
//! ICD-10 codes and a CSV importer.
//!
//! Expected CSV columns (header row required): `code,display`. Extra
//! columns are ignored. Codes are normalised to upper case without spaces.

use crate::import::{self, ImportError};
use std::io::Read;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Icd10Entry {
    pub code: String,
    pub display: String,
}

/// Checks the shape of an ICD-10 code: a letter, two digits, and an
/// optional dot followed by one to four characters (A00, A01.0, S72.001).
pub fn is_valid_code(code: &str) -> bool {
    let bytes = code.as_bytes();
    if bytes.len() < 3 || !bytes[0].is_ascii_uppercase() {
        return false;
    }
    if !bytes[1].is_ascii_digit() || !(bytes[2].is_ascii_digit() || bytes[2].is_ascii_uppercase()) {
        return false;
    }
    match &code[3..] {
        "" => true,
        rest => {
            let Some(tail) = rest.strip_prefix('.') else {
                return false;
            };
            (1..=4).contains(&tail.len())
                && tail
                    .bytes()
                    .all(|b| b.is_ascii_digit() || b.is_ascii_uppercase())
        }
    }
}

pub fn normalize_code(code: &str) -> String {
    code.trim().replace(' ', "").to_ascii_uppercase()
}

/// Parses an ICD-10 CSV file. Stops at the first invalid row so that a bad
/// file never half-imports.
pub fn parse_csv(reader: impl Read) -> Result<Vec<Icd10Entry>, ImportError> {
    import::parse_csv(reader, normalize_code, is_valid_code, |code, display| {
        Icd10Entry { code, display }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn code_shapes() {
        for ok in ["A00", "A01.0", "S72.001", "U07.1", "C4A"] {
            assert!(is_valid_code(ok), "{ok}");
        }
        for bad in ["", "A0", "100", "A00.", "A00.12345", "a00", "A00-1"] {
            assert!(!is_valid_code(bad), "{bad}");
        }
    }

    #[test]
    fn parses_csv() {
        let data = "code,display,extra\n a01.0 ,Typhoid fever,x\nJ06.9,Acute upper respiratory infection,\n";
        let rows = parse_csv(data.as_bytes()).unwrap();
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].code, "A01.0");
    }

    #[test]
    fn rejects_bad_row() {
        let data = "code,display\nXYZ,Bad\n";
        assert!(matches!(
            parse_csv(data.as_bytes()),
            Err(ImportError::InvalidCode { row: 2, .. })
        ));
    }
}
