// SPDX-License-Identifier: AGPL-3.0-or-later
//! The emergency department: arrivals, triage and dispositions.

use sqlx::PgConnection;
use time::OffsetDateTime;
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct ArrivalRow {
    pub visit_id: Uuid,
    pub facility_id: Uuid,
    pub arrived_at: OffsetDateTime,
    pub arrival_mode: String,
    pub referred_from: Option<String>,
    pub brought_by: Option<String>,
    pub case_kind: String,
    pub chief_complaint: String,
    pub triage_level: Option<i16>,
    pub triaged_at: Option<OffsetDateTime>,
    pub disposition: Option<String>,
    pub disposition_at: Option<OffsetDateTime>,
    pub disposition_by_name: Option<String>,
    pub destination: Option<String>,
    pub disposition_reason: Option<String>,
    pub time_of_death: Option<OffsetDateTime>,
    pub disposition_note: Option<String>,
}

pub struct NewArrival<'a> {
    pub visit_id: Uuid,
    pub facility_id: Uuid,
    pub arrival_mode: &'a str,
    pub referred_from: Option<&'a str>,
    pub brought_by: Option<&'a str>,
    pub case_kind: &'a str,
    pub chief_complaint: &'a str,
    pub created_by: Uuid,
}

pub async fn insert_arrival(c: &mut PgConnection, a: &NewArrival<'_>) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO emergency.arrival (visit_id, facility_id, arrived_at, arrival_mode,
                referred_from, brought_by, case_kind, chief_complaint, created_by)
         VALUES ($1, $2, now(), $3, $4, $5, $6, $7, $8)",
        a.visit_id,
        a.facility_id,
        a.arrival_mode,
        a.referred_from,
        a.brought_by,
        a.case_kind,
        a.chief_complaint,
        a.created_by
    )
    .execute(c)
    .await?;
    Ok(())
}

pub async fn get_arrival(
    c: &mut PgConnection,
    facility_id: Uuid,
    visit_id: Uuid,
) -> sqlx::Result<Option<ArrivalRow>> {
    sqlx::query_as!(
        ArrivalRow,
        "SELECT a.visit_id, a.facility_id, a.arrived_at, a.arrival_mode, a.referred_from,
                a.brought_by, a.case_kind, a.chief_complaint, a.triage_level, a.triaged_at,
                a.disposition, a.disposition_at, u.display_name AS \"disposition_by_name?\",
                a.destination, a.disposition_reason, a.time_of_death, a.disposition_note
         FROM emergency.arrival a
         LEFT JOIN iam.user_account u ON u.id = a.disposition_by
         WHERE a.facility_id = $1 AND a.visit_id = $2",
        facility_id,
        visit_id
    )
    .fetch_optional(c)
    .await
}

/// Arrivals still in the department, and those that left since `since`,
/// most urgent first: no triage yet, then by level, then by arrival.
pub async fn board(
    c: &mut PgConnection,
    facility_id: Uuid,
    unit_id: Option<Uuid>,
    since: OffsetDateTime,
) -> sqlx::Result<Vec<ArrivalRow>> {
    sqlx::query_as!(
        ArrivalRow,
        "SELECT a.visit_id, a.facility_id, a.arrived_at, a.arrival_mode, a.referred_from,
                a.brought_by, a.case_kind, a.chief_complaint, a.triage_level, a.triaged_at,
                a.disposition, a.disposition_at, u.display_name AS \"disposition_by_name?\",
                a.destination, a.disposition_reason, a.time_of_death, a.disposition_note
         FROM emergency.arrival a
         JOIN visit.visit v ON v.id = a.visit_id
         LEFT JOIN iam.user_account u ON u.id = a.disposition_by
         WHERE a.facility_id = $1
           AND ($2::uuid IS NULL OR v.unit_id = $2)
           AND v.status <> 'cancelled'
           AND (a.disposition IS NULL OR a.disposition_at >= $3)
         ORDER BY a.disposition IS NOT NULL, a.triage_level IS NOT NULL, a.triage_level,
                  a.arrived_at",
        facility_id,
        unit_id,
        since
    )
    .fetch_all(c)
    .await
}

/// True when the visit is an emergency arrival.
pub async fn is_arrival(
    c: &mut PgConnection,
    facility_id: Uuid,
    visit_id: Uuid,
) -> sqlx::Result<bool> {
    Ok(sqlx::query_scalar!(
        "SELECT visit_id FROM emergency.arrival WHERE facility_id = $1 AND visit_id = $2",
        facility_id,
        visit_id
    )
    .fetch_optional(c)
    .await?
    .is_some())
}

#[derive(Debug, Clone)]
pub struct TriageRow {
    pub id: Uuid,
    pub level: i16,
    pub note: Option<String>,
    pub triaged_at: OffsetDateTime,
    pub triaged_by_name: String,
}

pub async fn insert_triage(
    c: &mut PgConnection,
    facility_id: Uuid,
    visit_id: Uuid,
    level: i16,
    note: Option<&str>,
    by: Uuid,
) -> sqlx::Result<()> {
    let at: OffsetDateTime = sqlx::query_scalar!(
        "INSERT INTO emergency.triage (id, facility_id, visit_id, level, note, triaged_by)
         VALUES ($1, $2, $3, $4, $5, $6) RETURNING triaged_at",
        Uuid::now_v7(),
        facility_id,
        visit_id,
        level,
        note,
        by
    )
    .fetch_one(&mut *c)
    .await?;
    sqlx::query!(
        "UPDATE emergency.arrival SET triage_level = $3, triaged_at = $4
         WHERE facility_id = $1 AND visit_id = $2",
        facility_id,
        visit_id,
        level,
        at
    )
    .execute(c)
    .await?;
    Ok(())
}

pub async fn triages_of(
    c: &mut PgConnection,
    facility_id: Uuid,
    visit_id: Uuid,
) -> sqlx::Result<Vec<TriageRow>> {
    sqlx::query_as!(
        TriageRow,
        "SELECT t.id, t.level, t.note, t.triaged_at, u.display_name AS triaged_by_name
         FROM emergency.triage t
         JOIN iam.user_account u ON u.id = t.triaged_by
         WHERE t.facility_id = $1 AND t.visit_id = $2
         ORDER BY t.triaged_at DESC, t.id DESC",
        facility_id,
        visit_id
    )
    .fetch_all(c)
    .await
}

pub struct DispositionRow<'a> {
    pub disposition: &'a str,
    pub destination: Option<&'a str>,
    pub reason: Option<&'a str>,
    pub time_of_death: Option<OffsetDateTime>,
    pub note: Option<&'a str>,
    pub by: Uuid,
}

/// Records the disposition once; false when it was already recorded.
pub async fn set_disposition(
    c: &mut PgConnection,
    facility_id: Uuid,
    visit_id: Uuid,
    d: &DispositionRow<'_>,
) -> sqlx::Result<bool> {
    let done = sqlx::query!(
        "UPDATE emergency.arrival SET disposition = $3, disposition_at = now(),
                disposition_by = $4, destination = $5, disposition_reason = $6,
                time_of_death = $7, disposition_note = $8
         WHERE facility_id = $1 AND visit_id = $2 AND disposition IS NULL",
        facility_id,
        visit_id,
        d.disposition,
        d.by,
        d.destination,
        d.reason,
        d.time_of_death,
        d.note
    )
    .execute(c)
    .await?;
    Ok(done.rows_affected() == 1)
}
