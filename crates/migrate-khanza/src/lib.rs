// SPDX-License-Identifier: AGPL-3.0-or-later
//! Importing a facility's data from its SIMRS-Khanza database
//! (`roselactl import-khanza`).
//!
//! The importer reads the old database through a read-only transaction
//! (use an account with SELECT rights only) and writes into one Rosela
//! facility. It runs in stages, each of which can be run again: every
//! imported row is remembered by its old key (`integration.import_key`),
//! so a second run adds only what is new. A dry run does all the work in a
//! transaction that is rolled back, and reports what would be imported and
//! what would be refused, row by row, for the medical records team.
//!
//! The table layout read is the one commonly found in SIMRS-Khanza
//! databases; the tests use a small sample database written for this
//! project (`sample/khanza-sample.sql`) with made-up data. Run a dry run on
//! a copy of the real database first: [`source::connect`] refuses a
//! database that lacks a table or column the importer reads.

mod covid;
pub mod map;
pub mod source;
mod target;

use serde::Serialize;
use sqlx::PgPool;
use uuid::Uuid;

/// Import stages, run in this order; each needs the ones before it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Stage {
    /// Polyclinics, doctors and the drug list.
    Master,
    Patients,
    /// Outpatient visits.
    Encounters,
    /// Diagnoses, vital signs, examination notes (as signed CPPT) and
    /// allergies.
    MedicalRecords,
    /// Covid-19 screenings, cases, care and certificates.
    Covid19,
}

pub const STAGES: [Stage; 5] = [
    Stage::Master,
    Stage::Patients,
    Stage::Encounters,
    Stage::MedicalRecords,
    Stage::Covid19,
];

impl Stage {
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "master" => Some(Stage::Master),
            "patients" => Some(Stage::Patients),
            "encounters" => Some(Stage::Encounters),
            "medical_records" | "medical-records" => Some(Stage::MedicalRecords),
            "covid19" | "covid-19" => Some(Stage::Covid19),
            _ => None,
        }
    }
}

/// One refused source row, exported to CSV for the medical records team.
#[derive(Debug, Clone, Serialize)]
pub struct RejectedRow {
    pub stage: Stage,
    pub source_table: String,
    pub source_key: String,
    pub reason: String,
}

/// What one kind of row came to.
#[derive(Debug, Clone, Serialize)]
pub struct Count {
    pub entity: &'static str,
    pub read: u64,
    pub written: u64,
    /// Imported by an earlier run.
    pub already: u64,
    pub rejected: u64,
}

#[derive(Debug, Default, Serialize)]
pub struct ImportReport {
    pub dry_run: bool,
    pub counts: Vec<Count>,
    pub rejected: Vec<RejectedRow>,
    /// Things worth knowing that are not errors, such as visits of other
    /// insurers that were imported as self-pay.
    pub notes: Vec<String>,
}

impl ImportReport {
    pub(crate) fn count(&mut self, entity: &'static str) -> &mut Count {
        if let Some(i) = self.counts.iter().position(|c| c.entity == entity) {
            return &mut self.counts[i];
        }
        self.counts.push(Count {
            entity,
            read: 0,
            written: 0,
            already: 0,
            rejected: 0,
        });
        let last = self.counts.len() - 1;
        &mut self.counts[last]
    }

    pub(crate) fn reject(
        &mut self,
        stage: Stage,
        entity: &'static str,
        table: &str,
        key: &str,
        reason: impl Into<String>,
    ) {
        self.count(entity).rejected += 1;
        self.rejected.push(RejectedRow {
            stage,
            source_table: table.into(),
            source_key: key.into(),
            reason: reason.into(),
        });
    }

    /// The refused rows as CSV.
    pub fn rejects_csv(&self) -> Result<String, csv::Error> {
        let mut w = csv::Writer::from_writer(Vec::new());
        for r in &self.rejected {
            w.serialize(r)?;
        }
        let bytes = w.into_inner().map_err(|e| e.into_error())?;
        Ok(String::from_utf8_lossy(&bytes).into_owned())
    }
}

#[derive(Debug, Clone)]
pub struct Options {
    pub facility_id: Uuid,
    /// False for a dry run: nothing is kept.
    pub apply: bool,
    pub stages: Vec<Stage>,
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("source database: {0}")]
    Source(sqlx::Error),
    #[error("Rosela database: {0}")]
    Target(sqlx::Error),
    #[error("{0}")]
    Setup(String),
}

/// Runs the chosen stages from `source` into the facility.
pub async fn run(
    source: &sqlx::MySqlPool,
    rosela: &PgPool,
    opts: &Options,
) -> Result<ImportReport, Error> {
    let mut src = source::read_only(source).await.map_err(Error::Source)?;
    target::Importer::new(rosela, opts)
        .await?
        .run(&mut src)
        .await
}
