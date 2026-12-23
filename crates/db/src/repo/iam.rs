// SPDX-License-Identifier: AGPL-3.0-or-later
//! User accounts, MFA recovery codes and role grants.

use sqlx::PgConnection;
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
        "SELECT id, username, display_name, password_hash, is_active, totp_secret_enc, mfa_enabled
         FROM iam.user_account WHERE username = $1",
        username
    )
    .fetch_optional(c)
    .await
}

pub async fn find_user(c: &mut PgConnection, id: Uuid) -> sqlx::Result<Option<UserRow>> {
    sqlx::query_as!(
        UserRow,
        "SELECT id, username, display_name, password_hash, is_active, totp_secret_enc, mfa_enabled
         FROM iam.user_account WHERE id = $1",
        id
    )
    .fetch_optional(c)
    .await
}

/// Stores a pending TOTP secret (MFA stays off until confirmed).
pub async fn set_pending_totp(c: &mut PgConnection, user_id: Uuid, enc: &[u8]) -> sqlx::Result<()> {
    sqlx::query!(
        "UPDATE iam.user_account SET totp_secret_enc = $2 WHERE id = $1 AND NOT mfa_enabled",
        user_id,
        enc
    )
    .execute(c)
    .await?;
    Ok(())
}

pub async fn enable_mfa(c: &mut PgConnection, user_id: Uuid) -> sqlx::Result<()> {
    sqlx::query!(
        "UPDATE iam.user_account SET mfa_enabled = true WHERE id = $1",
        user_id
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
