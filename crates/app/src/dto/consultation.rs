// SPDX-License-Identifier: AGPL-3.0-or-later
//! Consultations between staff, and scanned documents.

use rosela_domain::consultation::{
    ConsultationKind, ConsultationPurpose, ConsultationStatus, FileCategory,
};
use serde::{Deserialize, Serialize};
use time::{Date, OffsetDateTime};
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ConsultationQuery {
    pub from: Option<Date>,
    pub to: Option<Date>,
    pub status: Option<ConsultationStatus>,
    /// Only those put to the signed-in user.
    pub mine: Option<bool>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct Consultation {
    pub id: Uuid,
    pub visit_id: Uuid,
    pub patient_id: Uuid,
    pub mrn: String,
    pub patient_name: String,
    pub unit_name: String,
    pub kind: ConsultationKind,
    pub purpose: ConsultationPurpose,
    pub practitioner_id: Uuid,
    pub practitioner_name: String,
    pub urgent: bool,
    pub question: String,
    pub background: Option<String>,
    pub assessment: Option<String>,
    pub recommendation: Option<String>,
    pub status: ConsultationStatus,
    #[serde(with = "time::serde::rfc3339")]
    pub requested_at: OffsetDateTime,
    pub requested_by_name: String,
    pub answer: Option<String>,
    pub answer_diagnosis: Option<String>,
    #[serde(with = "time::serde::rfc3339::option")]
    pub answered_at: Option<OffsetDateTime>,
    pub answered_by_name: Option<String>,
    pub cancelled_reason: Option<String>,
    /// The signed-in user asked.
    pub is_mine: bool,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct ConsultationInput {
    pub kind: ConsultationKind,
    /// Needed between doctors.
    #[serde(default)]
    pub purpose: Option<ConsultationPurpose>,
    pub practitioner_id: Uuid,
    #[serde(default)]
    pub urgent: bool,
    /// The question; for a nurse, the situation.
    pub question: String,
    #[serde(default)]
    pub background: Option<String>,
    #[serde(default)]
    pub assessment: Option<String>,
    #[serde(default)]
    pub recommendation: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct ConsultationAnswer {
    pub answer: String,
    #[serde(default)]
    pub diagnosis: Option<String>,
}

/// A scanned document, without its content.
#[derive(Debug, Serialize, ToSchema)]
pub struct PatientFile {
    pub id: Uuid,
    pub patient_id: Uuid,
    pub visit_id: Option<Uuid>,
    pub category: FileCategory,
    pub title: String,
    pub media_type: String,
    pub size: i32,
    #[serde(with = "time::serde::rfc3339")]
    pub uploaded_at: OffsetDateTime,
    pub uploaded_by_name: String,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct PatientFileInput {
    #[serde(default)]
    pub visit_id: Option<Uuid>,
    pub category: FileCategory,
    pub title: String,
    /// The document in Base64: a PDF, JPEG, PNG or WebP of at most 10 MB.
    pub content: String,
}
