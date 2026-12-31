// SPDX-License-Identifier: AGPL-3.0-or-later
//! Quality and safety records: incidents, audits, surveillance, sanitation.

use sqlx::PgConnection;
use time::{Date, OffsetDateTime};
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct RecordRow {
    pub id: Uuid,
    pub facility_id: Uuid,
    pub form_code: String,
    pub category: String,
    pub definition: String,
    pub occurred_on: Date,
    pub unit_id: Option<Uuid>,
    pub unit_name: Option<String>,
    pub patient_id: Option<Uuid>,
    pub mrn: Option<String>,
    pub patient_name: Option<String>,
    pub answers: serde_json::Value,
    pub result: serde_json::Value,
    pub outcome: Option<String>,
    pub level: Option<String>,
    pub status: String,
    pub created_at: OffsetDateTime,
    pub created_by: Uuid,
    pub author_name: String,
    pub voided_at: Option<OffsetDateTime>,
    pub voided_by_name: Option<String>,
    pub void_reason: Option<String>,
    /// The building work it is about.
    pub project_id: Option<Uuid>,
    pub project_name: Option<String>,
}

pub async fn insert(c: &mut PgConnection, r: &RecordRow) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO quality.record (id, facility_id, form_code, category, definition, occurred_on,
                unit_id, patient_id, answers, result, outcome, level, status, created_by, author_name,
                project_id)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16)",
        r.id,
        r.facility_id,
        r.form_code,
        r.category,
        r.definition,
        r.occurred_on,
        r.unit_id,
        r.patient_id,
        r.answers,
        r.result,
        r.outcome,
        r.level,
        r.status,
        r.created_by,
        r.author_name,
        r.project_id
    )
    .execute(c)
    .await?;
    Ok(())
}

/// What to list. Without a filter, everything of the facility.
#[derive(Debug, Clone, Copy, Default)]
pub struct Filter<'a> {
    pub id: Option<Uuid>,
    pub category: Option<&'a str>,
    pub form_code: Option<&'a str>,
    pub unit_id: Option<Uuid>,
    pub level: Option<&'a str>,
    pub from: Option<Date>,
    pub to: Option<Date>,
    pub project_id: Option<Uuid>,
    /// Only what this account recorded.
    pub created_by: Option<Uuid>,
    /// Leave out records entered in error.
    pub in_force: bool,
    pub limit: Option<i64>,
}

pub async fn records(
    c: &mut PgConnection,
    facility_id: Uuid,
    f: Filter<'_>,
) -> sqlx::Result<Vec<RecordRow>> {
    sqlx::query_as!(
        RecordRow,
        r#"SELECT r.id, r.facility_id, r.form_code, r.category, r.definition, r.occurred_on,
                  r.unit_id, u.name AS "unit_name?", r.patient_id, p.mrn AS "mrn?",
                  p.full_name AS "patient_name?", r.answers, r.result, r.outcome, r.level,
                  r.status, r.created_at, r.created_by, r.author_name, r.voided_at,
                  r.voided_by_name, r.void_reason, r.project_id, j.name AS "project_name?"
           FROM quality.record r
           LEFT JOIN quality.project j ON j.id = r.project_id
           LEFT JOIN core.unit u ON u.id = r.unit_id
           LEFT JOIN patient.patient p ON p.id = r.patient_id
           WHERE r.facility_id = $1
             AND ($2::uuid IS NULL OR r.id = $2)
             AND ($3::text IS NULL OR r.category = $3)
             AND ($4::text IS NULL OR r.form_code = $4)
             AND ($5::uuid IS NULL OR r.unit_id = $5)
             AND ($6::text IS NULL OR r.level = $6)
             AND ($7::date IS NULL OR r.occurred_on >= $7)
             AND ($8::date IS NULL OR r.occurred_on <= $8)
             AND ($9::uuid IS NULL OR r.created_by = $9)
             AND (NOT $10 OR r.status <> 'voided')
             AND ($12::uuid IS NULL OR r.project_id = $12)
           ORDER BY r.occurred_on DESC, r.id DESC LIMIT $11"#,
        facility_id,
        f.id,
        f.category,
        f.form_code,
        f.unit_id,
        f.level,
        f.from,
        f.to,
        f.created_by,
        f.in_force,
        f.limit,
        f.project_id
    )
    .fetch_all(c)
    .await
}

