// SPDX-License-Identifier: AGPL-3.0-or-later
//! Outpatient visits and the queue numbers of each unit per day.

use sqlx::PgConnection;
use time::{Date, OffsetDateTime};
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct NewVisit {
    pub id: Uuid,
    pub facility_id: Uuid,
    pub patient_id: Uuid,
    pub unit_id: Uuid,
    pub practitioner_id: Option<Uuid>,
    pub schedule_id: Option<Uuid>,
    pub visit_date: Date,
    pub payer: String,
    pub queue_number: i32,
    pub queue_code: String,
    pub source: String,
    pub registered_by: Option<Uuid>,
    pub registered_device: Option<Uuid>,
}

/// Takes the next queue number of a unit for a day. The counter row stays
/// locked until the transaction ends.
pub async fn next_queue_number(
    c: &mut PgConnection,
    facility_id: Uuid,
    unit_id: Uuid,
    day: Date,
) -> sqlx::Result<i32> {
    sqlx::query_scalar!(
        "INSERT INTO visit.queue_counter (facility_id, unit_id, visit_date, last_value)
         VALUES ($1, $2, $3, 1)
         ON CONFLICT (facility_id, unit_id, visit_date)
         DO UPDATE SET last_value = visit.queue_counter.last_value + 1
         RETURNING last_value",
        facility_id,
        unit_id,
        day
    )
    .fetch_one(c)
    .await
}

pub async fn insert(c: &mut PgConnection, v: &NewVisit) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO visit.visit (id, facility_id, patient_id, unit_id, practitioner_id,
                schedule_id, visit_date, payer, queue_number, queue_code, source,
                registered_by, registered_device)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13)",
        v.id,
        v.facility_id,
        v.patient_id,
        v.unit_id,
        v.practitioner_id,
        v.schedule_id,
        v.visit_date,
        v.payer,
        v.queue_number,
        v.queue_code,
        v.source,
        v.registered_by,
        v.registered_device
    )
    .execute(c)
    .await?;
    Ok(())
}

/// A visit with what the queue screens show about it.
#[derive(Debug, Clone)]
pub struct VisitView {
    pub id: Uuid,
    pub facility_id: Uuid,
    pub patient_id: Uuid,
    pub mrn: String,
    pub patient_name: String,
    pub sex: String,
    pub birth_date: Date,
    pub unit_id: Uuid,
    pub unit_name: String,
    /// Where the unit's calls are said (`devices`, `workstation`, `both`).
    pub unit_call_voice: String,
    pub practitioner_id: Option<Uuid>,
    pub practitioner_name: Option<String>,
    pub schedule_id: Option<Uuid>,
    pub visit_date: Date,
    pub payer: String,
    pub queue_number: i32,
    pub queue_code: String,
    pub status: String,
    pub source: String,
    pub registered_at: OffsetDateTime,
    pub called_at: Option<OffsetDateTime>,
    pub call_count: i32,
    pub exam_started_at: Option<OffsetDateTime>,
    pub finished_at: Option<OffsetDateTime>,
    pub cancelled_reason: Option<String>,
}

/// Locks a visit until the transaction ends, for changes that must not
/// overlap (two triage entries at the same moment).
pub async fn lock(c: &mut PgConnection, facility_id: Uuid, id: Uuid) -> sqlx::Result<bool> {
    Ok(sqlx::query_scalar!(
        "SELECT id FROM visit.visit WHERE facility_id = $1 AND id = $2 FOR UPDATE",
        facility_id,
        id
    )
    .fetch_optional(c)
    .await?
    .is_some())
}

pub async fn get(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Uuid,
) -> sqlx::Result<Option<VisitView>> {
    Ok(get_many(c, facility_id, &[id]).await?.pop())
}

/// Reads `VisitView`: the columns and tables every query of it shares, then the
/// rest of the query.
macro_rules! select_visit {
    ($rest:literal, $($arg:expr),+ $(,)?) => {
        sqlx::query_as!(
            VisitView,
            "SELECT v.id, v.facility_id, v.patient_id, p.mrn, p.full_name AS patient_name, p.sex,
                p.birth_date, v.unit_id, u.name AS unit_name, u.call_voice AS unit_call_voice, v.practitioner_id,
                e.full_name AS \"practitioner_name?\", v.schedule_id, v.visit_date, v.payer,
                v.queue_number, v.queue_code, v.status, v.source, v.registered_at, v.called_at,
                v.call_count, v.exam_started_at, v.finished_at, v.cancelled_reason
         FROM visit.visit v
         JOIN patient.patient p ON p.id = v.patient_id
         JOIN core.unit u ON u.id = v.unit_id
         LEFT JOIN core.employee e ON e.id = v.practitioner_id" + $rest,
            $($arg),+
        )
    };
}

/// The visits with these ids, in no particular order.
pub async fn get_many(
    c: &mut PgConnection,
    facility_id: Uuid,
    ids: &[Uuid],
) -> sqlx::Result<Vec<VisitView>> {
    select_visit!(
        "
         WHERE v.facility_id = $1 AND v.id = ANY($2)",
        facility_id,
        ids
    )
    .fetch_all(c)
    .await
}

