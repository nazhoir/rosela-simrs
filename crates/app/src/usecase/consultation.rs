// SPDX-License-Identifier: AGPL-3.0-or-later
//! Consultations between staff, and scanned documents of a patient.
//!
//! A doctor asks another for an opinion, or a nurse reports to a doctor. The
//! answer closes the consultation and is part of the record from then on.
//!
//! Documents are kept in the database, so a backup holds them and the rules
//! about facilities count for them too.

use super::{audit_for, clinical, lookup, validate};
use crate::dto::{
    Consultation, ConsultationAnswer, ConsultationInput, ConsultationQuery, PatientFile,
    PatientFileInput,
};
use crate::state::Tx;
use crate::{App, AppError, AppResult, RequestMeta};
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use rosela_auth::authz::Principal;
use rosela_db::repo::consultation::{
    self as repo, ConsultationFilter, ConsultationRow, FileRow, NewConsultation, NewFile,
};
use rosela_db::repo::{emr, patient, visit};
use rosela_domain::consultation::{
    ConsultationKind, ConsultationPurpose, ConsultationStatus, FileCategory, MAX_FILE_SIZE,
    media_type,
};
use rosela_domain::ids::FacilityId;
use rosela_domain::permission::codes;
use sha2::{Digest, Sha256};
use uuid::Uuid;

fn dto(k: ConsultationRow, viewer: Uuid) -> Consultation {
    Consultation {
        id: k.id,
        visit_id: k.visit_id,
        patient_id: k.patient_id,
        mrn: k.mrn,
        patient_name: k.patient_name,
        unit_name: k.unit_name,
        kind: ConsultationKind::parse(&k.kind).unwrap_or(ConsultationKind::Medical),
        purpose: ConsultationPurpose::parse(&k.purpose).unwrap_or(ConsultationPurpose::Opinion),
        practitioner_id: k.practitioner_id,
        practitioner_name: k.practitioner_name,
        urgent: k.urgent,
        question: k.question,
        background: k.background,
        assessment: k.assessment,
        recommendation: k.recommendation,
        status: ConsultationStatus::parse(&k.status).unwrap_or(ConsultationStatus::Requested),
        requested_at: k.requested_at,
        requested_by_name: k.requested_by_name,
        answer: k.answer,
        answer_diagnosis: k.answer_diagnosis,
        answered_at: k.answered_at,
        answered_by_name: k.answered_by_name,
        cancelled_reason: k.cancelled_reason,
        is_mine: k.requested_by == viewer,
    }
}

async fn one(tx: &mut Tx, facility: Uuid, id: Uuid) -> AppResult<ConsultationRow> {
    let filter = ConsultationFilter {
        id: Some(id),
        ..ConsultationFilter::default()
    };
    repo::consultations(tx, facility, &filter)
        .await?
        .pop()
        .ok_or(AppError::NotFound("emr.consultation_not_found"))
}

/// The consultations of a period; those still open are always among them.
pub async fn list(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    q: &ConsultationQuery,
) -> AppResult<Vec<Consultation>> {
    p.require(FacilityId(facility), codes::EMR_READ)?;
    let mut tx = app.facility_tx(facility).await?;
    let (from, to) =
        lookup::period(&mut tx, facility, q.from, q.to, "stats.range_reversed").await?;
    let filter = ConsultationFilter {
        from: Some(from),
        to: Some(to),
        status: q.status.map(ConsultationStatus::as_str),
        to_user: q.mine.unwrap_or(false).then_some(p.user_id.0),
        ..ConsultationFilter::default()
    };
    let rows = repo::consultations(&mut tx, facility, &filter).await?;
    let mut r = super::audit(
        meta,
        Some(p.user_id.0),
        Some(facility),
        "emr.consultation.list",
        "consultation",
    );
    r.details = serde_json::json!({ "rows": rows.len() });
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    tx.commit().await?;
    Ok(rows.into_iter().map(|k| dto(k, p.user_id.0)).collect())
}

pub async fn of_visit(
    app: &App,
    p: &Principal,
    facility: Uuid,
    visit_id: Uuid,
) -> AppResult<Vec<Consultation>> {
    p.require(FacilityId(facility), codes::EMR_READ)?;
    let mut tx = app.facility_tx(facility).await?;
    let filter = ConsultationFilter {
        visit_id: Some(visit_id),
        ..ConsultationFilter::default()
    };
    let rows = repo::consultations(&mut tx, facility, &filter).await?;
    Ok(rows.into_iter().map(|k| dto(k, p.user_id.0)).collect())
}

