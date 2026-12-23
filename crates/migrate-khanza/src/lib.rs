// SPDX-License-Identifier: AGPL-3.0-or-later
//! Data import from a hospital's existing SIMRS-Khanza database (phase 2).
//!
//! The importer reads the hospital's own data through a read-only MySQL
//! account. No SIMRS-Khanza code, SQL dump or report template is copied into
//! this repository: its licence does not allow that. Mappings are written
//! from scratch against a self-made sample database.

use serde::Serialize;

/// Import stages, run in this order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Stage {
    Master,
    Patients,
    Encounters,
    MedicalRecords,
    Finance,
    SatusehatMapping,
}

pub const STAGES: [Stage; 6] = [
    Stage::Master,
    Stage::Patients,
    Stage::Encounters,
    Stage::MedicalRecords,
    Stage::Finance,
    Stage::SatusehatMapping,
];

/// One rejected source row, exportable to CSV for the medical records team.
#[derive(Debug, Clone, Serialize)]
pub struct RejectedRow {
    pub stage: Stage,
    pub source_table: String,
    pub source_key: String,
    pub reason: String,
}

#[derive(Debug, Default, Serialize)]
pub struct ImportReport {
    pub dry_run: bool,
    pub read: u64,
    pub written: u64,
    pub rejected: Vec<RejectedRow>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stages_are_ordered() {
        assert_eq!(STAGES.first(), Some(&Stage::Master));
        assert_eq!(STAGES.last(), Some(&Stage::SatusehatMapping));
    }
}
