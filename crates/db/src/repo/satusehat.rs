// SPDX-License-Identifier: AGPL-3.0-or-later
//! SATUSEHAT settings per facility, Location ids per polyclinic and where
//! each visit stands.

use sqlx::PgConnection;
use time::{Date, OffsetDateTime};
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct SettingRow {
    pub facility_id: Uuid,
    pub enabled: bool,
    pub environment: String,
    pub auth_url: String,
    pub base_url: String,
    pub organization_id: String,
    pub client_id: String,
    /// Encrypted; see the migration.
    pub client_secret: Vec<u8>,
    pub updated_at: OffsetDateTime,
}

pub async fn get_setting(
    c: &mut PgConnection,
    facility_id: Uuid,
) -> sqlx::Result<Option<SettingRow>> {
    sqlx::query_as!(
        SettingRow,
        "SELECT facility_id, enabled, environment, auth_url, base_url, organization_id,
                client_id, client_secret, updated_at
         FROM integration.satusehat_setting WHERE facility_id = $1",
        facility_id
    )
    .fetch_optional(c)
    .await
}

pub async fn save_setting(c: &mut PgConnection, s: &SettingRow, by: Uuid) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO integration.satusehat_setting (facility_id, enabled, environment, auth_url,
                base_url, organization_id, client_id, client_secret, updated_by)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
         ON CONFLICT (facility_id) DO UPDATE SET enabled = $2, environment = $3, auth_url = $4,
                base_url = $5, organization_id = $6, client_id = $7, client_secret = $8,
                updated_by = $9, updated_at = now()",
        s.facility_id,
        s.enabled,
        s.environment,
        s.auth_url,
        s.base_url,
        s.organization_id,
        s.client_id,
        s.client_secret,
        by
    )
    .execute(c)
    .await?;
    Ok(())
}

#[derive(Debug, Clone)]
pub struct LocationRow {
    pub unit_id: Uuid,
    pub unit_name: String,
    pub location_id: Option<String>,
}

/// Every outpatient polyclinic and emergency unit with its SATUSEHAT
/// Location, if known.
pub async fn list_locations(
    c: &mut PgConnection,
    facility_id: Uuid,
) -> sqlx::Result<Vec<LocationRow>> {
    sqlx::query_as!(
        LocationRow,
        r#"SELECT u.id AS unit_id, u.name AS unit_name, l.location_id AS "location_id?"
           FROM core.unit u
           LEFT JOIN integration.satusehat_location l ON l.unit_id = u.id
           WHERE u.facility_id = $1 AND u.kind IN ('outpatient', 'emergency', 'inpatient')
           ORDER BY u.code"#,
        facility_id
    )
    .fetch_all(c)
    .await
}

pub async fn set_location(
    c: &mut PgConnection,
    facility_id: Uuid,
    unit_id: Uuid,
    location_id: Option<&str>,
) -> sqlx::Result<()> {
    match location_id {
        Some(id) => {
            sqlx::query!(
                "INSERT INTO integration.satusehat_location (unit_id, facility_id, location_id)
                 VALUES ($2, $1, $3)
                 ON CONFLICT (unit_id) DO UPDATE SET location_id = $3, updated_at = now()",
                facility_id,
                unit_id,
                id
            )
            .execute(c)
            .await?;
        }
        None => {
            sqlx::query!(
                "DELETE FROM integration.satusehat_location WHERE facility_id = $1 AND unit_id = $2",
                facility_id,
                unit_id
            )
            .execute(c)
            .await?;
        }
    }
    Ok(())
}

pub async fn location_of(
    c: &mut PgConnection,
    facility_id: Uuid,
    unit_id: Uuid,
) -> sqlx::Result<Option<String>> {
    sqlx::query_scalar!(
        "SELECT location_id FROM integration.satusehat_location
         WHERE facility_id = $1 AND unit_id = $2",
        facility_id,
        unit_id
    )
    .fetch_optional(c)
    .await
}

// ----- submissions -----------------------------------------------------------------

/// Marks a visit as waiting to be sent, again if it was sent or failed.
pub async fn queue(c: &mut PgConnection, facility_id: Uuid, visit_id: Uuid) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO integration.satusehat_submission (visit_id, facility_id)
         VALUES ($2, $1)
         ON CONFLICT (visit_id) DO UPDATE SET status = 'queued', problem = NULL, detail = NULL,
                queued_at = now(), updated_at = now()
         WHERE integration.satusehat_submission.status <> 'sent'",
        facility_id,
        visit_id
    )
    .execute(c)
    .await?;
    Ok(())
}

#[derive(Debug, Clone)]
pub struct SubmissionRow {
    pub visit_id: Uuid,
    pub facility_id: Uuid,
    pub status: String,
    pub attempts: i32,
    pub encounter_id: Option<String>,
    pub resources: serde_json::Value,
    pub problem: Option<String>,
    pub detail: Option<String>,
    pub queued_at: OffsetDateTime,
    pub sent_at: Option<OffsetDateTime>,
}

pub async fn get_submission(
    c: &mut PgConnection,
    facility_id: Uuid,
    visit_id: Uuid,
) -> sqlx::Result<Option<SubmissionRow>> {
    sqlx::query_as!(
        SubmissionRow,
        "SELECT visit_id, facility_id, status, attempts, encounter_id, resources, problem, detail,
                queued_at, sent_at
         FROM integration.satusehat_submission WHERE facility_id = $1 AND visit_id = $2",
        facility_id,
        visit_id
    )
    .fetch_optional(c)
    .await
}