pub async fn request(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    visit_id: Uuid,
    input: &ConsultationInput,
) -> AppResult<Consultation> {
    p.require(FacilityId(facility), codes::CONSULTATION_REQUEST)?;
    let text = |field, v: &Option<String>| validate::optional(field, v.as_deref(), 4000);
    let question = validate::required("question", &input.question, 4000)?;
    let background = text("background", &input.background)?;
    let assessment = text("assessment", &input.assessment)?;
    let recommendation = text("recommendation", &input.recommendation)?;
    let purpose = match input.kind {
        ConsultationKind::Nursing => ConsultationPurpose::Report,
        ConsultationKind::Medical => input
            .purpose
            .filter(|x| *x != ConsultationPurpose::Report)
            .ok_or(AppError::invalid("purpose", "emr.consultation_purpose"))?,
    };
    let mut tx = app.facility_tx(facility).await?;
    clinical::visit_for_change(&mut tx, facility, visit_id).await?;
    lookup::check_doctor(
        &mut tx,
        facility,
        input.practitioner_id,
        "practitioner_id",
        "visit.practitioner_invalid",
    )
    .await?;
    let (name, _) = emr::author_of(&mut tx, facility, p.user_id.0).await?;
    let id = Uuid::now_v7();
    let new = NewConsultation {
        id,
        visit_id,
        kind: input.kind.as_str(),
        purpose: purpose.as_str(),
        practitioner_id: input.practitioner_id,
        urgent: input.urgent,
        question: &question,
        background: background.as_deref(),
        assessment: assessment.as_deref(),
        recommendation: recommendation.as_deref(),
    };
    repo::insert_consultation(&mut tx, facility, &new, p.user_id.0, &name).await?;
    let mut r = audit_for(
        meta,
        p,
        facility,
        "emr.consultation.request",
        "consultation",
        id,
    );
    r.details = serde_json::json!({ "visit_id": visit_id, "to": input.practitioner_id });
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    let saved = one(&mut tx, facility, id).await?;
    tx.commit().await?;
    Ok(dto(saved, p.user_id.0))
}

/// Answers a consultation. The doctor asked may be away, so any doctor may;
/// the answer carries the name of who gave it.
pub async fn answer(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
    input: &ConsultationAnswer,
) -> AppResult<Consultation> {
    p.require(FacilityId(facility), codes::CONSULTATION_ANSWER)?;
    let answer = validate::required("answer", &input.answer, 4000)?;
    let diagnosis = validate::optional("diagnosis", input.diagnosis.as_deref(), 500)?;
    let mut tx = app.facility_tx(facility).await?;
    let k = one(&mut tx, facility, id).await?;
    if k.requested_by == p.user_id.0 {
        return Err(AppError::Conflict("emr.consultation_own"));
    }
    let (name, _) = emr::author_of(&mut tx, facility, p.user_id.0).await?;
    let done = repo::answer_consultation(
        &mut tx,
        facility,
        id,
        &answer,
        diagnosis.as_deref(),
        p.user_id.0,
        &name,
    )
    .await?;
    if !done {
        return Err(AppError::Conflict("emr.consultation_closed"));
    }
    let r = audit_for(
        meta,
        p,
        facility,
        "emr.consultation.answer",
        "consultation",
        id,
    );
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    let saved = one(&mut tx, facility, id).await?;
    tx.commit().await?;
    Ok(dto(saved, p.user_id.0))
}

/// Takes back a consultation that is not answered yet; only who asked can.
pub async fn cancel(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
    reason: &str,
) -> AppResult<Consultation> {
    p.require(FacilityId(facility), codes::CONSULTATION_REQUEST)?;
    let reason = validate::required("reason", reason, 500)?;
    let mut tx = app.facility_tx(facility).await?;
    let k = one(&mut tx, facility, id).await?;
    if k.requested_by != p.user_id.0 {
        return Err(AppError::Conflict("emr.consultation_not_own"));
    }
    if !repo::cancel_consultation(&mut tx, facility, id, &reason).await? {
        return Err(AppError::Conflict("emr.consultation_closed"));
    }
    let r = audit_for(
        meta,
        p,
        facility,
        "emr.consultation.cancel",
        "consultation",
        id,
    );
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    let saved = one(&mut tx, facility, id).await?;
    tx.commit().await?;
    Ok(dto(saved, p.user_id.0))
}

// ----- scanned documents ----------------------------------------------------------

fn file_dto(f: FileRow) -> PatientFile {
    PatientFile {
        id: f.id,
        patient_id: f.patient_id,
        visit_id: f.visit_id,
        category: FileCategory::parse(&f.category).unwrap_or(FileCategory::Other),
        title: f.title,
        media_type: f.media_type,
        size: f.size,
        uploaded_at: f.uploaded_at,
        uploaded_by_name: f.uploaded_by_name,
    }
}

