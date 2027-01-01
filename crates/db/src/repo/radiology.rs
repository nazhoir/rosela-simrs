// SPDX-License-Identifier: AGPL-3.0-or-later
//! Radiology: examinations, orders, reports and the PACS viewer setting.

use rust_decimal::Decimal;
use sqlx::PgConnection;
use time::{Date, OffsetDateTime};
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct ExamRow {
    pub id: Uuid,
    pub facility_id: Uuid,
    pub code: String,
    pub name: String,
    pub modality: String,
    pub body_part: Option<String>,
    pub loinc_code: Option<String>,
    pub tariff_id: Option<Uuid>,
    pub is_active: bool,
}

pub async fn insert_exam(c: &mut PgConnection, e: &ExamRow) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO radiology.exam (id, facility_id, code, name, modality, body_part, loinc_code,
                tariff_id, is_active)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)",
        e.id,
        e.facility_id,
        e.code,
        e.name,
        e.modality,
        e.body_part,
        e.loinc_code,
        e.tariff_id,
        e.is_active
    )
    .execute(c)
    .await?;
    Ok(())
}

pub async fn update_exam(c: &mut PgConnection, e: &ExamRow) -> sqlx::Result<bool> {
    let done = sqlx::query!(
        "UPDATE radiology.exam SET name = $3, modality = $4, body_part = $5, loinc_code = $6,
                tariff_id = $7, is_active = $8
         WHERE facility_id = $1 AND id = $2",
        e.facility_id,
        e.id,
        e.name,
        e.modality,
        e.body_part,
        e.loinc_code,
        e.tariff_id,
        e.is_active
    )
    .execute(c)
    .await?;
    Ok(done.rows_affected() == 1)
}

pub async fn get_exam(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Uuid,
) -> sqlx::Result<Option<ExamRow>> {
    sqlx::query_as!(
        ExamRow,
        "SELECT id, facility_id, code, name, modality, body_part, loinc_code, tariff_id, is_active
         FROM radiology.exam WHERE facility_id = $1 AND id = $2",
        facility_id,
        id
    )
    .fetch_optional(c)
    .await
}

pub async fn list_exams(
    c: &mut PgConnection,
    facility_id: Uuid,
    active_only: bool,
) -> sqlx::Result<Vec<ExamRow>> {
    sqlx::query_as!(
        ExamRow,
        "SELECT id, facility_id, code, name, modality, body_part, loinc_code, tariff_id, is_active
         FROM radiology.exam WHERE facility_id = $1 AND (NOT $2 OR is_active)
         ORDER BY modality, name",
        facility_id,
        active_only
    )
    .fetch_all(c)
    .await
}

pub async fn next_number(c: &mut PgConnection, facility_id: Uuid, year: i32) -> sqlx::Result<i32> {
    sqlx::query_scalar!(
        "INSERT INTO radiology.document_counter (facility_id, year, last_value) VALUES ($1, $2, 1)
         ON CONFLICT (facility_id, year)
         DO UPDATE SET last_value = radiology.document_counter.last_value + 1
         RETURNING last_value",
        facility_id,
        year
    )
    .fetch_one(c)
    .await
}

#[allow(clippy::too_many_arguments)]
pub async fn insert_order(
    c: &mut PgConnection,
    id: Uuid,
    facility_id: Uuid,
    number: &str,
    visit_id: Uuid,
    patient_id: Uuid,
    exam: &ExamRow,
    user: Uuid,
    priority: &str,
    clinical_note: Option<&str>,
) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO radiology.order (id, facility_id, number, visit_id, patient_id, exam_id,
                exam_name, modality, body_part, loinc_code, tariff_id, ordered_by, priority,
                clinical_note)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14)",
        id,
        facility_id,
        number,
        visit_id,
        patient_id,
        exam.id,
        exam.name,
        exam.modality,
        exam.body_part,
        exam.loinc_code,
        exam.tariff_id,
        user,
        priority,
        clinical_note
    )
    .execute(c)
    .await?;
    Ok(())
}

