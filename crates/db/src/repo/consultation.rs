// SPDX-License-Identifier: AGPL-3.0-or-later
//! Consultations between staff, and scanned documents of a patient.

use sqlx::PgConnection;
use time::{Date, OffsetDateTime};
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct ConsultationRow {
    pub id: Uuid,
    pub visit_id: Uuid,
    pub patient_id: Uuid,
    pub mrn: String,
    pub patient_name: String,
    pub unit_name: String,
    pub kind: String,
    pub purpose: String,
    pub practitioner_id: Uuid,
    pub practitioner_name: String,
    pub urgent: bool,
    pub question: String,
    pub background: Option<String>,
    pub assessment: Option<String>,
    pub recommendation: Option<String>,
    pub status: String,
    pub requested_at: OffsetDateTime,
    pub requested_by: Uuid,
    pub requested_by_name: String,
    pub answer: Option<String>,
    pub answer_diagnosis: Option<String>,
    pub answered_at: Option<OffsetDateTime>,
    pub answered_by_name: Option<String>,
    pub cancelled_reason: Option<String>,
}

#[derive(Debug, Default)]
pub struct ConsultationFilter<'a> {
    pub id: Option<Uuid>,
    pub visit_id: Option<Uuid>,
    pub from: Option<Date>,
    pub to: Option<Date>,
    pub status: Option<&'a str>,
    /// Those put to the employee this user is.
    pub to_user: Option<Uuid>,
}

/// Open ones first, the urgent at the top. A period leaves out no open one.
pub async fn consultations(
    c: &mut PgConnection,
    facility_id: Uuid,
    f: &ConsultationFilter<'_>,
) -> sqlx::Result<Vec<ConsultationRow>> {
    sqlx::query_as!(
        ConsultationRow,
        "SELECT k.id, k.visit_id, v.patient_id, p.mrn, p.full_name AS patient_name,
                u.name AS unit_name, k.kind, k.purpose, k.practitioner_id,
                e.full_name AS practitioner_name, k.urgent, k.question, k.background, k.assessment,
                k.recommendation, k.status, k.requested_at, k.requested_by, k.requested_by_name,
                k.answer, k.answer_diagnosis, k.answered_at, k.answered_by_name, k.cancelled_reason
         FROM emr.consultation k
         JOIN core.facility f ON f.id = k.facility_id
         JOIN visit.visit v ON v.id = k.visit_id
         JOIN core.unit u ON u.id = v.unit_id
         JOIN patient.patient p ON p.id = v.patient_id
         JOIN core.employee e ON e.id = k.practitioner_id
         WHERE k.facility_id = $1 AND ($2::uuid IS NULL OR k.id = $2)
           AND ($3::uuid IS NULL OR k.visit_id = $3)
           AND ($4::date IS NULL OR k.status = 'requested'
                OR (k.requested_at AT TIME ZONE f.time_zone)::date >= $4)
           AND ($5::date IS NULL OR (k.requested_at AT TIME ZONE f.time_zone)::date <= $5)
           AND ($6::text IS NULL OR k.status = $6)
           AND ($7::uuid IS NULL OR EXISTS (
                SELECT 1 FROM iam.user_employee ue
                WHERE ue.user_id = $7 AND ue.facility_id = k.facility_id
                  AND ue.employee_id = k.practitioner_id))
         ORDER BY (k.status = 'requested') DESC, (k.urgent AND k.status = 'requested') DESC,
                  k.requested_at DESC
         LIMIT 500",
        facility_id,
        f.id,
        f.visit_id,
        f.from,
        f.to,
        f.status,
        f.to_user
    )
    .fetch_all(c)
    .await
}

#[derive(Debug, Clone)]
pub struct NewConsultation<'a> {
    pub id: Uuid,
    pub visit_id: Uuid,
    pub kind: &'a str,
    pub purpose: &'a str,
    pub practitioner_id: Uuid,
    pub urgent: bool,
    pub question: &'a str,
    pub background: Option<&'a str>,
    pub assessment: Option<&'a str>,
    pub recommendation: Option<&'a str>,
}

pub async fn insert_consultation(
    c: &mut PgConnection,
    facility_id: Uuid,
    k: &NewConsultation<'_>,
    by: Uuid,
    by_name: &str,
) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO emr.consultation (id, facility_id, visit_id, kind, purpose, practitioner_id,
                urgent, question, background, assessment, recommendation, requested_by,
                requested_by_name)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13)",
        k.id,
        facility_id,
        k.visit_id,
        k.kind,
        k.purpose,
        k.practitioner_id,
        k.urgent,
        k.question,
        k.background,
        k.assessment,
        k.recommendation,
        by,
        by_name
    )
    .execute(c)
    .await?;
    Ok(())
}