/// Whoever reads medical records sees every document. The front office, which
/// scans cards and letters, sees what it added itself: `Some` user.
fn only_own(p: &Principal, facility: Uuid) -> AppResult<Option<Uuid>> {
    if p.can(FacilityId(facility), codes::EMR_READ) {
        return Ok(None);
    }
    p.require(FacilityId(facility), codes::FILE_MANAGE)?;
    Ok(Some(p.user_id.0))
}

pub async fn files(
    app: &App,
    p: &Principal,
    facility: Uuid,
    patient_id: Uuid,
) -> AppResult<Vec<PatientFile>> {
    let own = only_own(p, facility)?;
    let mut tx = app.facility_tx(facility).await?;
    let rows = repo::files(&mut tx, facility, Some(patient_id), None, own).await?;
    Ok(rows.into_iter().map(file_dto).collect())
}

/// A scanned document as it was sent, checked and hashed.
pub(crate) struct Scan {
    pub content: Vec<u8>,
    pub media_type: &'static str,
    pub sha256: String,
}

/// Reads a document sent in Base64: a PDF or a picture, not too large.
pub(crate) fn scanned(base64: &str) -> AppResult<Scan> {
    let content = STANDARD
        .decode(base64.as_bytes())
        .map_err(|_| AppError::invalid("content", "emr.file_unreadable"))?;
    if content.len() > MAX_FILE_SIZE {
        return Err(AppError::invalid("content", "emr.file_too_large"));
    }
    let media_type = media_type(&content).ok_or(AppError::invalid("content", "emr.file_kind"))?;
    let sha256 = Sha256::digest(&content)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    Ok(Scan {
        content,
        media_type,
        sha256,
    })
}

pub async fn add_file(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    patient_id: Uuid,
    input: &PatientFileInput,
) -> AppResult<PatientFile> {
    p.require(FacilityId(facility), codes::FILE_MANAGE)?;
    let title = validate::required("title", &input.title, 200)?;
    let scan = scanned(&input.content)?;
    let mut tx = app.facility_tx(facility).await?;
    patient::get(&mut tx, facility, patient_id)
        .await?
        .ok_or(AppError::NotFound("patient.not_found"))?;
    if let Some(visit_id) = input.visit_id {
        visit::get(&mut tx, facility, visit_id)
            .await?
            .filter(|v| v.patient_id == patient_id)
            .ok_or(AppError::NotFound("visit.not_found"))?;
    }
    let id = Uuid::now_v7();
    let new = NewFile {
        id,
        patient_id,
        visit_id: input.visit_id,
        category: input.category.as_str(),
        title: &title,
        media_type: scan.media_type,
        sha256: &scan.sha256,
    };
    if !repo::insert_file(&mut tx, facility, &new, &scan.content, p.user_id.0).await? {
        return Err(AppError::Conflict("emr.file_exists"));
    }
    let mut r = audit_for(meta, p, facility, "emr.file.create", "file", id);
    r.details = serde_json::json!({ "patient_id": patient_id, "category": input.category });
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    let saved = one_file(&mut tx, facility, id, None).await?;
    tx.commit().await?;
    Ok(file_dto(saved))
}

async fn one_file(tx: &mut Tx, facility: Uuid, id: Uuid, own: Option<Uuid>) -> AppResult<FileRow> {
    repo::files(tx, facility, None, Some(id), own)
        .await?
        .pop()
        .ok_or(AppError::NotFound("emr.file_not_found"))
}

/// Opens a document: its media type and content. Recorded as a read.
pub async fn open_file(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
) -> AppResult<(String, Vec<u8>)> {
    let own = only_own(p, facility)?;
    let mut tx = app.facility_tx(facility).await?;
    let f = one_file(&mut tx, facility, id, own).await?;
    let content = repo::file_content(&mut tx, facility, id).await?;
    let mut r = audit_for(meta, p, facility, "emr.file.read", "file", id);
    r.details = serde_json::json!({ "patient_id": f.patient_id });
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    tx.commit().await?;
    Ok((f.media_type, content))
}

pub async fn remove_file(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
    reason: &str,
) -> AppResult<()> {
    p.require(FacilityId(facility), codes::FILE_MANAGE)?;
    let own = only_own(p, facility)?;
    let reason = validate::required("reason", reason, 500)?;
    let mut tx = app.facility_tx(facility).await?;
    let f = one_file(&mut tx, facility, id, own).await?;
    repo::remove_file(&mut tx, facility, id, &reason, p.user_id.0).await?;
    let mut r = audit_for(meta, p, facility, "emr.file.remove", "file", id);
    r.details = serde_json::json!({ "patient_id": f.patient_id, "title": f.title });
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    tx.commit().await?;
    Ok(())
}
