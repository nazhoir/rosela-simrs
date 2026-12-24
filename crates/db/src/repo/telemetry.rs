// SPDX-License-Identifier: AGPL-3.0-or-later
//! Registry and statistics settings per facility.

use sqlx::PgConnection;
use time::OffsetDateTime;
use uuid::Uuid;

#[derive(Debug, Clone, Default)]
pub struct SettingRow {
    pub update_check: bool,
    pub register_facility: bool,
    pub public_listing: bool,
    pub basic_stats: bool,
    pub contact_email: Option<String>,
    pub updated_at: Option<OffsetDateTime>,
}

pub async fn get_setting(c: &mut PgConnection, facility_id: Uuid) -> sqlx::Result<SettingRow> {
    let row = sqlx::query!(
        "SELECT update_check, register_facility, public_listing, basic_stats, contact_email, updated_at
         FROM telemetry.facility_setting WHERE facility_id = $1",
        facility_id
    )
    .fetch_optional(c)
    .await?;
    Ok(row
        .map(|r| SettingRow {
            update_check: r.update_check,
            register_facility: r.register_facility,
            public_listing: r.public_listing,
            basic_stats: r.basic_stats,
            contact_email: r.contact_email,
            updated_at: Some(r.updated_at),
        })
        .unwrap_or_default())
}

pub async fn upsert_setting(
    c: &mut PgConnection,
    facility_id: Uuid,
    s: &SettingRow,
    updated_by: Option<Uuid>,
) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO telemetry.facility_setting
            (facility_id, update_check, register_facility, public_listing, basic_stats, contact_email, updated_by)
         VALUES ($1, $2, $3, $4, $5, $6, $7)
         ON CONFLICT (facility_id) DO UPDATE SET
            update_check = EXCLUDED.update_check,
            register_facility = EXCLUDED.register_facility,
            public_listing = EXCLUDED.public_listing,
            basic_stats = EXCLUDED.basic_stats,
            contact_email = EXCLUDED.contact_email,
            updated_by = EXCLUDED.updated_by,
            updated_at = now()",
        facility_id,
        s.update_check,
        s.register_facility,
        s.public_listing,
        s.basic_stats,
        s.contact_email,
        updated_by
    )
    .execute(c)
    .await?;
    Ok(())
}

/// Number of facilities with at least one option turned on.
pub async fn count_consenting(c: &mut PgConnection) -> sqlx::Result<i64> {
    Ok(sqlx::query_scalar!(
        "SELECT count(*) FROM telemetry.facility_setting
         WHERE update_check OR register_facility OR public_listing OR basic_stats"
    )
    .fetch_one(c)
    .await?
    .unwrap_or(0))
}

pub async fn installation_id(c: &mut PgConnection) -> sqlx::Result<Option<Uuid>> {
    sqlx::query_scalar!("SELECT installation_id FROM telemetry.installation")
        .fetch_optional(c)
        .await
}

/// Creates the installation identity if it does not exist yet.
pub async fn ensure_installation(c: &mut PgConnection, signing_key: &[u8]) -> sqlx::Result<Uuid> {
    sqlx::query!(
        "INSERT INTO telemetry.installation (installation_id, signing_key) VALUES ($1, $2)
         ON CONFLICT (singleton) DO NOTHING",
        Uuid::new_v4(),
        signing_key
    )
    .execute(&mut *c)
    .await?;
    sqlx::query_scalar!("SELECT installation_id FROM telemetry.installation")
        .fetch_one(c)
        .await
}

/// Removes the installation identity once no facility consents any more.
pub async fn delete_installation(c: &mut PgConnection) -> sqlx::Result<()> {
    sqlx::query!("DELETE FROM telemetry.installation")
        .execute(c)
        .await?;
    Ok(())
}

// ----- sending ----------------------------------------------------------------------

/// A facility's choices, for the sender (system scope).
#[derive(Debug, Clone)]
pub struct ConsentRow {
    pub facility_id: Uuid,
    pub update_check: bool,
    pub register_facility: bool,
    pub public_listing: bool,
    pub basic_stats: bool,
    pub contact_email: Option<String>,
}

