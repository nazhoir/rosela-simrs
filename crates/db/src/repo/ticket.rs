// SPDX-License-Identifier: AGPL-3.0-or-later
//! Queue numbers of service units (cashier, pharmacy, laboratory).

use sqlx::PgConnection;
use time::{Date, OffsetDateTime};
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct TicketRow {
    pub id: Uuid,
    pub facility_id: Uuid,
    pub unit_id: Uuid,
    pub unit_name: String,
    pub unit_call_voice: String,
    pub ticket_date: Date,
    pub number: i32,
    pub code: String,
    pub visit_id: Option<Uuid>,
    /// Name of the visit's patient, when the ticket belongs to a visit.
    pub patient_name: Option<String>,
    pub mrn: Option<String>,
    pub status: String,
    pub counter: Option<String>,
    pub call_count: i32,
    pub source: String,
    pub issued_at: OffsetDateTime,
    pub called_at: Option<OffsetDateTime>,
    pub served_at: Option<OffsetDateTime>,
}

pub struct NewTicket<'a> {
    pub id: Uuid,
    pub facility_id: Uuid,
    pub unit_id: Uuid,
    pub ticket_date: Date,
    pub number: i32,
    pub code: &'a str,
    pub visit_id: Option<Uuid>,
    pub source: &'a str,
    pub issued_by: Option<Uuid>,
    pub issued_device: Option<Uuid>,
}

pub async fn insert(c: &mut PgConnection, t: &NewTicket<'_>) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO visit.service_ticket
             (id, facility_id, unit_id, ticket_date, number, code, visit_id, source, issued_by,
              issued_device)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)",
        t.id,
        t.facility_id,
        t.unit_id,
        t.ticket_date,
        t.number,
        t.code,
        t.visit_id,
        t.source,
        t.issued_by,
        t.issued_device
    )
    .execute(c)
    .await?;
    Ok(())
}

/// Tickets of a day, in number order; of one unit when given.
pub async fn list_day(
    c: &mut PgConnection,
    facility_id: Uuid,
    day: Date,
    unit_id: Option<Uuid>,
) -> sqlx::Result<Vec<TicketRow>> {
    sqlx::query_as!(
        TicketRow,
        r#"SELECT t.id, t.facility_id, t.unit_id, u.name AS unit_name,
                  u.call_voice AS unit_call_voice, t.ticket_date, t.number, t.code, t.visit_id,
                  p.full_name AS "patient_name?", p.mrn AS "mrn?", t.status, t.counter,
                  t.call_count, t.source, t.issued_at, t.called_at, t.served_at
           FROM visit.service_ticket t
           JOIN core.unit u ON u.id = t.unit_id
           LEFT JOIN visit.visit v ON v.id = t.visit_id
           LEFT JOIN patient.patient p ON p.id = v.patient_id
           WHERE t.facility_id = $1 AND t.ticket_date = $2
             AND ($3::uuid IS NULL OR t.unit_id = $3)
           ORDER BY t.unit_id, t.number"#,
        facility_id,
        day,
        unit_id
    )
    .fetch_all(c)
    .await
}

pub async fn get(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Uuid,
) -> sqlx::Result<Option<TicketRow>> {
    sqlx::query_as!(
        TicketRow,
        r#"SELECT t.id, t.facility_id, t.unit_id, u.name AS unit_name,
                  u.call_voice AS unit_call_voice, t.ticket_date, t.number, t.code, t.visit_id,
                  p.full_name AS "patient_name?", p.mrn AS "mrn?", t.status, t.counter,
                  t.call_count, t.source, t.issued_at, t.called_at, t.served_at
           FROM visit.service_ticket t
           JOIN core.unit u ON u.id = t.unit_id
           LEFT JOIN visit.visit v ON v.id = t.visit_id
           LEFT JOIN patient.patient p ON p.id = v.patient_id
           WHERE t.facility_id = $1 AND t.id = $2"#,
        facility_id,
        id
    )
    .fetch_optional(c)
    .await
}

/// Locks the next ticket to call of a unit today: the first waiting one.
pub async fn lock_next(
    c: &mut PgConnection,
    facility_id: Uuid,
    unit_id: Uuid,
    day: Date,
) -> sqlx::Result<Option<Uuid>> {
    sqlx::query_scalar!(
        "SELECT id FROM visit.service_ticket
         WHERE facility_id = $1 AND unit_id = $2 AND ticket_date = $3 AND status = 'waiting'
         ORDER BY number LIMIT 1
         FOR UPDATE SKIP LOCKED",
        facility_id,
        unit_id,
        day
    )
    .fetch_optional(c)
    .await
}

/// Calls a ticket (again) to a counter. Only a waiting, called or skipped
/// ticket can be called.
pub async fn call(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Uuid,
    counter: Option<&str>,
    by: Uuid,
) -> sqlx::Result<bool> {
    Ok(sqlx::query!(
        "UPDATE visit.service_ticket
         SET status = 'called', counter = COALESCE($3, counter), call_count = call_count + 1,
             called_at = now(), called_by = $4
         WHERE facility_id = $1 AND id = $2 AND status IN ('waiting', 'called', 'skipped')",
        facility_id,
        id,
        counter,
        by
    )
    .execute(c)
    .await?
    .rows_affected()
        == 1)
}

/// Skips a called ticket (nobody came) or marks it served.
pub async fn finish(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Uuid,
    status: &str,
) -> sqlx::Result<bool> {
    Ok(sqlx::query!(
        "UPDATE visit.service_ticket
         SET status = $3, served_at = CASE WHEN $3 = 'served' THEN now() ELSE served_at END
         WHERE facility_id = $1 AND id = $2 AND status = 'called'",
        facility_id,
        id,
        status
    )
    .execute(c)
    .await?
    .rows_affected()
        == 1)
}
