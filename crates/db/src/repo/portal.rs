// SPDX-License-Identifier: AGPL-3.0-or-later
//! The patient portal: accounts, sessions and what a patient may read of
//! their own record.

use rust_decimal::Decimal;
use sqlx::PgConnection;
use time::{Date, OffsetDateTime};
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct AccountRow {
    pub patient_id: Uuid,
    pub status: String,
    pub password_hash: Option<String>,
    pub activation_digest: Option<String>,
    pub activation_expires_at: Option<OffsetDateTime>,
    pub invited_at: OffsetDateTime,
    pub activated_at: Option<OffsetDateTime>,
    pub revoked_at: Option<OffsetDateTime>,
    pub last_login_at: Option<OffsetDateTime>,
}

pub async fn account(
    c: &mut PgConnection,
    facility_id: Uuid,
    patient_id: Uuid,
) -> sqlx::Result<Option<AccountRow>> {
    sqlx::query_as!(
        AccountRow,
        "SELECT patient_id, status, password_hash, activation_digest, activation_expires_at,
                invited_at, activated_at, revoked_at, last_login_at
         FROM portal.account WHERE facility_id = $1 AND patient_id = $2",
        facility_id,
        patient_id
    )
    .fetch_optional(c)
    .await
}

/// The account of the patient with this record number, with the patient's
/// birth date.
pub async fn account_by_mrn(
    c: &mut PgConnection,
    facility_id: Uuid,
    mrn: &str,
) -> sqlx::Result<Option<(AccountRow, Date)>> {
    let row = sqlx::query!(
        "SELECT a.patient_id, a.status, a.password_hash, a.activation_digest,
                a.activation_expires_at, a.invited_at, a.activated_at, a.revoked_at,
                a.last_login_at, p.birth_date
         FROM portal.account a JOIN patient.patient p ON p.id = a.patient_id
         WHERE a.facility_id = $1 AND p.mrn = $2",
        facility_id,
        mrn
    )
    .fetch_optional(c)
    .await?;
    Ok(row.map(|r| {
        (
            AccountRow {
                patient_id: r.patient_id,
                status: r.status,
                password_hash: r.password_hash,
                activation_digest: r.activation_digest,
                activation_expires_at: r.activation_expires_at,
                invited_at: r.invited_at,
                activated_at: r.activated_at,
                revoked_at: r.revoked_at,
                last_login_at: r.last_login_at,
            },
            r.birth_date,
        )
    }))
}

/// Invites a patient, or invites them again (a new code; any password and
/// session is dropped, as for a forgotten password).
pub async fn invite(
    c: &mut PgConnection,
    facility_id: Uuid,
    patient_id: Uuid,
    digest: &str,
    expires_at: OffsetDateTime,
    by: Uuid,
) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO portal.account (patient_id, facility_id, status, activation_digest,
                activation_expires_at, invited_by)
         VALUES ($2, $1, 'invited', $3, $4, $5)
         ON CONFLICT (patient_id) DO UPDATE SET status = 'invited', password_hash = NULL,
             activation_digest = EXCLUDED.activation_digest,
             activation_expires_at = EXCLUDED.activation_expires_at,
             invited_by = EXCLUDED.invited_by, invited_at = now(), activated_at = NULL,
             revoked_at = NULL, revoked_by = NULL",
        facility_id,
        patient_id,
        digest,
        expires_at,
        by
    )
    .execute(&mut *c)
    .await?;
    end_sessions(c, facility_id, patient_id).await
}

/// Sets the password with the activation code, which then expires. False
/// when the code was used or replaced meanwhile.
pub async fn activate(
    c: &mut PgConnection,
    facility_id: Uuid,
    patient_id: Uuid,
    digest: &str,
    password_hash: &str,
) -> sqlx::Result<bool> {
    let done = sqlx::query!(
        "UPDATE portal.account SET status = 'active', password_hash = $4,
                activation_digest = NULL, activation_expires_at = NULL, activated_at = now()
         WHERE facility_id = $1 AND patient_id = $2 AND status = 'invited'
           AND activation_digest = $3 AND activation_expires_at > now()",
        facility_id,
        patient_id,
        digest,
        password_hash
    )
    .execute(c)
    .await?;
    Ok(done.rows_affected() == 1)
}

pub async fn revoke(
    c: &mut PgConnection,
    facility_id: Uuid,
    patient_id: Uuid,
    by: Uuid,
) -> sqlx::Result<bool> {
    let done = sqlx::query!(
        "UPDATE portal.account SET status = 'revoked', password_hash = NULL,
                activation_digest = NULL, activation_expires_at = NULL, revoked_at = now(),
                revoked_by = $3
         WHERE facility_id = $1 AND patient_id = $2 AND status <> 'revoked'",
        facility_id,
        patient_id,
        by
    )
    .execute(&mut *c)
    .await?;
    end_sessions(c, facility_id, patient_id).await?;
    Ok(done.rows_affected() == 1)
}