pub async fn list_consents(c: &mut PgConnection) -> sqlx::Result<Vec<ConsentRow>> {
    sqlx::query_as!(
        ConsentRow,
        "SELECT s.facility_id, s.update_check, s.register_facility, s.public_listing,
                s.basic_stats, s.contact_email
         FROM telemetry.facility_setting s
         JOIN core.facility f ON f.id = s.facility_id
         WHERE f.is_active
         ORDER BY s.facility_id"
    )
    .fetch_all(c)
    .await
}

#[derive(Debug, Clone)]
pub struct DeliveryRow {
    pub key: String,
    pub facility_id: Option<Uuid>,
    pub last_sent_at: Option<OffsetDateTime>,
    pub payload_hash: Option<Vec<u8>>,
}

pub async fn deliveries(c: &mut PgConnection) -> sqlx::Result<Vec<DeliveryRow>> {
    sqlx::query_as!(
        DeliveryRow,
        "SELECT key, facility_id, last_sent_at, payload_hash FROM telemetry.delivery"
    )
    .fetch_all(c)
    .await
}

pub async fn record_sent(
    c: &mut PgConnection,
    key: &str,
    facility_id: Option<Uuid>,
    payload_hash: &[u8],
) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO telemetry.delivery (key, facility_id, last_sent_at, payload_hash)
         VALUES ($1, $2, now(), $3)
         ON CONFLICT (key) DO UPDATE SET last_sent_at = now(), payload_hash = $3,
                last_error = NULL, updated_at = now()",
        key,
        facility_id,
        payload_hash
    )
    .execute(c)
    .await?;
    Ok(())
}

pub async fn record_error(
    c: &mut PgConnection,
    key: &str,
    facility_id: Option<Uuid>,
    error: &str,
) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO telemetry.delivery (key, facility_id, last_error)
         VALUES ($1, $2, $3)
         ON CONFLICT (key) DO UPDATE SET last_error = $3, updated_at = now()",
        key,
        facility_id,
        error
    )
    .execute(c)
    .await?;
    Ok(())
}

pub async fn forget_delivery(c: &mut PgConnection, key: &str) -> sqlx::Result<()> {
    sqlx::query!("DELETE FROM telemetry.delivery WHERE key = $1", key)
        .execute(c)
        .await?;
    Ok(())
}

#[derive(Debug, Clone)]
pub struct ReleaseRow {
    pub latest_version: String,
    pub release_url: Option<String>,
    pub security: bool,
    pub checked_at: OffsetDateTime,
}

pub async fn release(c: &mut PgConnection) -> sqlx::Result<Option<ReleaseRow>> {
    sqlx::query_as!(
        ReleaseRow,
        "SELECT latest_version, release_url, security, checked_at FROM telemetry.release"
    )
    .fetch_optional(c)
    .await
}

pub async fn set_release(
    c: &mut PgConnection,
    latest_version: &str,
    release_url: Option<&str>,
    security: bool,
) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO telemetry.release (latest_version, release_url, security)
         VALUES ($1, $2, $3)
         ON CONFLICT (singleton) DO UPDATE SET latest_version = $1, release_url = $2,
                security = $3, checked_at = now()",
        latest_version,
        release_url,
        security
    )
    .execute(c)
    .await?;
    Ok(())
}

/// Users holding a role in a facility.
pub async fn facility_users(c: &mut PgConnection, facility_id: Uuid) -> sqlx::Result<i64> {
    Ok(sqlx::query_scalar!(
        "SELECT count(DISTINCT ur.user_id) FROM iam.user_role ur
         JOIN iam.user_account a ON a.id = ur.user_id
         WHERE ur.facility_id = $1 AND a.is_active",
        facility_id
    )
    .fetch_one(c)
    .await?
    .unwrap_or(0))
}

/// Visits of a facility in the last 30 days.
pub async fn recent_visits(c: &mut PgConnection, facility_id: Uuid) -> sqlx::Result<i64> {
    Ok(sqlx::query_scalar!(
        "SELECT count(*) FROM visit.visit
         WHERE facility_id = $1 AND status <> 'cancelled'
           AND registered_at > now() - interval '30 days'",
        facility_id
    )
    .fetch_one(c)
    .await?
    .unwrap_or(0))
}
