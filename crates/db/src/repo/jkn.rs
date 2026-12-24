// SPDX-License-Identifier: AGPL-3.0-or-later
//! The Mobile JKN online queue: its settings, the queue entry of each JKN
//! visit, and the lookups Mobile JKN's calls need.

use sqlx::PgConnection;
use time::{Date, Time};
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct AntreanSetting {
    pub facility_id: Uuid,
    pub antrean_enabled: bool,
    pub antrean_url: Option<String>,
    pub antrean_user_key: Option<Vec<u8>>,
    pub ws_username: Option<String>,
    pub ws_password_hash: Option<String>,
    pub cons_id: String,
    pub secret: Vec<u8>,
    pub ppk_code: String,
}

pub async fn get_setting(
    c: &mut PgConnection,
    facility_id: Uuid,
) -> sqlx::Result<Option<AntreanSetting>> {
    sqlx::query_as!(
        AntreanSetting,
        "SELECT facility_id, antrean_enabled, antrean_url, antrean_user_key, ws_username,
                ws_password_hash, cons_id, secret, ppk_code
         FROM integration.bpjs_setting WHERE facility_id = $1",
        facility_id
    )
    .fetch_optional(c)
    .await
}

pub async fn save_setting(
    c: &mut PgConnection,
    facility_id: Uuid,
    enabled: bool,
    url: Option<&str>,
    user_key: Option<&[u8]>,
    ws_username: Option<&str>,
    ws_password_hash: Option<&str>,
) -> sqlx::Result<bool> {
    let done = sqlx::query!(
        "UPDATE integration.bpjs_setting SET antrean_enabled = $2, antrean_url = $3,
                antrean_user_key = $4, ws_username = $5, ws_password_hash = $6, updated_at = now()
         WHERE facility_id = $1",
        facility_id,
        enabled,
        url,
        user_key,
        ws_username,
        ws_password_hash
    )
    .execute(c)
    .await?;
    Ok(done.rows_affected() == 1)
}

#[derive(Debug, Clone)]
pub struct QueueRow {
    pub visit_id: Uuid,
    pub facility_id: Uuid,
    pub booking_code: String,
    pub origin: String,
    pub status: String,
    pub card_number: Option<String>,
    pub nik: Option<String>,
    pub phone: Option<String>,
    pub referral_number: Option<String>,
    pub visit_kind: i16,
    pub last_task: i16,
    pub sent_task: i16,
    pub problem: Option<String>,
}

pub async fn insert(c: &mut PgConnection, q: &QueueRow) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO integration.jkn_queue (visit_id, facility_id, booking_code, origin, status,
                card_number, nik, phone, referral_number, visit_kind, last_task, sent_task)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12)
         ON CONFLICT (visit_id) DO UPDATE SET card_number = $6, nik = $7, phone = $8,
                referral_number = $9, visit_kind = $10, updated_at = now()",
        q.visit_id,
        q.facility_id,
        q.booking_code,
        q.origin,
        q.status,
        q.card_number,
        q.nik,
        q.phone,
        q.referral_number,
        q.visit_kind,
        q.last_task,
        q.sent_task
    )
    .execute(c)
    .await?;
    Ok(())
}

pub async fn get(
    c: &mut PgConnection,
    facility_id: Uuid,
    visit_id: Uuid,
) -> sqlx::Result<Option<QueueRow>> {
    sqlx::query_as!(
        QueueRow,
        "SELECT visit_id, facility_id, booking_code, origin, status, card_number, nik, phone,
                referral_number, visit_kind, last_task, sent_task, problem
         FROM integration.jkn_queue WHERE facility_id = $1 AND visit_id = $2",
        facility_id,
        visit_id
    )
    .fetch_optional(c)
    .await
}

pub async fn by_booking(
    c: &mut PgConnection,
    facility_id: Uuid,
    code: &str,
) -> sqlx::Result<Option<QueueRow>> {
    sqlx::query_as!(
        QueueRow,
        "SELECT visit_id, facility_id, booking_code, origin, status, card_number, nik, phone,
                referral_number, visit_kind, last_task, sent_task, problem
         FROM integration.jkn_queue WHERE facility_id = $1 AND booking_code = $2",
        facility_id,
        code
    )
    .fetch_optional(c)
    .await
}

/// Raises the highest queued task; false when it was already that high.
pub async fn raise_task(
    c: &mut PgConnection,
    facility_id: Uuid,
    visit_id: Uuid,
    task: i16,
) -> sqlx::Result<bool> {
    let done = sqlx::query!(
        "UPDATE integration.jkn_queue SET last_task = $3, updated_at = now()
         WHERE facility_id = $1 AND visit_id = $2 AND last_task < $3 AND status <> 'cancelled'",
        facility_id,
        visit_id,
        task
    )
    .execute(c)
    .await?;
    Ok(done.rows_affected() == 1)
}

