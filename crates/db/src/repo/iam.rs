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
    pub must_change_password: bool,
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
                totp_enabled, must_change_password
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
                totp_enabled, must_change_password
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

// ----- user and role management --------------------------------------------

#[derive(Debug, Clone)]
pub struct FacilityUserRow {
    pub id: Uuid,
    pub username: String,
    pub display_name: String,
    pub is_active: bool,
    pub mfa_enabled: bool,
    pub must_change_password: bool,
    pub last_login_at: Option<OffsetDateTime>,
    pub created_at: OffsetDateTime,
}

/// Reads `FacilityUserRow`: the columns and tables every query of it shares, then the
/// rest of the query.
macro_rules! select_facility_user {
    ($rest:literal, $($arg:expr),+ $(,)?) => {
        sqlx::query_as!(
            FacilityUserRow,
            "SELECT u.id, u.username, u.display_name, u.is_active, u.mfa_enabled,
                u.must_change_password, u.last_login_at, u.created_at
         FROM iam.user_account u" + $rest,
            $($arg),+
        )
    };
}

/// Users holding at least one role in the facility.
pub async fn list_facility_users(
    c: &mut PgConnection,
    facility_id: Uuid,
) -> sqlx::Result<Vec<FacilityUserRow>> {
    select_facility_user!(
        "
         WHERE EXISTS (SELECT 1 FROM iam.user_role ur WHERE ur.user_id = u.id AND ur.facility_id = $1)
         ORDER BY u.display_name, u.username",
        facility_id
    )
    .fetch_all(c)
    .await
}

pub async fn find_facility_user(
    c: &mut PgConnection,
    facility_id: Uuid,
    user_id: Uuid,
) -> sqlx::Result<Option<FacilityUserRow>> {
    select_facility_user!(
        "
         WHERE u.id = $2
           AND EXISTS (SELECT 1 FROM iam.user_role ur WHERE ur.user_id = u.id AND ur.facility_id = $1)",
        facility_id,
        user_id
    )
    .fetch_optional(c)
    .await
}

pub struct UserRoleRow {
    pub user_id: Uuid,
    pub role_id: Uuid,
}

/// Role grants in a facility, for every user.
pub async fn list_user_roles(
    c: &mut PgConnection,
    facility_id: Uuid,
) -> sqlx::Result<Vec<UserRoleRow>> {
    sqlx::query_as!(
        UserRoleRow,
        "SELECT user_id, role_id FROM iam.user_role WHERE facility_id = $1",
        facility_id
    )
    .fetch_all(c)
    .await
}

/// Facilities in which the user holds any role.
pub async fn user_facilities(c: &mut PgConnection, user_id: Uuid) -> sqlx::Result<Vec<Uuid>> {
    sqlx::query_scalar!(
        "SELECT DISTINCT facility_id FROM iam.user_role WHERE user_id = $1",
        user_id
    )
    .fetch_all(c)
    .await
}

/// Replaces the user's roles in one facility.
pub async fn set_user_roles(
    c: &mut PgConnection,
    user_id: Uuid,
    facility_id: Uuid,
    role_ids: &[Uuid],
) -> sqlx::Result<()> {
    sqlx::query!(
        "DELETE FROM iam.user_role WHERE user_id = $1 AND facility_id = $2",
        user_id,
        facility_id
    )
    .execute(&mut *c)
    .await?;
    sqlx::query!(
        "INSERT INTO iam.user_role (user_id, role_id, facility_id)
         SELECT $1, unnest($3::uuid[]), $2",
        user_id,
        facility_id,
        role_ids
    )
    .execute(c)
    .await?;
    Ok(())
}