/// False when it was answered or cancelled in the meantime.
pub async fn answer_consultation(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Uuid,
    answer: &str,
    diagnosis: Option<&str>,
    by: Uuid,
    by_name: &str,
) -> sqlx::Result<bool> {
    let n = sqlx::query!(
        "UPDATE emr.consultation SET status = 'answered', answer = $3, answer_diagnosis = $4,
                answered_at = now(), answered_by = $5, answered_by_name = $6
         WHERE facility_id = $1 AND id = $2 AND status = 'requested'",
        facility_id,
        id,
        answer,
        diagnosis,
        by,
        by_name
    )
    .execute(c)
    .await?
    .rows_affected();
    Ok(n == 1)
}

pub async fn cancel_consultation(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Uuid,
    reason: &str,
) -> sqlx::Result<bool> {
    let n = sqlx::query!(
        "UPDATE emr.consultation SET status = 'cancelled', cancelled_reason = $3
         WHERE facility_id = $1 AND id = $2 AND status = 'requested'",
        facility_id,
        id,
        reason
    )
    .execute(c)
    .await?
    .rows_affected();
    Ok(n == 1)
}

// ----- scanned documents ----------------------------------------------------------

#[derive(Debug, Clone)]
pub struct FileRow {
    pub id: Uuid,
    pub patient_id: Uuid,
    pub visit_id: Option<Uuid>,
    pub category: String,
    pub title: String,
    pub media_type: String,
    pub size: i32,
    pub uploaded_at: OffsetDateTime,
    pub uploaded_by: Uuid,
    pub uploaded_by_name: String,
}

/// The documents of a patient, or one of them; `by` keeps only what that
/// user added.
pub async fn files(
    c: &mut PgConnection,
    facility_id: Uuid,
    patient_id: Option<Uuid>,
    id: Option<Uuid>,
    by: Option<Uuid>,
) -> sqlx::Result<Vec<FileRow>> {
    sqlx::query_as!(
        FileRow,
        "SELECT f.id, f.patient_id, f.visit_id, f.category, f.title, f.media_type, f.size,
                f.uploaded_at, f.uploaded_by, u.display_name AS uploaded_by_name
         FROM emr.file f JOIN iam.user_account u ON u.id = f.uploaded_by
         WHERE f.facility_id = $1 AND f.removed_at IS NULL
           AND ($2::uuid IS NULL OR f.patient_id = $2) AND ($3::uuid IS NULL OR f.id = $3)
           AND ($4::uuid IS NULL OR f.uploaded_by = $4)
         ORDER BY f.uploaded_at DESC LIMIT 500",
        facility_id,
        patient_id,
        id,
        by
    )
    .fetch_all(c)
    .await
}

#[derive(Debug, Clone)]
pub struct NewFile<'a> {
    pub id: Uuid,
    pub patient_id: Uuid,
    pub visit_id: Option<Uuid>,
    pub category: &'a str,
    pub title: &'a str,
    pub media_type: &'a str,
    pub sha256: &'a str,
}

/// False when the patient has this very document already.
pub async fn insert_file(
    c: &mut PgConnection,
    facility_id: Uuid,
    f: &NewFile<'_>,
    content: &[u8],
    by: Uuid,
) -> sqlx::Result<bool> {
    let n = sqlx::query!(
        "INSERT INTO emr.file (id, facility_id, patient_id, visit_id, category, title, media_type,
                size, sha256, uploaded_by)
         VALUES ($1, $2, $3, $4, $5, $6, $7, length($8::bytea), $9, $10)
         ON CONFLICT (patient_id, sha256) WHERE removed_at IS NULL DO NOTHING",
        f.id,
        facility_id,
        f.patient_id,
        f.visit_id,
        f.category,
        f.title,
        f.media_type,
        content,
        f.sha256,
        by
    )
    .execute(&mut *c)
    .await?
    .rows_affected();
    if n == 0 {
        return Ok(false);
    }
    sqlx::query!(
        "INSERT INTO emr.file_content (file_id, facility_id, content) VALUES ($1, $2, $3)",
        f.id,
        facility_id,
        content
    )
    .execute(c)
    .await?;
    Ok(true)
}

pub async fn file_content(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Uuid,
) -> sqlx::Result<Vec<u8>> {
    sqlx::query_scalar!(
        "SELECT content FROM emr.file_content WHERE facility_id = $1 AND file_id = $2",
        facility_id,
        id
    )
    .fetch_one(c)
    .await
}

/// Takes a document out of the list. Its content stays, for whoever has to
/// find out later what was there.
pub async fn remove_file(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Uuid,
    reason: &str,
    by: Uuid,
) -> sqlx::Result<bool> {
    let n = sqlx::query!(
        "UPDATE emr.file SET removed_at = now(), removed_by = $4, removed_reason = $3
         WHERE facility_id = $1 AND id = $2 AND removed_at IS NULL",
        facility_id,
        id,
        reason,
        by
    )
    .execute(c)
    .await?
    .rows_affected();
    Ok(n == 1)
}
