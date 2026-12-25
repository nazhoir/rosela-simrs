// SPDX-License-Identifier: AGPL-3.0-or-later
//! Rosela as an OpenID Connect provider: registered applications, the
//! signing key, authorization codes and access tokens.

use sqlx::PgConnection;
use time::OffsetDateTime;
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct ClientRow {
    pub id: Uuid,
    pub client_id: String,
    pub name: String,
    pub secret_digest: Option<String>,
    pub redirect_uris: Vec<String>,
    pub is_active: bool,
    /// The hospital's own application, which needs no consent page.
    pub first_party: bool,
    pub created_at: OffsetDateTime,
    pub updated_at: OffsetDateTime,
}

pub async fn clients(c: &mut PgConnection) -> sqlx::Result<Vec<ClientRow>> {
    sqlx::query_as!(
        ClientRow,
        "SELECT id, client_id, name, secret_digest, redirect_uris, is_active, first_party,
                created_at, updated_at
         FROM iam.sso_client ORDER BY name"
    )
    .fetch_all(c)
    .await
}

pub async fn client_by_client_id(
    c: &mut PgConnection,
    client_id: &str,
) -> sqlx::Result<Option<ClientRow>> {
    sqlx::query_as!(
        ClientRow,
        "SELECT id, client_id, name, secret_digest, redirect_uris, is_active, first_party,
                created_at, updated_at
         FROM iam.sso_client WHERE client_id = $1",
        client_id
    )
    .fetch_optional(c)
    .await
}

pub async fn client(c: &mut PgConnection, id: Uuid) -> sqlx::Result<Option<ClientRow>> {
    sqlx::query_as!(
        ClientRow,
        "SELECT id, client_id, name, secret_digest, redirect_uris, is_active, first_party,
                created_at, updated_at
         FROM iam.sso_client WHERE id = $1",
        id
    )
    .fetch_optional(c)
    .await
}

/// Inserts a client; false when the client id is taken.
#[allow(clippy::too_many_arguments)]
pub async fn insert_client(
    c: &mut PgConnection,
    id: Uuid,
    client_id: &str,
    name: &str,
    secret_digest: Option<&str>,
    redirect_uris: &[String],
    first_party: bool,
    by: Uuid,
) -> sqlx::Result<bool> {
    let done = sqlx::query!(
        "INSERT INTO iam.sso_client (id, client_id, name, secret_digest, redirect_uris,
                first_party, created_by)
         VALUES ($1, $2, $3, $4, $5, $6, $7) ON CONFLICT (client_id) DO NOTHING",
        id,
        client_id,
        name,
        secret_digest,
        redirect_uris,
        first_party,
        by
    )
    .execute(c)
    .await?;
    Ok(done.rows_affected() == 1)
}

pub async fn update_client(
    c: &mut PgConnection,
    id: Uuid,
    name: &str,
    redirect_uris: &[String],
    is_active: bool,
    first_party: bool,
) -> sqlx::Result<bool> {
    let done = sqlx::query!(
        "UPDATE iam.sso_client SET name = $2, redirect_uris = $3, is_active = $4,
                first_party = $5, updated_at = now()
         WHERE id = $1",
        id,
        name,
        redirect_uris,
        is_active,
        first_party
    )
    .execute(&mut *c)
    .await?;
    if !is_active {
        sqlx::query!("DELETE FROM iam.sso_token WHERE client_id = $1", id)
            .execute(c)
            .await?;
    }
    Ok(done.rows_affected() == 1)
}

/// Replaces a confidential client's secret and ends its tokens.
pub async fn set_secret(c: &mut PgConnection, id: Uuid, digest: &str) -> sqlx::Result<bool> {
    let done = sqlx::query!(
        "UPDATE iam.sso_client SET secret_digest = $2, updated_at = now()
         WHERE id = $1 AND secret_digest IS NOT NULL",
        id,
        digest
    )
    .execute(&mut *c)
    .await?;
    sqlx::query!("DELETE FROM iam.sso_token WHERE client_id = $1", id)
        .execute(c)
        .await?;
    Ok(done.rows_affected() == 1)
}

#[derive(Debug, Clone)]
pub struct KeyRow {
    pub kid: String,
    pub private_key: Vec<u8>,
    pub public_key: Vec<u8>,
}

pub async fn current_key(c: &mut PgConnection) -> sqlx::Result<Option<KeyRow>> {
    sqlx::query_as!(
        KeyRow,
        "SELECT kid, private_key, public_key FROM iam.sso_signing_key WHERE retired_at IS NULL"
    )
    .fetch_optional(c)
    .await
}

/// Keys whose tokens may still be checked: the current one and those
/// retired within a day.
pub async fn published_keys(c: &mut PgConnection) -> sqlx::Result<Vec<(String, Vec<u8>)>> {
    let rows = sqlx::query!(
        "SELECT kid, public_key FROM iam.sso_signing_key
         WHERE retired_at IS NULL OR retired_at > now() - interval '1 day'
         ORDER BY created_at DESC"
    )
    .fetch_all(c)
    .await?;
    Ok(rows.into_iter().map(|r| (r.kid, r.public_key)).collect())
}

