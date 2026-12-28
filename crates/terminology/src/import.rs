// SPDX-License-Identifier: AGPL-3.0-or-later
//! The CSV importer the code systems share. Expected columns (header row
//! required): `code,display`. Extra columns are ignored.

use serde::Deserialize;
use std::io::Read;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum ImportError {
    #[error("CSV error: {0}")]
    Csv(#[from] csv::Error),
    #[error("row {row}: invalid ICD-10 code {code:?}")]
    InvalidCode { row: usize, code: String },
    #[error("row {row}: empty display text")]
    EmptyDisplay { row: usize },
}

#[derive(Deserialize)]
struct Row {
    code: String,
    display: String,
}

/// Reads all rows as `entry(code, display)`. Stops at the first invalid row
/// so that a bad file never half-imports.
pub(crate) fn parse_csv<T>(
    reader: impl Read,
    normalize: fn(&str) -> String,
    is_valid: fn(&str) -> bool,
    entry: fn(String, String) -> T,
) -> Result<Vec<T>, ImportError> {
    let mut rdr = csv::ReaderBuilder::new()
        .trim(csv::Trim::All)
        .from_reader(reader);
    let mut out = Vec::new();
    for (i, row) in rdr.deserialize::<Row>().enumerate() {
        let row = row?;
        let line = i + 2;
        let code = normalize(&row.code);
        if !is_valid(&code) {
            return Err(ImportError::InvalidCode { row: line, code });
        }
        if row.display.trim().is_empty() {
            return Err(ImportError::EmptyDisplay { row: line });
        }
        out.push(entry(code, row.display.trim().to_owned()));
    }
    Ok(out)
}