pub async fn mark(
    c: &mut PgConnection,
    facility_id: Uuid,
    visit_id: Uuid,
    status: &str,
    sent_task: Option<i16>,
    problem: Option<&str>,
) -> sqlx::Result<()> {
    sqlx::query!(
        "UPDATE integration.jkn_queue SET status = $3,
                sent_task = GREATEST(sent_task, coalesce($4, sent_task)), problem = $5,
                updated_at = now()
         WHERE facility_id = $1 AND visit_id = $2",
        facility_id,
        visit_id,
        status,
        sent_task,
        problem
    )
    .execute(c)
    .await?;
    Ok(())
}

#[derive(Debug, Clone)]
pub struct Named {
    pub id: Uuid,
    pub name: String,
}

pub async fn unit_by_poli(
    c: &mut PgConnection,
    facility_id: Uuid,
    code: &str,
) -> sqlx::Result<Option<Named>> {
    sqlx::query_as!(
        Named,
        "SELECT u.id, u.name FROM integration.bpjs_poli b JOIN core.unit u ON u.id = b.unit_id
         WHERE b.facility_id = $1 AND b.poli_code = $2 AND u.is_active AND u.kind = 'outpatient'",
        facility_id,
        code
    )
    .fetch_optional(c)
    .await
}

pub async fn doctor_by_dpjp(
    c: &mut PgConnection,
    facility_id: Uuid,
    code: &str,
) -> sqlx::Result<Option<Named>> {
    sqlx::query_as!(
        Named,
        "SELECT e.id, e.full_name AS name FROM integration.bpjs_doctor b
         JOIN core.employee e ON e.id = b.employee_id
         WHERE b.facility_id = $1 AND b.dpjp_code = $2 AND e.is_active",
        facility_id,
        code
    )
    .fetch_optional(c)
    .await
}

#[derive(Debug, Clone)]
pub struct Slot {
    pub id: Uuid,
    pub starts_at: Time,
    pub ends_at: Time,
    pub quota: Option<i32>,
}

/// Active schedules of a doctor in a unit on a weekday (1 Monday ... 7).
pub async fn slots(
    c: &mut PgConnection,
    facility_id: Uuid,
    unit_id: Uuid,
    employee_id: Uuid,
    weekday: i16,
) -> sqlx::Result<Vec<Slot>> {
    sqlx::query_as!(
        Slot,
        "SELECT id, starts_at, ends_at, quota FROM core.practice_schedule
         WHERE facility_id = $1 AND unit_id = $2 AND employee_id = $3 AND weekday = $4
           AND is_active
         ORDER BY starts_at",
        facility_id,
        unit_id,
        employee_id,
        weekday
    )
    .fetch_all(c)
    .await
}

#[derive(Debug, Clone)]
pub struct Tally {
    pub total: i64,
    /// Waiting, ready, called or skipped: not yet with the doctor.
    pub waiting: i64,
    /// The queue code with the doctor or called last.
    pub called: Option<String>,
}

pub async fn tally(c: &mut PgConnection, schedule_id: Uuid, day: Date) -> sqlx::Result<Tally> {
    sqlx::query_as!(
        Tally,
        r#"SELECT count(*) FILTER (WHERE status <> 'cancelled') AS "total!",
                  count(*) FILTER (WHERE status IN ('waiting', 'ready', 'called', 'skipped')) AS "waiting!",
                  (SELECT queue_code FROM visit.visit w
                   WHERE w.schedule_id = $1 AND w.visit_date = $2
                     AND w.status IN ('called', 'in_exam', 'finished')
                   ORDER BY coalesce(w.called_at, w.exam_started_at) DESC NULLS LAST, w.queue_number DESC
                   LIMIT 1) AS "called?"
           FROM visit.visit WHERE schedule_id = $1 AND visit_date = $2"#,
        schedule_id,
        day
    )
    .fetch_one(c)
    .await
}

/// Visits ahead of a queue number on the same schedule and day that are
/// not yet with the doctor.
pub async fn ahead(
    c: &mut PgConnection,
    schedule_id: Uuid,
    day: Date,
    number: i32,
) -> sqlx::Result<i64> {
    sqlx::query_scalar!(
        r#"SELECT count(*) AS "n!" FROM visit.visit
           WHERE schedule_id = $1 AND visit_date = $2 AND queue_number < $3
             AND status IN ('waiting', 'ready', 'called', 'skipped')"#,
        schedule_id,
        day,
        number
    )
    .fetch_one(c)
    .await
}