/// Active users other than `except` who hold `permission` in the facility.
pub async fn count_holders(
    c: &mut PgConnection,
    facility_id: Uuid,
    permission: &str,
    except: Uuid,
) -> sqlx::Result<i64> {
    sqlx::query_scalar!(
        r#"SELECT count(DISTINCT u.id) AS "n!"
           FROM iam.user_account u
           JOIN iam.user_role ur ON ur.user_id = u.id AND ur.facility_id = $1
           JOIN iam.role_permission rp ON rp.role_id = ur.role_id AND rp.permission_code = $2
           WHERE u.is_active AND u.id <> $3"#,
        facility_id,
        permission,
        except
    )
    .fetch_one(c)
    .await
}

/// Sets a new password hash. `must_change` makes the next sign-in ask for
/// a new one (after an admin reset).
pub async fn set_password(
    c: &mut PgConnection,
    user_id: Uuid,
    hash: &str,
    must_change: bool,
) -> sqlx::Result<()> {
    sqlx::query!(
        "UPDATE iam.user_account
         SET password_hash = $2, password_changed_at = now(), must_change_password = $3
         WHERE id = $1",
        user_id,
        hash,
        must_change
    )
    .execute(c)
    .await?;
    Ok(())
}

pub async fn set_user_active(
    c: &mut PgConnection,
    user_id: Uuid,
    active: bool,
) -> sqlx::Result<()> {
    sqlx::query!(
        "UPDATE iam.user_account SET is_active = $2 WHERE id = $1",
        user_id,
        active
    )
    .execute(c)
    .await?;
    Ok(())
}

pub async fn set_display_name(c: &mut PgConnection, user_id: Uuid, name: &str) -> sqlx::Result<()> {
    sqlx::query!(
        "UPDATE iam.user_account SET display_name = $2 WHERE id = $1",
        user_id,
        name
    )
    .execute(c)
    .await?;
    Ok(())
}

pub async fn touch_last_login(c: &mut PgConnection, user_id: Uuid) -> sqlx::Result<()> {
    sqlx::query!(
        "UPDATE iam.user_account SET last_login_at = now() WHERE id = $1",
        user_id
    )
    .execute(c)
    .await?;
    Ok(())
}

#[derive(Debug, Clone)]
pub struct RoleRow {
    pub id: Uuid,
    pub code: String,
    pub name: String,
    pub is_system: bool,
    pub facility_id: Option<Uuid>,
}

/// System roles and the facility's own roles.
pub async fn list_roles(c: &mut PgConnection, facility_id: Uuid) -> sqlx::Result<Vec<RoleRow>> {
    sqlx::query_as!(
        RoleRow,
        "SELECT id, code, name, is_system, facility_id FROM iam.role
         WHERE facility_id IS NULL OR facility_id = $1
         ORDER BY is_system DESC, name",
        facility_id
    )
    .fetch_all(c)
    .await
}

pub struct RolePermissionRow {
    pub role_id: Uuid,
    pub permission_code: String,
}

pub async fn list_role_permissions(
    c: &mut PgConnection,
    facility_id: Uuid,
) -> sqlx::Result<Vec<RolePermissionRow>> {
    sqlx::query_as!(
        RolePermissionRow,
        "SELECT rp.role_id, rp.permission_code
         FROM iam.role_permission rp JOIN iam.role r ON r.id = rp.role_id
         WHERE r.facility_id IS NULL OR r.facility_id = $1
         ORDER BY rp.permission_code",
        facility_id
    )
    .fetch_all(c)
    .await
}

pub async fn insert_role(
    c: &mut PgConnection,
    id: Uuid,
    code: &str,
    name: &str,
    facility_id: Uuid,
) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO iam.role (id, code, name, is_system, facility_id) VALUES ($1, $2, $3, false, $4)",
        id,
        code,
        name,
        facility_id
    )
    .execute(c)
    .await?;
    Ok(())
}

pub async fn rename_role(c: &mut PgConnection, id: Uuid, name: &str) -> sqlx::Result<()> {
    sqlx::query!("UPDATE iam.role SET name = $2 WHERE id = $1", id, name)
        .execute(c)
        .await?;
    Ok(())
}