pub async fn mark_sent(
    c: &mut PgConnection,
    facility_id: Uuid,
    visit_id: Uuid,
    encounter_id: &str,
    resources: &serde_json::Value,
) -> sqlx::Result<()> {
    sqlx::query!(
        "UPDATE integration.satusehat_submission SET status = 'sent', encounter_id = $3,
                resources = $4, problem = NULL, detail = NULL, attempts = attempts + 1,
                sent_at = now(), updated_at = now()
         WHERE facility_id = $1 AND visit_id = $2",
        facility_id,
        visit_id,
        encounter_id,
        resources
    )
    .execute(c)
    .await?;
    Ok(())
}

/// Records a problem. `skipped` is for visits SATUSEHAT cannot take (no
/// NIK); `failed` waits for a person or for the next attempt.
pub async fn mark_problem(
    c: &mut PgConnection,
    facility_id: Uuid,
    visit_id: Uuid,
    status: &str,
    problem: &str,
    detail: Option<&str>,
) -> sqlx::Result<()> {
    sqlx::query!(
        "UPDATE integration.satusehat_submission SET status = $3, problem = $4, detail = $5,
                attempts = attempts + 1, updated_at = now()
         WHERE facility_id = $1 AND visit_id = $2 AND status <> 'sent'",
        facility_id,
        visit_id,
        status,
        problem,
        detail
    )
    .execute(c)
    .await?;
    Ok(())
}

#[derive(Debug, Clone)]
pub struct SubmissionView {
    pub visit_id: Uuid,
    pub status: String,
    pub attempts: i32,
    pub encounter_id: Option<String>,
    pub problem: Option<String>,
    pub detail: Option<String>,
    pub queued_at: OffsetDateTime,
    pub sent_at: Option<OffsetDateTime>,
    pub mrn: String,
    pub patient_name: String,
    pub unit_name: String,
    pub queue_code: String,
}

/// Submissions of the visits of a day.
pub async fn list_day(
    c: &mut PgConnection,
    facility_id: Uuid,
    day: Date,
) -> sqlx::Result<Vec<SubmissionView>> {
    sqlx::query_as!(
        SubmissionView,
        "SELECT s.visit_id, s.status, s.attempts, s.encounter_id, s.problem, s.detail,
                s.queued_at, s.sent_at, p.mrn, p.full_name AS patient_name, u.name AS unit_name,
                v.queue_code
         FROM integration.satusehat_submission s
         JOIN visit.visit v ON v.id = s.visit_id
         JOIN patient.patient p ON p.id = v.patient_id
         JOIN core.unit u ON u.id = v.unit_id
         WHERE s.facility_id = $1 AND v.visit_date = $2
         ORDER BY s.queued_at",
        facility_id,
        day
    )
    .fetch_all(c)
    .await
}

pub async fn set_employee_ihs(
    c: &mut PgConnection,
    facility_id: Uuid,
    employee_id: Uuid,
    ihs: &str,
) -> sqlx::Result<()> {
    sqlx::query!(
        "UPDATE core.employee SET ihs_number = $3 WHERE facility_id = $1 AND id = $2",
        facility_id,
        employee_id,
        ihs
    )
    .execute(c)
    .await?;
    Ok(())
}

// ----- diagnostic reports (laboratory and radiology) -----------------------------

#[derive(Debug, Clone)]
pub struct ReportRow {
    pub order_id: Uuid,
    pub kind: String,
    pub visit_id: Uuid,
    pub status: String,
    pub report_id: Option<String>,
    pub problem: Option<String>,
    pub detail: Option<String>,
    pub sent_at: Option<OffsetDateTime>,
}

/// Queues a report, or queues it again after a correction.
pub async fn queue_report(
    c: &mut PgConnection,
    facility_id: Uuid,
    kind: &str,
    order_id: Uuid,
    visit_id: Uuid,
) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO integration.satusehat_report (order_id, facility_id, kind, visit_id)
         VALUES ($1, $2, $3, $4)
         ON CONFLICT (order_id) DO UPDATE SET status = 'queued', report_id = NULL,
                problem = NULL, detail = NULL, updated_at = now()",
        order_id,
        facility_id,
        kind,
        visit_id
    )
    .execute(c)
    .await?;
    Ok(())
}

pub async fn get_report(
    c: &mut PgConnection,
    facility_id: Uuid,
    order_id: Uuid,
) -> sqlx::Result<Option<ReportRow>> {
    sqlx::query_as!(
        ReportRow,
        "SELECT order_id, kind, visit_id, status, report_id, problem, detail, sent_at
         FROM integration.satusehat_report WHERE facility_id = $1 AND order_id = $2",
        facility_id,
        order_id
    )
    .fetch_optional(c)
    .await
}

pub async fn mark_report_sent(
    c: &mut PgConnection,
    facility_id: Uuid,
    order_id: Uuid,
    report_id: &str,
    resources: &serde_json::Value,
) -> sqlx::Result<()> {
    sqlx::query!(
        "UPDATE integration.satusehat_report
         SET status = 'sent', report_id = $3, resources = $4, problem = NULL, detail = NULL,
             attempts = attempts + 1, sent_at = now(), updated_at = now()
         WHERE facility_id = $1 AND order_id = $2",
        facility_id,
        order_id,
        report_id,
        resources
    )
    .execute(c)
    .await?;
    Ok(())
}

pub async fn mark_report_problem(
    c: &mut PgConnection,
    facility_id: Uuid,
    order_id: Uuid,
    status: &str,
    problem: &str,
    detail: Option<&str>,
) -> sqlx::Result<()> {
    sqlx::query!(
        "UPDATE integration.satusehat_report
         SET status = $3, problem = $4, detail = $5, attempts = attempts + 1, updated_at = now()
         WHERE facility_id = $1 AND order_id = $2",
        facility_id,
        order_id,
        status,
        problem,
        detail
    )
    .execute(c)
    .await?;
    Ok(())
}
