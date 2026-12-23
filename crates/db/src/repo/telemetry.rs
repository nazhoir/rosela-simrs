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