pub async fn set_last_login(
    c: &mut PgConnection,
    facility_id: Uuid,
    patient_id: Uuid,
) -> sqlx::Result<()> {
    sqlx::query!(
        "UPDATE portal.account SET last_login_at = now()
         WHERE facility_id = $1 AND patient_id = $2",
        facility_id,
        patient_id
    )
    .execute(c)
    .await?;
    Ok(())
}

pub async fn insert_session(
    c: &mut PgConnection,
    digest: &str,
    facility_id: Uuid,
    patient_id: Uuid,
    csrf_token: &str,
    expires_at: OffsetDateTime,
) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO portal.session (token_digest, facility_id, patient_id, csrf_token, expires_at)
         VALUES ($1, $2, $3, $4, $5)",
        digest,
        facility_id,
        patient_id,
        csrf_token,
        expires_at
    )
    .execute(c)
    .await?;
    Ok(())
}

#[derive(Debug, Clone)]
pub struct SessionRow {
    pub facility_id: Uuid,
    pub patient_id: Uuid,
    pub csrf_token: String,
}

/// The live session for a token digest, seen now. A session ends after
/// `idle_minutes` without a request, or at its absolute expiry, and only
/// while its account is active.
pub async fn touch_session(
    c: &mut PgConnection,
    digest: &str,
    idle_minutes: i32,
) -> sqlx::Result<Option<SessionRow>> {
    sqlx::query_as!(
        SessionRow,
        "UPDATE portal.session s SET last_seen_at = now()
         FROM portal.account a
         WHERE s.token_digest = $1 AND a.patient_id = s.patient_id AND a.status = 'active'
           AND s.expires_at > now()
           AND s.last_seen_at > now() - make_interval(mins => $2)
         RETURNING s.facility_id, s.patient_id, s.csrf_token",
        digest,
        idle_minutes
    )
    .fetch_optional(c)
    .await
}

pub async fn delete_session(c: &mut PgConnection, digest: &str) -> sqlx::Result<()> {
    sqlx::query!("DELETE FROM portal.session WHERE token_digest = $1", digest)
        .execute(c)
        .await?;
    Ok(())
}

pub async fn end_sessions(
    c: &mut PgConnection,
    facility_id: Uuid,
    patient_id: Uuid,
) -> sqlx::Result<()> {
    sqlx::query!(
        "DELETE FROM portal.session WHERE facility_id = $1 AND patient_id = $2",
        facility_id,
        patient_id
    )
    .execute(c)
    .await?;
    Ok(())
}

#[derive(Debug, Clone)]
pub struct ProfileRow {
    pub mrn: String,
    pub full_name: String,
    pub birth_date: Date,
    pub sex: String,
    pub phone: Option<String>,
    pub facility_name: String,
}

pub async fn profile(
    c: &mut PgConnection,
    facility_id: Uuid,
    patient_id: Uuid,
) -> sqlx::Result<Option<ProfileRow>> {
    sqlx::query_as!(
        ProfileRow,
        "SELECT p.mrn, p.full_name, p.birth_date, p.sex, p.phone, f.name AS facility_name
         FROM patient.patient p JOIN core.facility f ON f.id = p.facility_id
         WHERE p.facility_id = $1 AND p.id = $2",
        facility_id,
        patient_id
    )
    .fetch_optional(c)
    .await
}

#[derive(Debug, Clone)]
pub struct VisitRow {
    pub id: Uuid,
    pub visit_date: Date,
    pub unit_name: String,
    pub practitioner_name: Option<String>,
    pub status: String,
    pub payer: String,
    pub diagnoses: Vec<String>,
}

/// The patient's visits, newest first, with their diagnoses.
pub async fn visits(
    c: &mut PgConnection,
    facility_id: Uuid,
    patient_id: Uuid,
) -> sqlx::Result<Vec<VisitRow>> {
    sqlx::query_as!(
        VisitRow,
        r#"SELECT v.id, v.visit_date, u.name AS unit_name, e.full_name AS "practitioner_name?",
                  v.status, v.payer,
                  ARRAY(SELECT d.code || ' ' || d.display FROM emr.diagnosis d
                        WHERE d.visit_id = v.id AND d.removed_at IS NULL
                        ORDER BY (d.kind = 'primary') DESC, d.recorded_at) AS "diagnoses!"
           FROM visit.visit v
           JOIN core.unit u ON u.id = v.unit_id
           LEFT JOIN core.employee e ON e.id = v.practitioner_id
           WHERE v.facility_id = $1 AND v.patient_id = $2 AND v.status <> 'cancelled'
           ORDER BY v.visit_date DESC, v.registered_at DESC
           LIMIT 100"#,
        facility_id,
        patient_id
    )
    .fetch_all(c)
    .await
}