#[derive(Debug, Clone)]
pub struct OrderRow {
    pub id: Uuid,
    pub number: String,
    pub visit_id: Uuid,
    pub patient_id: Uuid,
    pub mrn: String,
    pub patient_name: String,
    pub sex: String,
    pub birth_date: Date,
    pub visit_date: Date,
    pub unit_name: String,
    pub exam_name: String,
    pub modality: String,
    pub body_part: Option<String>,
    pub loinc_code: Option<String>,
    pub ordered_by: Uuid,
    pub ordered_by_name: String,
    pub ordered_at: OffsetDateTime,
    pub priority: String,
    pub clinical_note: Option<String>,
    pub status: String,
    pub performed_at: Option<OffsetDateTime>,
    pub performed_by_name: Option<String>,
    pub study_instance_uid: Option<String>,
    pub performed_note: Option<String>,
    pub tube_voltage: Option<Decimal>,
    pub tube_charge: Option<Decimal>,
    pub exposures: Option<i16>,
    pub dose: Option<Decimal>,
    pub dose_unit: Option<String>,
    pub cancelled_reason: Option<String>,
}

pub async fn orders(
    c: &mut PgConnection,
    facility_id: Uuid,
    day: Option<Date>,
    visit_id: Option<Uuid>,
    id: Option<Uuid>,
    status: Option<&str>,
) -> sqlx::Result<Vec<OrderRow>> {
    sqlx::query_as!(
        OrderRow,
        "SELECT o.id, o.number, o.visit_id, o.patient_id, p.mrn, p.full_name AS patient_name,
                p.sex, p.birth_date, v.visit_date, u.name AS unit_name, o.exam_name, o.modality,
                o.body_part, o.loinc_code, o.ordered_by, a.display_name AS ordered_by_name,
                o.ordered_at, o.priority, o.clinical_note, o.status, o.performed_at,
                pa.display_name AS \"performed_by_name?\", o.study_instance_uid, o.performed_note,
                o.tube_voltage, o.tube_charge, o.exposures, o.dose, o.dose_unit,
                o.cancelled_reason
         FROM radiology.order o
         JOIN visit.visit v ON v.id = o.visit_id
         JOIN patient.patient p ON p.id = o.patient_id
         JOIN core.unit u ON u.id = v.unit_id
         JOIN iam.user_account a ON a.id = o.ordered_by
         LEFT JOIN iam.user_account pa ON pa.id = o.performed_by
         WHERE o.facility_id = $1
           AND ($2::date IS NULL OR v.visit_date = $2)
           AND ($3::uuid IS NULL OR o.visit_id = $3)
           AND ($4::uuid IS NULL OR o.id = $4)
           AND ($5::text IS NULL OR o.status = $5)
         ORDER BY o.ordered_at DESC
         LIMIT 500",
        facility_id,
        day,
        visit_id,
        id,
        status
    )
    .fetch_all(c)
    .await
}

pub async fn lock_status(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Uuid,
) -> sqlx::Result<Option<String>> {
    sqlx::query_scalar!(
        "SELECT status FROM radiology.order WHERE facility_id = $1 AND id = $2 FOR UPDATE",
        facility_id,
        id
    )
    .fetch_optional(c)
    .await
}

/// The settings and dose of an exam with X-rays.
#[derive(Debug, Clone, Copy, Default)]
pub struct ExposureRow<'a> {
    pub tube_voltage: Option<Decimal>,
    pub tube_charge: Option<Decimal>,
    pub exposures: Option<i16>,
    pub dose: Option<Decimal>,
    pub dose_unit: Option<&'a str>,
}

