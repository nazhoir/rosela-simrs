// SPDX-License-Identifier: AGPL-3.0-or-later
//! User accounts, MFA recovery codes and role grants.

use sqlx::PgConnection;
use time::OffsetDateTime;
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct UserRow {
    pub id: Uuid,
    pub username: String,
    pub display_name: String,
    pub password_hash: String,
    pub is_active: bool,
    pub totp_secret_enc: Option<Vec<u8>>,
    pub mfa_enabled: bool,
    pub totp_enabled: bool,
}

pub async fn count_users(c: &mut PgConnection) -> sqlx::Result<i64> {
    Ok(sqlx::query_scalar!("SELECT count(*) FROM iam.user_account")
        .fetch_one(c)
        .await?
        .unwrap_or(0))
}

pub async fn insert_user(
    c: &mut PgConnection,
    id: Uuid,
    username: &str,
    display_name: &str,
    password_hash: &str,
) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO iam.user_account (id, username, display_name, password_hash)
         VALUES ($1, $2, $3, $4)",
        id,
        username,
        display_name,
        password_hash
    )
    .execute(c)
    .await?;
    Ok(())
}

pub async fn find_user_by_username(
    c: &mut PgConnection,
    username: &str,
) -> sqlx::Result<Option<UserRow>> {
    sqlx::query_as!(
        UserRow,
        "SELECT id, username, display_name, password_hash, is_active, totp_secret_enc, mfa_enabled,
                totp_enabled
         FROM iam.user_account WHERE username = $1",
        username
    )
    .fetch_optional(c)
    .await
}

pub async fn find_user(c: &mut PgConnection, id: Uuid) -> sqlx::Result<Option<UserRow>> {
    sqlx::query_as!(
        UserRow,
        "SELECT id, username, display_name, password_hash, is_active, totp_secret_enc, mfa_enabled,
                totp_enabled
         FROM iam.user_account WHERE id = $1",
        id
    )
    .fetch_optional(c)
    .await
}

/// Stores a pending TOTP secret (MFA stays off until confirmed).
pub async fn set_pending_totp(c: &mut PgConnection, user_id: Uuid, enc: &[u8]) -> sqlx::Result<()> {
    sqlx::query!(
        "UPDATE iam.user_account SET totp_secret_enc = $2 WHERE id = $1 AND NOT totp_enabled",
        user_id,
        enc
    )
    .execute(c)
    .await?;
    Ok(())
}

/// Turns MFA on; with `totp` also marks the pending TOTP secret confirmed.
pub async fn enable_mfa(c: &mut PgConnection, user_id: Uuid, totp: bool) -> sqlx::Result<()> {
    sqlx::query!(
        "UPDATE iam.user_account SET mfa_enabled = true, totp_enabled = totp_enabled OR $2
         WHERE id = $1",
        user_id,
        totp
    )
    .execute(c)
    .await?;
    Ok(())
}

pub async fn replace_recovery_codes(
    c: &mut PgConnection,
    user_id: Uuid,
    code_hashes: &[String],
) -> sqlx::Result<()> {
    sqlx::query!(
        "DELETE FROM iam.mfa_recovery_code WHERE user_id = $1",
        user_id
    )
    .execute(&mut *c)
    .await?;
    for hash in code_hashes {
        sqlx::query!(
            "INSERT INTO iam.mfa_recovery_code (id, user_id, code_hash) VALUES ($1, $2, $3)",
            Uuid::now_v7(),
            user_id,
            hash
        )
        .execute(&mut *c)
        .await?;
    }
    Ok(())
}

/// Marks an unused recovery code as used. Returns true if one matched.
pub async fn consume_recovery_code(
    c: &mut PgConnection,
    user_id: Uuid,
    code_hash: &str,
) -> sqlx::Result<bool> {
    let res = sqlx::query!(
        "UPDATE iam.mfa_recovery_code SET used_at = now()
         WHERE user_id = $1 AND code_hash = $2 AND used_at IS NULL",
        user_id,
        code_hash
    )
    .execute(c)
    .await?;
    Ok(res.rows_affected() == 1)
}

pub async fn grant_role(
    c: &mut PgConnection,
    user_id: Uuid,
    role_code: &str,
    facility_id: Uuid,
) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO iam.user_role (user_id, role_id, facility_id)
         SELECT $1, r.id, $3 FROM iam.role r WHERE r.code = $2
         ON CONFLICT DO NOTHING",
        user_id,
        role_code,
        facility_id
    )
    .execute(c)
    .await?;
    Ok(())
}

pub struct Grant {
    pub facility_id: Uuid,
    pub permission_code: String,
}

/// All permissions of a user, per facility, from every granted role.
pub async fn load_grants(c: &mut PgConnection, user_id: Uuid) -> sqlx::Result<Vec<Grant>> {
    sqlx::query_as!(
        Grant,
        "SELECT DISTINCT ur.facility_id, rp.permission_code
         FROM iam.user_role ur
         JOIN iam.role_permission rp ON rp.role_id = ur.role_id
         JOIN core.facility f ON f.id = ur.facility_id AND f.is_active
         WHERE ur.user_id = $1",
        user_id
    )
    .fetch_all(c)
    .await
}

