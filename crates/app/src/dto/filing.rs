// SPDX-License-Identifier: AGPL-3.0-or-later
//! Paper medical record folders.

use super::iso_date;
use rosela_domain::filing::{FolderMove, FolderState, FolderStatus, RetentionGroup};
use rosela_domain::visit::Payer;
use serde::{Deserialize, Serialize};
use time::{Date, OffsetDateTime};
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

#[derive(Debug, Serialize, ToSchema)]
pub struct RecordFolder {
    pub patient_id: Uuid,
    pub mrn: String,
    pub full_name: String,
    #[schema(value_type = String, format = Date)]
    #[serde(with = "iso_date")]
    pub birth_date: Date,
    /// None when the patient has no registered folder.
    pub status: Option<FolderStatus>,
    pub place: Option<String>,
    pub hold_reason: Option<String>,
    #[schema(value_type = String, format = Date)]
    #[serde(with = "iso_date")]
    pub last_visit: Date,
    /// Documents scanned into the electronic record.
    pub scans: i64,
    /// Where it went, while it is away for a visit.
    pub away_to: Option<String>,
    /// Who borrowed it.
    pub borrower: Option<String>,
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct RecordFolderQuery {
    /// Medical record number, name or place.
    pub q: Option<String>,
    #[param(inline)]
    pub group: Option<RetentionGroup>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct RecordFolderInput {
    /// On the active shelves, or taken off them. Active starts a new folder
    /// for a patient whose folder was destroyed.
    pub is_active: bool,
    #[serde(default)]
    pub place: Option<String>,
    /// Why the folder may not be destroyed.
    #[serde(default)]
    pub hold_reason: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct RegisterFolders {
    /// Patients registered up to this day.
    #[schema(value_type = String, format = Date)]
    #[serde(with = "iso_date")]
    pub until: Date,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct RetireFolders {
    pub patient_ids: Vec<Uuid>,
    /// Where they go; empty leaves the place as it is.
    #[serde(default)]
    pub place: Option<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct FoldersChanged {
    pub folders: u64,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct VisitFolder {
    pub visit_id: Uuid,
    pub patient_id: Uuid,
    pub mrn: String,
    pub full_name: String,
    pub unit: String,
    pub payer: Payer,
    #[serde(with = "time::serde::rfc3339")]
    pub registered_at: OffsetDateTime,
    pub is_inpatient: bool,
    pub folder_status: Option<FolderStatus>,
    pub place: Option<String>,
    #[serde(with = "time::serde::rfc3339::option")]
    pub sent_at: Option<OffsetDateTime>,
    #[serde(with = "time::serde::rfc3339::option")]
    pub received_at: Option<OffsetDateTime>,
    #[serde(with = "time::serde::rfc3339::option")]
    pub to_ward_at: Option<OffsetDateTime>,
    #[serde(with = "time::serde::rfc3339::option")]
    pub returned_at: Option<OffsetDateTime>,
    /// From registration until the folder left the record room.
    pub prepare_minutes: Option<i64>,
    pub last_move: Option<FolderMove>,
    #[serde(with = "time::serde::rfc3339::option")]
    pub last_at: Option<OffsetDateTime>,
    pub last_by: Option<String>,
    pub last_note: Option<String>,
    /// What can be recorded next.
    pub next: Vec<FolderMove>,
    pub borrower: Option<String>,
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct VisitFolderQuery {
    /// Without dates: today.
    #[serde(default, with = "iso_date::option")]
    #[param(value_type = Option<String>, format = Date)]
    pub from: Option<Date>,
    #[serde(default, with = "iso_date::option")]
    #[param(value_type = Option<String>, format = Date)]
    pub to: Option<Date>,
    pub unit_id: Option<Uuid>,
    /// Medical record number or name.
    pub q: Option<String>,
    #[param(inline)]
    pub state: Option<FolderState>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct FolderMoveInput {
    pub kind: FolderMove,
    #[serde(default)]
    pub note: Option<String>,
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct FilingPeriod {
    #[serde(default, with = "iso_date::option")]
    #[param(value_type = Option<String>, format = Date)]
    pub from: Option<Date>,
    #[serde(default, with = "iso_date::option")]
    #[param(value_type = Option<String>, format = Date)]
    pub to: Option<Date>,
}

/// What happened to the folders of a clinic's visits in a period. Times are
/// in minutes.
#[derive(Debug, Serialize, ToSchema)]
pub struct FolderSummary {
    pub unit: String,
    pub visits: i64,
    pub sent: i64,
    pub received: i64,
    pub to_ward: i64,
    pub returned: i64,
    pub missing: i64,
    /// Still away.
    pub out: i64,
    pub prepare_average: Option<f64>,
    pub prepare_median: Option<f64>,
    pub away_average: Option<f64>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct FolderLoan {
    pub id: Uuid,
    pub patient_id: Uuid,
    pub mrn: String,
    pub full_name: String,
    pub borrower: String,
    pub unit: Option<String>,
    pub purpose: String,
    #[serde(with = "time::serde::rfc3339")]
    pub lent_at: OffsetDateTime,
    pub lent_by: String,
    #[schema(value_type = String, format = Date)]
    #[serde(with = "iso_date")]
    pub due_on: Date,
    pub is_late: bool,
    #[serde(with = "time::serde::rfc3339::option")]
    pub returned_at: Option<OffsetDateTime>,
    pub returned_by: Option<String>,
    pub return_note: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct FolderLoanInput {
    pub patient_id: Uuid,
    pub borrower: String,
    #[serde(default)]
    pub unit_id: Option<Uuid>,
    pub purpose: String,
    #[schema(value_type = String, format = Date)]
    #[serde(with = "iso_date")]
    pub due_on: Date,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct FolderLoanReturn {
    #[serde(default)]
    pub note: Option<String>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, ToSchema)]
pub struct RetentionSetting {
    /// Years without a visit before a folder leaves the active shelves.
    pub active_years: i16,
    /// Years without a visit before a folder may be destroyed.
    pub keep_years: i16,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct FolderDisposal {
    pub id: Uuid,
    /// Of the minutes.
    pub number: String,
    #[schema(value_type = String, format = Date)]
    #[serde(with = "iso_date")]
    pub destroyed_on: Date,
    pub method: String,
    pub team: String,
    /// What was taken out of the folders and kept.
    pub kept: Option<String>,
    /// The rule at the time.
    pub keep_years: i16,
    pub recorded_by: String,
    pub folders: i64,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct FolderDisposalInput {
    pub number: String,
    #[schema(value_type = String, format = Date)]
    #[serde(with = "iso_date")]
    pub destroyed_on: Date,
    pub method: String,
    pub team: String,
    #[serde(default)]
    pub kept: Option<String>,
    pub patient_ids: Vec<Uuid>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct DisposedFolder {
    pub mrn: String,
    pub full_name: String,
    #[schema(value_type = String, format = Date)]
    #[serde(with = "iso_date")]
    pub last_visit: Date,
    pub place: Option<String>,
}

/// What the record of a visit holds. None where the part does not apply.
#[derive(Debug, Serialize, ToSchema)]
pub struct RecordCompleteness {
    pub visit_id: Uuid,
    pub mrn: String,
    pub full_name: String,
    pub unit: String,
    pub doctor: Option<String>,
    pub payer: Payer,
    #[serde(with = "time::serde::rfc3339")]
    pub registered_at: OffsetDateTime,
    pub triage: Option<bool>,
    pub note: bool,
    pub nursing: bool,
    pub medical: bool,
    pub diagnosis: bool,
    pub procedure: bool,
    pub discharge_summary: Option<bool>,
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct RecordCompletenessQuery {
    /// Without dates: today.
    #[serde(default, with = "iso_date::option")]
    #[param(value_type = Option<String>, format = Date)]
    pub from: Option<Date>,
    #[serde(default, with = "iso_date::option")]
    #[param(value_type = Option<String>, format = Date)]
    pub to: Option<Date>,
    pub unit_id: Option<Uuid>,
    #[param(inline)]
    pub payer: Option<Payer>,
    /// Only visits that lack a note, a nursing assessment or a diagnosis, a
    /// triage at the emergency department or a summary after admission.
    pub incomplete: Option<bool>,
}
