// SPDX-License-Identifier: AGPL-3.0-or-later
//! Bed availability sent to BPJS (Aplicares): settings, class codes and
//! what BPJS knows of each room.

use sqlx::PgConnection;
use time::OffsetDateTime;
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct SettingRow {
    pub enabled: bool,
    pub url: Option<String>,
    /// Encrypted; empty means the VClaim user key.
    pub user_key: Option<Vec<u8>>,
    pub cons_id: String,
    pub secret: Vec<u8>,
    pub vclaim_user_key: Vec<u8>,
    pub ppk_code: String,
}

pub async fn get_setting(
    c: &mut PgConnection,
    facility_id: Uuid,
) -> sqlx::Result<Option<SettingRow>> {
    sqlx::query_as!(
        SettingRow,
        "SELECT aplicares_enabled AS enabled, aplicares_url AS url, aplicares_user_key AS user_key,
                cons_id, secret, user_key AS vclaim_user_key, ppk_code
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
) -> sqlx::Result<bool> {
    let done = sqlx::query!(
        "UPDATE integration.bpjs_setting SET aplicares_enabled = $2, aplicares_url = $3,
                aplicares_user_key = $4, updated_at = now()
         WHERE facility_id = $1",
        facility_id,
        enabled,
        url,
        user_key
    )
    .execute(c)
    .await?;
    Ok(done.rows_affected() == 1)
}

/// True when the facility sends bed availability now.
pub async fn is_enabled(c: &mut PgConnection, facility_id: Uuid) -> sqlx::Result<bool> {
    Ok(sqlx::query_scalar!(
        "SELECT aplicares_enabled FROM integration.bpjs_setting WHERE facility_id = $1",
        facility_id
    )
    .fetch_optional(c)
    .await?
    .unwrap_or(false))
}

/// Class codes set by the facility, as (care class, code).
pub async fn class_codes(
    c: &mut PgConnection,
    facility_id: Uuid,
) -> sqlx::Result<Vec<(String, String)>> {
    let rows = sqlx::query!(
        "SELECT care_class, code FROM integration.aplicares_class WHERE facility_id = $1",
        facility_id
    )
    .fetch_all(c)
    .await?;
    Ok(rows.into_iter().map(|r| (r.care_class, r.code)).collect())
}

pub async fn set_class_code(
    c: &mut PgConnection,
    facility_id: Uuid,
    care_class: &str,
    code: Option<&str>,
) -> sqlx::Result<()> {
    match code {
        Some(code) => {
            sqlx::query!(
                "INSERT INTO integration.aplicares_class (facility_id, care_class, code)
                 VALUES ($1, $2, $3)
                 ON CONFLICT (facility_id, care_class) DO UPDATE SET code = $3",
                facility_id,
                care_class,
                code
            )
            .execute(c)
            .await?;
        }
        None => {
            sqlx::query!(
                "DELETE FROM integration.aplicares_class WHERE facility_id = $1 AND care_class = $2",
                facility_id,
                care_class
            )
            .execute(c)
            .await?;
        }
    }
    Ok(())
}

/// A room with its bed counts and what BPJS has of it.
#[derive(Debug, Clone)]
pub struct RoomState {
    pub room_id: Uuid,
    pub code: String,
    pub name: String,
    pub unit_name: String,
    pub care_class: String,
    pub sex: String,
    pub is_active: bool,
    /// Active beds.
    pub capacity: i64,
    /// Active beds free now.
    pub available: i64,
    pub registered: Option<bool>,
    pub class_code: Option<String>,
    pub status: Option<String>,
    pub sent_capacity: Option<i32>,
    pub sent_available: Option<i32>,
    pub sent_at: Option<OffsetDateTime>,
    pub last_error: Option<String>,
}

pub async fn rooms(c: &mut PgConnection, facility_id: Uuid) -> sqlx::Result<Vec<RoomState>> {
    sqlx::query_as!(
        RoomState,
        r#"SELECT r.id AS room_id, r.code, r.name, u.name AS unit_name, r.care_class, r.sex,
                  r.is_active,
                  (SELECT count(*) FROM inpatient.bed b
                   WHERE b.room_id = r.id AND b.is_active) AS "capacity!",
                  (SELECT count(*) FROM inpatient.bed b
                   WHERE b.room_id = r.id AND b.is_active AND b.status = 'available') AS "available!",
                  a.registered AS "registered?", a.class_code, a.status AS "status?",
                  a.capacity AS sent_capacity, a.available AS sent_available, a.sent_at,
                  a.last_error
           FROM inpatient.room r
           JOIN core.unit u ON u.id = r.unit_id
           LEFT JOIN integration.aplicares_room a ON a.room_id = r.id
           WHERE r.facility_id = $1
           ORDER BY u.code, r.code"#,
        facility_id
    )
    .fetch_all(c)
    .await
}

pub async fn room(
    c: &mut PgConnection,
    facility_id: Uuid,
    room_id: Uuid,
) -> sqlx::Result<Option<RoomState>> {
    sqlx::query_as!(
        RoomState,
        r#"SELECT r.id AS room_id, r.code, r.name, u.name AS unit_name, r.care_class, r.sex,
                  r.is_active,
                  (SELECT count(*) FROM inpatient.bed b
                   WHERE b.room_id = r.id AND b.is_active) AS "capacity!",
                  (SELECT count(*) FROM inpatient.bed b
                   WHERE b.room_id = r.id AND b.is_active AND b.status = 'available') AS "available!",
                  a.registered AS "registered?", a.class_code, a.status AS "status?",
                  a.capacity AS sent_capacity, a.available AS sent_available, a.sent_at,
                  a.last_error
           FROM inpatient.room r
           JOIN core.unit u ON u.id = r.unit_id
           LEFT JOIN integration.aplicares_room a ON a.room_id = r.id
           WHERE r.facility_id = $1 AND r.id = $2"#,
        facility_id,
        room_id
    )
    .fetch_optional(c)
    .await
}

/// Marks a room as waiting to be sent (a bed changed).
pub async fn mark_pending(
    c: &mut PgConnection,
    facility_id: Uuid,
    room_id: Uuid,
) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO integration.aplicares_room (room_id, facility_id) VALUES ($1, $2)
         ON CONFLICT (room_id) DO UPDATE SET status = 'pending', updated_at = now()",
        room_id,
        facility_id
    )
    .execute(c)
    .await?;
    Ok(())
}