pub async fn list_permission_codes(c: &mut PgConnection) -> sqlx::Result<Vec<String>> {
    sqlx::query_scalar!("SELECT code FROM iam.permission ORDER BY code")
        .fetch_all(c)
        .await
}

/// Records a sign-in from a device. Returns true when the user has signed in
/// before, but never from this device.
pub async fn note_device(
    c: &mut PgConnection,
    user_id: Uuid,
    device_hash: &str,
    user_agent: Option<&str>,
) -> sqlx::Result<bool> {
    let known: i64 = sqlx::query_scalar!(
        "SELECT count(*) FROM iam.known_device WHERE user_id = $1",
        user_id
    )
    .fetch_one(&mut *c)
    .await?
    .unwrap_or(0);
    let inserted = sqlx::query!(
        "INSERT INTO iam.known_device (user_id, device_hash, user_agent) VALUES ($1, $2, $3)
         ON CONFLICT (user_id, device_hash)
         DO UPDATE SET last_seen_at = now(), user_agent = EXCLUDED.user_agent
         RETURNING (xmax = 0) AS \"inserted!\"",
        user_id,
        device_hash,
        user_agent
    )
    .fetch_one(c)
    .await?
    .inserted;
    Ok(inserted && known > 0)
}

#[derive(Debug, Clone)]
pub struct NotificationRow {
    pub id: Uuid,
    pub kind: String,
    pub details: serde_json::Value,
    pub created_at: OffsetDateTime,
    pub read_at: Option<OffsetDateTime>,
}

pub async fn insert_notification(
    c: &mut PgConnection,
    user_id: Uuid,
    kind: &str,
    details: &serde_json::Value,
) -> sqlx::Result<Uuid> {
    let id = Uuid::now_v7();
    sqlx::query!(
        "INSERT INTO iam.notification (id, user_id, kind, details) VALUES ($1, $2, $3, $4)",
        id,
        user_id,
        kind,
        details
    )
    .execute(c)
    .await?;
    Ok(id)
}

/// The newest notices of a user, unread and read.
pub async fn list_notifications(
    c: &mut PgConnection,
    user_id: Uuid,
    limit: i64,
) -> sqlx::Result<Vec<NotificationRow>> {
    sqlx::query_as!(
        NotificationRow,
        "SELECT id, kind, details, created_at, read_at FROM iam.notification
         WHERE user_id = $1 ORDER BY created_at DESC LIMIT $2",
        user_id,
        limit
    )
    .fetch_all(c)
    .await
}

/// Marks one notice (or, with `None`, every notice) of a user as read.
pub async fn mark_notifications_read(
    c: &mut PgConnection,
    user_id: Uuid,
    id: Option<Uuid>,
) -> sqlx::Result<u64> {
    Ok(sqlx::query!(
        "UPDATE iam.notification SET read_at = now()
         WHERE user_id = $1 AND read_at IS NULL AND ($2::uuid IS NULL OR id = $2)",
        user_id,
        id
    )
    .execute(c)
    .await?
    .rows_affected())
}

#[derive(Debug, Clone)]
pub struct PasskeyRow {
    pub id: Uuid,
    pub credential_id: Vec<u8>,
    pub name: String,
    pub passkey: serde_json::Value,
    pub created_at: OffsetDateTime,
    pub last_used_at: Option<OffsetDateTime>,
}

pub async fn list_passkeys(c: &mut PgConnection, user_id: Uuid) -> sqlx::Result<Vec<PasskeyRow>> {
    sqlx::query_as!(
        PasskeyRow,
        "SELECT id, credential_id, name, passkey, created_at, last_used_at
         FROM iam.passkey WHERE user_id = $1 ORDER BY created_at",
        user_id
    )
    .fetch_all(c)
    .await
}

pub async fn insert_passkey(
    c: &mut PgConnection,
    user_id: Uuid,
    credential_id: &[u8],
    name: &str,
    passkey: &serde_json::Value,
) -> sqlx::Result<PasskeyRow> {
    sqlx::query_as!(
        PasskeyRow,
        "INSERT INTO iam.passkey (id, user_id, credential_id, name, passkey)
         VALUES ($1, $2, $3, $4, $5)
         RETURNING id, credential_id, name, passkey, created_at, last_used_at",
        Uuid::now_v7(),
        user_id,
        credential_id,
        name,
        passkey
    )
    .fetch_one(c)
    .await
}

/// Records a sign-in with a passkey, and its new counter when it changed.
pub async fn touch_passkey(
    c: &mut PgConnection,
    user_id: Uuid,
    credential_id: &[u8],
    passkey: Option<&serde_json::Value>,
) -> sqlx::Result<()> {
    sqlx::query!(
        "UPDATE iam.passkey SET last_used_at = now(), passkey = coalesce($3, passkey)
         WHERE user_id = $1 AND credential_id = $2",
        user_id,
        credential_id,
        passkey
    )
    .execute(c)
    .await?;
    Ok(())
}

/// Deletes one passkey of a user. Returns false when it does not exist.
pub async fn delete_passkey(c: &mut PgConnection, user_id: Uuid, id: Uuid) -> sqlx::Result<bool> {
    Ok(sqlx::query!(
        "DELETE FROM iam.passkey WHERE user_id = $1 AND id = $2",
        user_id,
        id
    )
    .execute(c)
    .await?
    .rows_affected()
        == 1)
}