/// Visits of one day, optionally of one unit and one practitioner, in
/// queue order.
pub async fn list_day(
    c: &mut PgConnection,
    facility_id: Uuid,
    day: Date,
    unit_id: Option<Uuid>,
    practitioner_id: Option<Uuid>,
) -> sqlx::Result<Vec<VisitView>> {
    select_visit!(
        "
         WHERE v.facility_id = $1 AND v.visit_date = $2
           AND ($3::uuid IS NULL OR v.unit_id = $3)
           AND ($4::uuid IS NULL OR v.practitioner_id = $4)
         ORDER BY u.name, v.queue_number",
        facility_id,
        day,
        unit_id,
        practitioner_id
    )
    .fetch_all(c)
    .await
}

/// Locks the next visit to call: the first that is ready for the doctor,
/// otherwise the first that is waiting. Visits another call holds are passed
/// over.
pub async fn lock_next(
    c: &mut PgConnection,
    facility_id: Uuid,
    unit_id: Uuid,
    day: Date,
    practitioner_id: Option<Uuid>,
) -> sqlx::Result<Option<Uuid>> {
    sqlx::query_scalar!(
        "SELECT id FROM visit.visit
         WHERE facility_id = $1 AND unit_id = $2 AND visit_date = $3
           AND ($4::uuid IS NULL OR practitioner_id = $4)
           AND status IN ('ready', 'waiting')
         ORDER BY status = 'ready' DESC, queue_number LIMIT 1
         FOR UPDATE SKIP LOCKED",
        facility_id,
        unit_id,
        day,
        practitioner_id
    )
    .fetch_optional(c)
    .await
}

/// The latest visits of a patient, newest first.
pub async fn list_for_patient(
    c: &mut PgConnection,
    facility_id: Uuid,
    patient_id: Uuid,
    limit: i64,
) -> sqlx::Result<Vec<VisitView>> {
    select_visit!(
        "
         WHERE v.facility_id = $1 AND v.patient_id = $2
         ORDER BY v.registered_at DESC
         LIMIT $3",
        facility_id,
        patient_id,
        limit
    )
    .fetch_all(c)
    .await
}

/// True when the patient already has an open visit at the unit that day.
pub async fn has_open_visit(
    c: &mut PgConnection,
    patient_id: Uuid,
    unit_id: Uuid,
    day: Date,
) -> sqlx::Result<bool> {
    sqlx::query_scalar!(
        r#"SELECT EXISTS (SELECT 1 FROM visit.visit
            WHERE patient_id = $1 AND unit_id = $2 AND visit_date = $3
              AND status NOT IN ('cancelled', 'skipped')) AS "exists!""#,
        patient_id,
        unit_id,
        day
    )
    .fetch_one(c)
    .await
}

/// Counts the visits of a schedule on a day that hold a place in its quota.
pub async fn count_on_schedule(
    c: &mut PgConnection,
    schedule_id: Uuid,
    day: Date,
) -> sqlx::Result<i64> {
    sqlx::query_scalar!(
        r#"SELECT (SELECT count(*) FROM visit.visit
                   WHERE schedule_id = $1 AND visit_date = $2 AND status <> 'cancelled')
                + (SELECT count(*) FROM visit.appointment
                   WHERE schedule_id = $1 AND day = $2 AND status = 'booked') AS "n!""#,
        schedule_id,
        day
    )
    .fetch_one(c)
    .await
}

/// Moves a visit to a new status, setting the timestamp that goes with it.
/// `expected` guards against two people moving the same visit at once.
pub async fn set_status(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Uuid,
    expected: &str,
    status: &str,
    cancelled_reason: Option<&str>,
) -> sqlx::Result<bool> {
    let done = sqlx::query!(
        "UPDATE visit.visit SET
            status = $4,
            called_at = CASE WHEN $4 = 'called' THEN now() ELSE called_at END,
            call_count = call_count + CASE WHEN $4 = 'called' THEN 1 ELSE 0 END,
            exam_started_at = CASE WHEN $4 = 'in_exam' THEN coalesce(exam_started_at, now()) ELSE exam_started_at END,
            finished_at = CASE WHEN $4 = 'finished' THEN now() ELSE finished_at END,
            cancelled_reason = CASE WHEN $4 = 'cancelled' THEN $5 ELSE cancelled_reason END
         WHERE facility_id = $1 AND id = $2 AND status = $3",
        facility_id,
        id,
        expected,
        status,
        cancelled_reason
    )
    .execute(c)
    .await?;
    Ok(done.rows_affected() == 1)
}

/// Sets the doctor in charge of a visit that has none yet.
pub async fn set_practitioner_if_empty(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Uuid,
    practitioner_id: Uuid,
) -> sqlx::Result<()> {
    sqlx::query!(
        "UPDATE visit.visit SET practitioner_id = $3
         WHERE facility_id = $1 AND id = $2 AND practitioner_id IS NULL",
        facility_id,
        id,
        practitioner_id
    )
    .execute(c)
    .await?;
    Ok(())
}

/// Moves an open visit to another unit and doctor in charge: an inpatient
/// who changes ward or attending doctor.
pub async fn set_unit_and_practitioner(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Uuid,
    unit_id: Uuid,
    practitioner_id: Uuid,
) -> sqlx::Result<()> {
    sqlx::query!(
        "UPDATE visit.visit SET unit_id = $3, practitioner_id = $4
         WHERE facility_id = $1 AND id = $2",
        facility_id,
        id,
        unit_id,
        practitioner_id
    )
    .execute(c)
    .await?;
    Ok(())
}