pub async fn set_performed(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Uuid,
    user: Uuid,
    study_uid: Option<&str>,
    note: Option<&str>,
    x: &ExposureRow<'_>,
) -> sqlx::Result<()> {
    sqlx::query!(
        "UPDATE radiology.order SET status = 'performed', performed_at = now(), performed_by = $3,
                study_instance_uid = $4, performed_note = $5, tube_voltage = $6, tube_charge = $7,
                exposures = $8, dose = $9, dose_unit = $10
         WHERE facility_id = $1 AND id = $2",
        facility_id,
        id,
        user,
        study_uid,
        note,
        x.tube_voltage,
        x.tube_charge,
        x.exposures,
        x.dose,
        x.dose_unit
    )
    .execute(c)
    .await?;
    Ok(())
}

pub async fn set_reported(c: &mut PgConnection, facility_id: Uuid, id: Uuid) -> sqlx::Result<()> {
    sqlx::query!(
        "UPDATE radiology.order SET status = 'reported' WHERE facility_id = $1 AND id = $2",
        facility_id,
        id
    )
    .execute(c)
    .await?;
    Ok(())
}

pub async fn set_cancelled(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Uuid,
    user: Uuid,
    reason: &str,
) -> sqlx::Result<()> {
    sqlx::query!(
        "UPDATE radiology.order SET status = 'cancelled', cancelled_at = now(), cancelled_by = $3,
                cancelled_reason = $4
         WHERE facility_id = $1 AND id = $2",
        facility_id,
        id,
        user,
        reason
    )
    .execute(c)
    .await?;
    Ok(())
}

#[derive(Debug, Clone)]
pub struct ReportRow {
    pub id: Uuid,
    pub order_id: Uuid,
    pub findings: String,
    pub impression: String,
    pub reporter_name: String,
    pub reported_at: OffsetDateTime,
    pub addendum_reason: Option<String>,
}

/// The reports of these orders, newest first.
pub async fn reports_of(
    c: &mut PgConnection,
    facility_id: Uuid,
    order_ids: &[Uuid],
) -> sqlx::Result<Vec<ReportRow>> {
    sqlx::query_as!(
        ReportRow,
        "SELECT r.id, r.order_id, r.findings, r.impression, a.display_name AS reporter_name,
                r.reported_at, r.addendum_reason
         FROM radiology.report r JOIN iam.user_account a ON a.id = r.reported_by
         WHERE r.facility_id = $1 AND r.order_id = ANY($2)
         ORDER BY r.reported_at DESC, r.id DESC",
        facility_id,
        order_ids
    )
    .fetch_all(c)
    .await
}

pub async fn insert_report(
    c: &mut PgConnection,
    facility_id: Uuid,
    order_id: Uuid,
    findings: &str,
    impression: &str,
    user: Uuid,
    addendum_reason: Option<&str>,
) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO radiology.report (id, facility_id, order_id, findings, impression, reported_by,
                addendum_reason)
         VALUES ($1, $2, $3, $4, $5, $6, $7)",
        Uuid::now_v7(),
        facility_id,
        order_id,
        findings,
        impression,
        user,
        addendum_reason
    )
    .execute(c)
    .await?;
    Ok(())
}

pub async fn viewer_url(c: &mut PgConnection, facility_id: Uuid) -> sqlx::Result<Option<String>> {
    Ok(sqlx::query_scalar!(
        "SELECT viewer_url FROM radiology.setting WHERE facility_id = $1",
        facility_id
    )
    .fetch_optional(c)
    .await?
    .flatten())
}

pub async fn set_viewer_url(
    c: &mut PgConnection,
    facility_id: Uuid,
    url: Option<&str>,
    user: Uuid,
) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO radiology.setting (facility_id, viewer_url, updated_by) VALUES ($1, $2, $3)
         ON CONFLICT (facility_id) DO UPDATE SET viewer_url = $2, updated_by = $3, updated_at = now()",
        facility_id,
        url,
        user
    )
    .execute(c)
    .await?;
    Ok(())
}