pub async fn set_role_permissions(
    c: &mut PgConnection,
    role_id: Uuid,
    codes: &[String],
) -> sqlx::Result<()> {
    sqlx::query!(
        "DELETE FROM iam.role_permission WHERE role_id = $1",
        role_id
    )
    .execute(&mut *c)
    .await?;
    sqlx::query!(
        "INSERT INTO iam.role_permission (role_id, permission_code)
         SELECT $1, unnest($2::text[])",
        role_id,
        codes
    )
    .execute(c)
    .await?;
    Ok(())
}

pub async fn count_role_grants(c: &mut PgConnection, role_id: Uuid) -> sqlx::Result<i64> {
    sqlx::query_scalar!(
        r#"SELECT count(*) AS "n!" FROM iam.user_role WHERE role_id = $1"#,
        role_id
    )
    .fetch_one(c)
    .await
}

pub async fn delete_role(c: &mut PgConnection, role_id: Uuid) -> sqlx::Result<()> {
    sqlx::query!(
        "DELETE FROM iam.role_permission WHERE role_id = $1",
        role_id
    )
    .execute(&mut *c)
    .await?;
    sqlx::query!("DELETE FROM iam.role WHERE id = $1", role_id)
        .execute(c)
        .await?;
    Ok(())
}

pub struct PermissionRow {
    pub code: String,
    pub description: String,
}

pub async fn list_permissions(c: &mut PgConnection) -> sqlx::Result<Vec<PermissionRow>> {
    sqlx::query_as!(
        PermissionRow,
        "SELECT code, description FROM iam.permission ORDER BY code"
    )
    .fetch_all(c)
    .await
}

pub struct UserRoleName {
    pub facility_id: Uuid,
    pub name: String,
}

/// Names of the user's roles in every facility.
pub async fn user_role_names(
    c: &mut PgConnection,
    user_id: Uuid,
) -> sqlx::Result<Vec<UserRoleName>> {
    sqlx::query_as!(
        UserRoleName,
        "SELECT ur.facility_id, r.name FROM iam.user_role ur JOIN iam.role r ON r.id = ur.role_id
         WHERE ur.user_id = $1 ORDER BY r.is_system DESC, r.name",
        user_id
    )
    .fetch_all(c)
    .await
}

// ----- single sign-on identities --------------------------------------------

pub struct IdentityRow {
    pub issuer: String,
    pub subject: String,
    pub email: Option<String>,
    pub linked_at: OffsetDateTime,
    pub last_used_at: Option<OffsetDateTime>,
}

/// The account linked to a provider identity; marks the identity as used.
pub async fn use_identity(
    c: &mut PgConnection,
    issuer: &str,
    subject: &str,
) -> sqlx::Result<Option<Uuid>> {
    sqlx::query_scalar!(
        "UPDATE iam.user_identity SET last_used_at = now()
         WHERE issuer = $1 AND subject = $2 RETURNING user_id",
        issuer,
        subject
    )
    .fetch_optional(c)
    .await
}

/// Links an identity to an account. Returns false when it already belongs
/// to another account.
pub async fn link_identity(
    c: &mut PgConnection,
    user_id: Uuid,
    issuer: &str,
    subject: &str,
    email: Option<&str>,
) -> sqlx::Result<bool> {
    let owner = sqlx::query_scalar!(
        "INSERT INTO iam.user_identity (user_id, issuer, subject, email) VALUES ($1, $2, $3, $4)
         ON CONFLICT (issuer, subject) DO UPDATE SET email = excluded.email
         RETURNING user_id",
        user_id,
        issuer,
        subject,
        email
    )
    .fetch_one(c)
    .await?;
    Ok(owner == user_id)
}

pub async fn list_identities(
    c: &mut PgConnection,
    user_id: Uuid,
) -> sqlx::Result<Vec<IdentityRow>> {
    sqlx::query_as!(
        IdentityRow,
        "SELECT issuer, subject, email, linked_at, last_used_at FROM iam.user_identity
         WHERE user_id = $1 ORDER BY linked_at",
        user_id
    )
    .fetch_all(c)
    .await
}

