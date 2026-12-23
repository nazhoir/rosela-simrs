// SPDX-License-Identifier: AGPL-3.0-or-later
//! ICD-9-CM volume 3 procedure codes and a CSV importer, in the same format
//! as ICD-10 (`code,display`, header row required).

use crate::icd10::ImportError;
use std::io::Read;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Icd9cmEntry {
    pub code: String,
    pub display: String,
}

/// ICD-9-CM procedure codes have two digits, then optionally a dot and one
/// or two digits: 89, 89.0, 96.04.
pub fn is_valid_code(code: &str) -> bool {
    let (head, tail) = match code.split_once('.') {
        Some((h, t)) => (h, Some(t)),
        None => (code, None),
    };
    head.len() == 2
        && head.bytes().all(|b| b.is_ascii_digit())
        && tail.is_none_or(|t| (1..=2).contains(&t.len()) && t.bytes().all(|b| b.is_ascii_digit()))
}

pub fn normalize_code(code: &str) -> String {
    code.trim().replace(' ', "")
}

#[derive(serde::Deserialize)]
struct Row {
    code: String,
    display: String,
}

/// Parses an ICD-9-CM CSV file and stops at the first invalid row.
pub fn parse_csv(reader: impl Read) -> Result<Vec<Icd9cmEntry>, ImportError> {
    let mut rdr = csv::ReaderBuilder::new()
        .trim(csv::Trim::All)
        .from_reader(reader);
    let mut out = Vec::new();
    for (i, row) in rdr.deserialize::<Row>().enumerate() {
        let row = row?;
        let line = i + 2;
        let code = normalize_code(&row.code);
        if !is_valid_code(&code) {
            return Err(ImportError::InvalidCode { row: line, code });
        }
        if row.display.trim().is_empty() {
            return Err(ImportError::EmptyDisplay { row: line });
        }
        out.push(Icd9cmEntry {
            code,
            display: row.display.trim().to_owned(),
        });
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn code_shapes() {
        for ok in ["89", "89.0", "96.04", "99.29"] {
            assert!(is_valid_code(ok), "{ok}");
        }
        for bad in ["", "8", "890", "89.", "89.123", "A9.0", "I10"] {
            assert!(!is_valid_code(bad), "{bad}");
        }
    }

    #[test]
    fn parses_csv() {
        let rows =
            parse_csv("code,display\n 96.04 ,Insertion of endotracheal tube\n".as_bytes()).unwrap();
        assert_eq!(rows[0].code, "96.04");
    }
}