/// Stores the first signing key; false when another request stored one
/// first.
pub async fn insert_key(c: &mut PgConnection, k: &KeyRow) -> sqlx::Result<bool> {
    let done = sqlx::query!(
        "INSERT INTO iam.sso_signing_key (kid, private_key, public_key) VALUES ($1, $2, $3)
         ON CONFLICT DO NOTHING",
        k.kid,
        k.private_key,
        k.public_key
    )
    .execute(c)
    .await?;
    Ok(done.rows_affected() == 1)
}

pub struct NewCode<'a> {
    pub digest: &'a str,
    pub client_id: Uuid,
    pub user_id: Uuid,
    pub redirect_uri: &'a str,
    pub scope: &'a str,
    pub nonce: Option<&'a str>,
    pub code_challenge: Option<&'a str>,
    pub auth_time: OffsetDateTime,
    pub expires_at: OffsetDateTime,
}

pub async fn insert_code(c: &mut PgConnection, n: &NewCode<'_>) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO iam.sso_code (code_digest, client_id, user_id, redirect_uri, scope, nonce,
                code_challenge, auth_time, expires_at)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)",
        n.digest,
        n.client_id,
        n.user_id,
        n.redirect_uri,
        n.scope,
        n.nonce,
        n.code_challenge,
        n.auth_time,
        n.expires_at
    )
    .execute(c)
    .await?;
    Ok(())
}

#[derive(Debug, Clone)]
pub struct CodeRow {
    pub client_id: Uuid,
    pub user_id: Uuid,
    pub redirect_uri: String,
    pub scope: String,
    pub nonce: Option<String>,
    pub code_challenge: Option<String>,
    pub auth_time: OffsetDateTime,
}

/// Uses a code once, while it is valid.
pub async fn take_code(c: &mut PgConnection, digest: &str) -> sqlx::Result<Option<CodeRow>> {
    sqlx::query_as!(
        CodeRow,
        "UPDATE iam.sso_code SET used_at = now()
         WHERE code_digest = $1 AND used_at IS NULL AND expires_at > now()
         RETURNING client_id, user_id, redirect_uri, scope, nonce, code_challenge, auth_time",
        digest
    )
    .fetch_optional(c)
    .await
}

pub async fn insert_token(
    c: &mut PgConnection,
    digest: &str,
    client_id: Uuid,
    user_id: Uuid,
    scope: &str,
    code_digest: &str,
    expires_at: OffsetDateTime,
) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO iam.sso_token (token_digest, client_id, user_id, scope, code_digest,
                expires_at)
         VALUES ($1, $2, $3, $4, $5, $6)",
        digest,
        client_id,
        user_id,
        scope,
        code_digest,
        expires_at
    )
    .execute(c)
    .await?;
    Ok(())
}

/// When a code that was already used comes back, ends the tokens it gave
/// and returns how many there were; None when the code was never used.
pub async fn replayed_code(c: &mut PgConnection, digest: &str) -> sqlx::Result<Option<u64>> {
    let used = sqlx::query_scalar!(
        "SELECT used_at IS NOT NULL AS \"used!\" FROM iam.sso_code WHERE code_digest = $1",
        digest
    )
    .fetch_optional(&mut *c)
    .await?;
    if used != Some(true) {
        return Ok(None);
    }
    let done = sqlx::query!("DELETE FROM iam.sso_token WHERE code_digest = $1", digest)
        .execute(c)
        .await?;
    Ok(Some(done.rows_affected()))
}

/// The scopes the user allowed the application, if they were asked.
pub async fn consent(
    c: &mut PgConnection,
    user_id: Uuid,
    client_id: Uuid,
) -> sqlx::Result<Option<String>> {
    sqlx::query_scalar!(
        "SELECT scope FROM iam.sso_consent WHERE user_id = $1 AND client_id = $2",
        user_id,
        client_id
    )
    .fetch_optional(c)
    .await
}

pub async fn save_consent(
    c: &mut PgConnection,
    user_id: Uuid,
    client_id: Uuid,
    scope: &str,
) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO iam.sso_consent (user_id, client_id, scope) VALUES ($1, $2, $3)
         ON CONFLICT (user_id, client_id) DO UPDATE SET scope = EXCLUDED.scope,
             granted_at = now()",
        user_id,
        client_id,
        scope
    )
    .execute(c)
    .await?;
    Ok(())
}

#[derive(Debug, Clone)]
pub struct TokenUser {
    pub user_id: Uuid,
    pub scope: String,
    pub username: String,
    pub display_name: String,
}

/// The active user of a live access token from an active client.
pub async fn token_user(c: &mut PgConnection, digest: &str) -> sqlx::Result<Option<TokenUser>> {
    sqlx::query_as!(
        TokenUser,
        "SELECT t.user_id, t.scope, u.username, u.display_name
         FROM iam.sso_token t
         JOIN iam.sso_client k ON k.id = t.client_id
         JOIN iam.user_account u ON u.id = t.user_id
         WHERE t.token_digest = $1 AND t.expires_at > now() AND k.is_active AND u.is_active",
        digest
    )
    .fetch_optional(c)
    .await
}

pub async fn user_names(
    c: &mut PgConnection,
    user_id: Uuid,
) -> sqlx::Result<Option<(String, String, bool)>> {
    let r = sqlx::query!(
        "SELECT username, display_name, is_active FROM iam.user_account WHERE id = $1",
        user_id
    )
    .fetch_optional(c)
    .await?;
    Ok(r.map(|r| (r.username, r.display_name, r.is_active)))
}