#[derive(Debug, Clone)]
pub struct LabRow {
    pub order_id: Uuid,
    pub number: String,
    pub validated_at: OffsetDateTime,
    pub conclusion: Option<String>,
    pub test_name: String,
    pub unit: Option<String>,
    pub reference_low: Option<Decimal>,
    pub reference_high: Option<Decimal>,
    pub reference_text: Option<String>,
    pub value_numeric: Option<Decimal>,
    pub value_text: Option<String>,
    pub flag: Option<String>,
}

/// Validated laboratory orders of the patient with the latest result of
/// each test, newest first.
pub async fn lab_results(
    c: &mut PgConnection,
    facility_id: Uuid,
    patient_id: Uuid,
) -> sqlx::Result<Vec<LabRow>> {
    sqlx::query_as!(
        LabRow,
        r#"SELECT o.id AS order_id, o.number, o.validated_at AS "validated_at!", o.conclusion,
                  i.test_name, i.unit, i.reference_low, i.reference_high, i.reference_text,
                  r.value_numeric AS "value_numeric?", r.value_text AS "value_text?",
                  r.flag AS "flag?"
           FROM lab.order o
           JOIN lab.order_item i ON i.order_id = o.id
           LEFT JOIN LATERAL (
               SELECT value_numeric, value_text, flag FROM lab.result
               WHERE order_item_id = i.id ORDER BY entered_at DESC LIMIT 1
           ) r ON true
           WHERE o.facility_id = $1 AND o.patient_id = $2 AND o.status = 'validated'
           ORDER BY o.validated_at DESC, o.id, i.position
           LIMIT 1000"#,
        facility_id,
        patient_id
    )
    .fetch_all(c)
    .await
}

#[derive(Debug, Clone)]
pub struct RadiologyRow {
    pub order_id: Uuid,
    pub number: String,
    pub exam_name: String,
    pub modality: String,
    pub findings: String,
    pub impression: String,
    pub reported_at: OffsetDateTime,
}

/// Reported radiology examinations of the patient with their latest report.
pub async fn radiology_reports(
    c: &mut PgConnection,
    facility_id: Uuid,
    patient_id: Uuid,
) -> sqlx::Result<Vec<RadiologyRow>> {
    sqlx::query_as!(
        RadiologyRow,
        r#"SELECT o.id AS order_id, o.number, o.exam_name, o.modality, r.findings, r.impression,
                  r.reported_at
           FROM radiology.order o
           JOIN LATERAL (
               SELECT findings, impression, reported_at FROM radiology.report
               WHERE order_id = o.id ORDER BY reported_at DESC LIMIT 1
           ) r ON true
           WHERE o.facility_id = $1 AND o.patient_id = $2 AND o.status = 'reported'
           ORDER BY r.reported_at DESC
           LIMIT 200"#,
        facility_id,
        patient_id
    )
    .fetch_all(c)
    .await
}

#[derive(Debug, Clone)]
pub struct InvoiceRow {
    pub id: Uuid,
    pub number: String,
    pub visit_date: Date,
    pub unit_name: String,
    pub status: String,
    pub total: Decimal,
    pub created_at: OffsetDateTime,
    pub paid_at: Option<OffsetDateTime>,
}

pub async fn invoices(
    c: &mut PgConnection,
    facility_id: Uuid,
    patient_id: Uuid,
) -> sqlx::Result<Vec<InvoiceRow>> {
    sqlx::query_as!(
        InvoiceRow,
        "SELECT i.id, i.number, v.visit_date, u.name AS unit_name, i.status, i.total,
                i.created_at, i.paid_at
         FROM billing.invoice i
         JOIN visit.visit v ON v.id = i.visit_id
         JOIN core.unit u ON u.id = v.unit_id
         WHERE i.facility_id = $1 AND i.patient_id = $2 AND i.status <> 'void'
         ORDER BY i.created_at DESC
         LIMIT 100",
        facility_id,
        patient_id
    )
    .fetch_all(c)
    .await
}

/// Active facilities, for the portal's sign-in page.
pub async fn facilities(c: &mut PgConnection) -> sqlx::Result<Vec<(Uuid, String)>> {
    let rows = sqlx::query!("SELECT id, name FROM core.facility WHERE is_active ORDER BY name")
        .fetch_all(c)
        .await?;
    Ok(rows.into_iter().map(|r| (r.id, r.name)).collect())
}