pub async fn unlink_identities(c: &mut PgConnection, user_id: Uuid) -> sqlx::Result<u64> {
    Ok(
        sqlx::query!("DELETE FROM iam.user_identity WHERE user_id = $1", user_id)
            .execute(c)
            .await?
            .rows_affected(),
    )
}

// ----- devices ----------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct DeviceRow {
    pub id: Uuid,
    pub facility_id: Uuid,
    pub name: String,
    pub kind: String,
    pub mode: String,
    pub pairing_expires_at: Option<OffsetDateTime>,
    pub paired_at: Option<OffsetDateTime>,
    pub last_seen_at: Option<OffsetDateTime>,
    pub revoked_at: Option<OffsetDateTime>,
    pub created_at: OffsetDateTime,
}

pub async fn insert_device(
    c: &mut PgConnection,
    id: Uuid,
    facility_id: Uuid,
    name: &str,
    kind: &str,
    pairing_code_hash: &str,
    pairing_expires_at: OffsetDateTime,
) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO iam.device (id, facility_id, name, kind, pairing_code_hash, pairing_expires_at)
         VALUES ($1, $2, $3, $4, $5, $6)",
        id,
        facility_id,
        name,
        kind,
        pairing_code_hash,
        pairing_expires_at
    )
    .execute(c)
    .await?;
    Ok(())
}

pub async fn list_devices(c: &mut PgConnection, facility_id: Uuid) -> sqlx::Result<Vec<DeviceRow>> {
    sqlx::query_as!(
        DeviceRow,
        "SELECT id, facility_id, name, kind, mode, pairing_expires_at, paired_at, last_seen_at, revoked_at,
                created_at
         FROM iam.device WHERE facility_id = $1 ORDER BY created_at DESC",
        facility_id
    )
    .fetch_all(c)
    .await
}

/// Gives a new pairing code to a device that is not revoked, and ends its
/// current token (pairing again replaces the old device).
pub async fn renew_pairing(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Uuid,
    pairing_code_hash: &str,
    pairing_expires_at: OffsetDateTime,
) -> sqlx::Result<bool> {
    Ok(sqlx::query!(
        "UPDATE iam.device
         SET pairing_code_hash = $3, pairing_expires_at = $4, token_hash = NULL, paired_at = NULL
         WHERE id = $2 AND facility_id = $1 AND revoked_at IS NULL",
        facility_id,
        id,
        pairing_code_hash,
        pairing_expires_at
    )
    .execute(c)
    .await?
    .rows_affected()
        == 1)
}

/// Exchanges a valid pairing code for a device token. Returns the device.
pub async fn pair_device(
    c: &mut PgConnection,
    pairing_code_hash: &str,
    token_hash: &str,
) -> sqlx::Result<Option<DeviceRow>> {
    sqlx::query_as!(
        DeviceRow,
        "UPDATE iam.device
         SET token_hash = $2, paired_at = now(), last_seen_at = now(),
             pairing_code_hash = NULL, pairing_expires_at = NULL
         WHERE pairing_code_hash = $1 AND pairing_expires_at > now() AND revoked_at IS NULL
         RETURNING id, facility_id, name, kind, mode, pairing_expires_at, paired_at, last_seen_at,
                   revoked_at, created_at",
        pairing_code_hash,
        token_hash
    )
    .fetch_optional(c)
    .await
}

/// The device of a token, if it is paired and not revoked.
pub async fn device_by_token(
    c: &mut PgConnection,
    token_hash: &str,
) -> sqlx::Result<Option<DeviceRow>> {
    sqlx::query_as!(
        DeviceRow,
        "UPDATE iam.device SET last_seen_at = now()
         WHERE token_hash = $1 AND revoked_at IS NULL
         RETURNING id, facility_id, name, kind, mode, pairing_expires_at, paired_at, last_seen_at,
                   revoked_at, created_at",
        token_hash
    )
    .fetch_optional(c)
    .await
}