pub async fn void(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Uuid,
    by_name: &str,
    reason: &str,
) -> sqlx::Result<bool> {
    let done = sqlx::query!(
        "UPDATE quality.record
         SET status = 'voided', voided_at = now(), voided_by_name = $3, void_reason = $4
         WHERE facility_id = $1 AND id = $2 AND status <> 'voided'",
        facility_id,
        id,
        by_name,
        reason
    )
    .execute(c)
    .await?;
    Ok(done.rows_affected() == 1)
}

pub async fn close(c: &mut PgConnection, facility_id: Uuid, id: Uuid) -> sqlx::Result<()> {
    sqlx::query!(
        "UPDATE quality.record SET status = 'closed'
         WHERE facility_id = $1 AND id = $2 AND status = 'open'",
        facility_id,
        id
    )
    .execute(c)
    .await?;
    Ok(())
}

#[derive(Debug, Clone)]
pub struct FollowUpRow {
    pub note: String,
    pub author_name: String,
    pub created_at: OffsetDateTime,
}

pub async fn insert_follow_up(
    c: &mut PgConnection,
    facility_id: Uuid,
    record_id: Uuid,
    note: &str,
    author: (Uuid, &str),
) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO quality.follow_up (id, facility_id, record_id, note, author_id, author_name)
         VALUES ($1, $2, $3, $4, $5, $6)",
        Uuid::now_v7(),
        facility_id,
        record_id,
        note,
        author.0,
        author.1
    )
    .execute(c)
    .await?;
    Ok(())
}

pub async fn follow_ups(
    c: &mut PgConnection,
    facility_id: Uuid,
    record_id: Uuid,
) -> sqlx::Result<Vec<FollowUpRow>> {
    sqlx::query_as!(
        FollowUpRow,
        "SELECT note, author_name, created_at FROM quality.follow_up
         WHERE facility_id = $1 AND record_id = $2 ORDER BY created_at, id",
        facility_id,
        record_id
    )
    .fetch_all(c)
    .await
}

// ----- building projects -----------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct ProjectRow {
    pub id: Uuid,
    pub name: String,
    pub location: String,
    pub unit_id: Option<Uuid>,
    pub unit_name: Option<String>,
    pub contractor: Option<String>,
    pub starts_on: Date,
    pub ends_on: Option<Date>,
    pub status: String,
    pub icra_every_days: Option<i16>,
    pub pcra_every_days: Option<i16>,
    pub note: Option<String>,
}

pub async fn projects(c: &mut PgConnection, facility_id: Uuid) -> sqlx::Result<Vec<ProjectRow>> {
    sqlx::query_as!(
        ProjectRow,
        r#"SELECT p.id, p.name, p.location, p.unit_id, u.name AS "unit_name?", p.contractor,
                  p.starts_on, p.ends_on, p.status, p.icra_every_days, p.pcra_every_days, p.note
           FROM quality.project p LEFT JOIN core.unit u ON u.id = p.unit_id
           WHERE p.facility_id = $1
           ORDER BY p.starts_on DESC, p.id DESC"#,
        facility_id
    )
    .fetch_all(c)
    .await
}

pub async fn insert_project(
    c: &mut PgConnection,
    facility_id: Uuid,
    r: &ProjectRow,
    by: Uuid,
) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO quality.project (id, facility_id, name, location, unit_id, contractor,
                starts_on, ends_on, status, icra_every_days, pcra_every_days, note, created_by)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13)",
        r.id,
        facility_id,
        r.name,
        r.location,
        r.unit_id,
        r.contractor,
        r.starts_on,
        r.ends_on,
        r.status,
        r.icra_every_days,
        r.pcra_every_days,
        r.note,
        by
    )
    .execute(c)
    .await?;
    Ok(())
}

pub async fn update_project(
    c: &mut PgConnection,
    facility_id: Uuid,
    r: &ProjectRow,
) -> sqlx::Result<bool> {
    let done = sqlx::query!(
        "UPDATE quality.project SET name = $3, location = $4, unit_id = $5, contractor = $6,
                starts_on = $7, ends_on = $8, status = $9, icra_every_days = $10,
                pcra_every_days = $11, note = $12
         WHERE facility_id = $1 AND id = $2",
        facility_id,
        r.id,
        r.name,
        r.location,
        r.unit_id,
        r.contractor,
        r.starts_on,
        r.ends_on,
        r.status,
        r.icra_every_days,
        r.pcra_every_days,
        r.note
    )
    .execute(c)
    .await?;
    Ok(done.rows_affected() == 1)
}