pub struct Sent<'a> {
    pub registered: bool,
    pub class_code: Option<&'a str>,
    pub status: &'a str,
    pub capacity: Option<i32>,
    pub available: Option<i32>,
    pub error: Option<&'a str>,
}

pub async fn record(
    c: &mut PgConnection,
    facility_id: Uuid,
    room_id: Uuid,
    s: &Sent<'_>,
) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO integration.aplicares_room (room_id, facility_id, registered, class_code,
                status, capacity, available, sent_at, last_error)
         VALUES ($1, $2, $3, $4, $5, $6, $7, CASE WHEN $5 IN ('sent', 'deleted') THEN now() END, $8)
         ON CONFLICT (room_id) DO UPDATE SET registered = $3, class_code = $4, status = $5,
                capacity = coalesce($6, aplicares_room.capacity),
                available = coalesce($7, aplicares_room.available),
                sent_at = CASE WHEN $5 IN ('sent', 'deleted') THEN now()
                               ELSE aplicares_room.sent_at END,
                last_error = $8, updated_at = now()",
        room_id,
        facility_id,
        s.registered,
        s.class_code,
        s.status,
        s.capacity,
        s.available,
        s.error
    )
    .execute(c)
    .await?;
    Ok(())
}

/// Beds per care class of active rooms, for availability displays.
#[derive(Debug, Clone)]
pub struct ClassCount {
    pub care_class: String,
    pub capacity: i64,
    pub available: i64,
    pub occupied: i64,
}

pub async fn class_counts(
    c: &mut PgConnection,
    facility_id: Uuid,
) -> sqlx::Result<Vec<ClassCount>> {
    sqlx::query_as!(
        ClassCount,
        r#"SELECT r.care_class,
                  count(*) AS "capacity!",
                  count(*) FILTER (WHERE b.status = 'available') AS "available!",
                  count(*) FILTER (WHERE b.status = 'occupied') AS "occupied!"
           FROM inpatient.bed b
           JOIN inpatient.room r ON r.id = b.room_id
           WHERE b.facility_id = $1 AND b.is_active AND r.is_active
           GROUP BY r.care_class
           ORDER BY r.care_class"#,
        facility_id
    )
    .fetch_all(c)
    .await
}
