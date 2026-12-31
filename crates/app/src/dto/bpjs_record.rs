// SPDX-License-Identifier: AGPL-3.0-or-later
//! The medical record that goes with a BPJS claim, and SNOMED CT terms.

use super::iso_date;
use rosela_domain::bpjs::{SentState, SepService, SnomedKind};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use time::{Date, OffsetDateTime};
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

/// A visit with a guarantee letter and what became of its record at BPJS.
#[derive(Debug, Serialize, ToSchema)]
pub struct BpjsRecord {
    pub sep_id: Uuid,
    pub sep_number: String,
    #[schema(value_type = String, format = Date)]
    #[serde(with = "iso_date")]
    pub sep_date: Date,
    pub service: SepService,
    pub visit_id: Uuid,
    pub patient_name: String,
    pub mrn: String,
    /// The visit is over, so its record is complete.
    pub finished: bool,
    /// None while it was never sent.
    pub state: Option<SentState>,
    /// Why BPJS refused it.
    pub message: Option<String>,
    #[serde(with = "time::serde::rfc3339::option")]
    pub sent_at: Option<OffsetDateTime>,
    pub sent_by_name: Option<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct BpjsRecordSection {
    pub title: String,
    pub text: String,
}

/// How many of a kind of resource the record holds.
#[derive(Debug, Serialize, ToSchema)]
pub struct BpjsRecordPart {
    pub resource: String,
    pub count: u32,
}

/// What would be sent for a visit.
#[derive(Debug, Serialize, ToSchema)]
pub struct BpjsRecordPreview {
    pub record: BpjsRecord,
    pub sections: Vec<BpjsRecordSection>,
    pub parts: Vec<BpjsRecordPart>,
    /// Message codes of what the record still lacks. It can't be sent
    /// before there is a note and a diagnosis.
    pub missing: Vec<String>,
    /// The FHIR document itself.
    #[schema(value_type = Object)]
    pub document: Value,
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct SnomedQuery {
    #[param(inline)]
    pub kind: SnomedKind,
    /// Only codes without a term.
    #[serde(default)]
    pub without_term: bool,
}

/// A code in use here and its SNOMED CT term.
#[derive(Debug, Serialize, ToSchema)]
pub struct SnomedTerm {
    pub code: String,
    pub display: String,
    /// How often it was recorded in the last year.
    pub used: i64,
    pub snomed_code: Option<String>,
    pub snomed_name: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct SnomedTermInput {
    pub kind: SnomedKind,
    pub code: String,
    /// Left out to take the term away.
    #[serde(default)]
    pub snomed_code: Option<String>,
    #[serde(default)]
    pub snomed_name: Option<String>,
}