pub async fn revoke_device(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Uuid,
) -> sqlx::Result<bool> {
    Ok(sqlx::query!(
        "UPDATE iam.device
         SET revoked_at = now(), token_hash = NULL, pairing_code_hash = NULL, pairing_expires_at = NULL
         WHERE id = $2 AND facility_id = $1 AND revoked_at IS NULL",
        facility_id,
        id
    )
    .execute(c)
    .await?
    .rows_affected()
        == 1)
}

/// The units each device of a facility serves, as (device, unit) pairs.
pub async fn device_units(
    c: &mut PgConnection,
    facility_id: Uuid,
) -> sqlx::Result<Vec<(Uuid, Uuid)>> {
    Ok(sqlx::query!(
        "SELECT du.device_id, du.unit_id
         FROM iam.device_unit du JOIN iam.device d ON d.id = du.device_id
         WHERE d.facility_id = $1",
        facility_id
    )
    .fetch_all(c)
    .await?
    .into_iter()
    .map(|r| (r.device_id, r.unit_id))
    .collect())
}

/// The units one device serves.
pub async fn device_unit_ids(c: &mut PgConnection, device_id: Uuid) -> sqlx::Result<Vec<Uuid>> {
    sqlx::query_scalar!(
        "SELECT unit_id FROM iam.device_unit WHERE device_id = $1 ORDER BY unit_id",
        device_id
    )
    .fetch_all(c)
    .await
}

/// Sets the mode and units of a device (a new one too) that is not revoked. Returns false
/// when there is no such device in the facility.
pub async fn set_device_placement(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Uuid,
    mode: &str,
    unit_ids: &[Uuid],
) -> sqlx::Result<bool> {
    let found = sqlx::query!(
        "UPDATE iam.device SET mode = $3
         WHERE id = $2 AND facility_id = $1 AND revoked_at IS NULL",
        facility_id,
        id,
        mode
    )
    .execute(&mut *c)
    .await?
    .rows_affected()
        == 1;
    if !found {
        return Ok(false);
    }
    sqlx::query!("DELETE FROM iam.device_unit WHERE device_id = $1", id)
        .execute(&mut *c)
        .await?;
    sqlx::query!(
        "INSERT INTO iam.device_unit (device_id, unit_id) SELECT $1, unnest($2::uuid[])",
        id,
        unit_ids
    )
    .execute(&mut *c)
    .await?;
    Ok(true)
}

// ----- user and employee ------------------------------------------------------

/// Which employee each user is, in one facility.
pub async fn employee_links(
    c: &mut PgConnection,
    facility_id: Uuid,
) -> sqlx::Result<Vec<(Uuid, Uuid)>> {
    let rows = sqlx::query!(
        "SELECT user_id, employee_id FROM iam.user_employee WHERE facility_id = $1",
        facility_id
    )
    .fetch_all(c)
    .await?;
    Ok(rows
        .into_iter()
        .map(|r| (r.user_id, r.employee_id))
        .collect())
}

/// Links a user to an employee of the facility, or unlinks with `None`.
pub async fn set_employee(
    c: &mut PgConnection,
    user_id: Uuid,
    facility_id: Uuid,
    employee_id: Option<Uuid>,
) -> sqlx::Result<()> {
    sqlx::query!(
        "DELETE FROM iam.user_employee WHERE user_id = $1 AND facility_id = $2",
        user_id,
        facility_id
    )
    .execute(&mut *c)
    .await?;
    if let Some(e) = employee_id {
        sqlx::query!(
            "INSERT INTO iam.user_employee (user_id, facility_id, employee_id) VALUES ($1, $2, $3)",
            user_id,
            facility_id,
            e
        )
        .execute(c)
        .await?;
    }
    Ok(())
}
