// SPDX-License-Identifier: AGPL-3.0-or-later
//! Rosela as an OpenID Connect provider for the hospital's other
//! applications: discovery, the authorization code flow with PKCE, ID
//! tokens signed with ES256, user info and the registration of
//! applications by an administrator.
//!
//! The applications are the hospital's own and registered by an
//! administrator, so no consent page is shown. Codes live five minutes and
//! work once; access tokens and ID tokens live `token_minutes`. Only
//! digests of codes, tokens and client secrets are stored.

use super::audit;
use crate::dto::{
    AuthorizeQuery, SsoClient, SsoClientInput, SsoClientSecret, SsoClientUpdate, TokenError,
    TokenRequest, TokenResponse, UserInfo,
};
use crate::{App, AppError, AppResult, RequestMeta};
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use rosela_auth::authz::Principal;
use rosela_auth::jws::{self, Signer};
use rosela_auth::token;
use rosela_db::repo::sso_provider::{self as repo, ClientRow, KeyRow, NewCode};
use rosela_domain::permission::codes;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use time::{Duration, OffsetDateTime};
use uuid::Uuid;

const CODE_MINUTES: i64 = 5;
const SCOPES: &[&str] = &["openid", "profile"];

fn issuer(app: &App) -> AppResult<String> {
    app.config
        .sso_provider
        .issuer
        .as_deref()
        .map(|i| i.trim_end_matches('/').to_owned())
        .filter(|i| !i.is_empty())
        .ok_or(AppError::NotFound("sso.disabled"))
}

pub async fn discovery(app: &App) -> AppResult<Value> {
    let iss = issuer(app)?;
    let api = format!("{iss}/api/v1/sso");
    Ok(json!({
        "issuer": iss,
        "authorization_endpoint": format!("{api}/authorize"),
        "token_endpoint": format!("{api}/token"),
        "userinfo_endpoint": format!("{api}/userinfo"),
        "jwks_uri": format!("{api}/jwks"),
        "response_types_supported": ["code"],
        "grant_types_supported": ["authorization_code"],
        "subject_types_supported": ["public"],
        "id_token_signing_alg_values_supported": ["ES256"],
        "scopes_supported": SCOPES,
        "token_endpoint_auth_methods_supported": ["client_secret_basic", "client_secret_post", "none"],
        "code_challenge_methods_supported": ["S256"],
        "claims_supported": ["sub", "iss", "aud", "exp", "iat", "auth_time", "nonce", "name",
                             "preferred_username"],
    }))
}

fn key_aad(kid: &str) -> Vec<u8> {
    format!("sso:signing_key:{kid}").into_bytes()
}

/// The current signing key, made on first use.
async fn signer(app: &App) -> AppResult<Signer> {
    let mut tx = app.system_tx().await?;
    let key = match repo::current_key(&mut tx).await? {
        Some(k) => k,
        None => {
            let pkcs8 = jws::generate_key().map_err(|e| AppError::Internal(e.into()))?;
            let kid = Uuid::now_v7().simple().to_string();
            let public = Signer::from_pkcs8(&kid, &pkcs8)
                .map_err(|e| AppError::Internal(e.into()))?
                .public_key();
            let row = KeyRow {
                private_key: app.cipher.encrypt(&pkcs8, &key_aad(&kid)),
                kid,
                public_key: public,
            };
            repo::insert_key(&mut tx, &row).await?;
            // Another request may have stored its key first.
            repo::current_key(&mut tx)
                .await?
                .ok_or_else(|| AppError::Internal(anyhow::anyhow!("no signing key")))?
        }
    };
    tx.commit().await?;
    let pkcs8 = app
        .cipher
        .decrypt(&key.private_key, &key_aad(&key.kid))
        .map_err(|_| AppError::Internal(anyhow::anyhow!("signing key unreadable")))?;
    Signer::from_pkcs8(&key.kid, &pkcs8).map_err(|e| AppError::Internal(e.into()))
}

pub async fn jwks(app: &App) -> AppResult<Value> {
    issuer(app)?;
    signer(app).await?;
    let mut tx = app.system_tx().await?;
    let keys: Vec<Value> = repo::published_keys(&mut tx)
        .await?
        .into_iter()
        .filter_map(|(kid, public)| jws::jwk(&kid, &public))
        .collect();
    Ok(json!({ "keys": keys }))
}

fn client_dto(c: ClientRow) -> SsoClient {
    SsoClient {
        id: c.id,
        client_id: c.client_id,
        name: c.name,
        confidential: c.secret_digest.is_some(),
        redirect_uris: c.redirect_uris,
        is_active: c.is_active,
        created_at: c.created_at,
    }
}

/// A redirect URI must be absolute, without a fragment, and use https
/// unless it points at this machine (a native application's loopback).
fn check_redirects(uris: &[String]) -> AppResult<Vec<String>> {
    let bad = || AppError::invalid("redirect_uris", "sso.redirect_uri_invalid");
    if uris.is_empty() || uris.len() > 10 {
        return Err(bad());
    }
    uris.iter()
        .map(|u| {
            let parsed = url::Url::parse(u.trim()).map_err(|_| bad())?;
            let loopback = matches!(parsed.host_str(), Some("localhost" | "127.0.0.1" | "[::1]"));
            let ok = parsed.fragment().is_none()
                && parsed.host_str().is_some()
                && (parsed.scheme() == "https" || (parsed.scheme() == "http" && loopback));
            if ok {
                Ok(u.trim().to_owned())
            } else {
                Err(bad())
            }
        })
        .collect()
}

pub async fn clients(app: &App, p: &Principal) -> AppResult<Vec<SsoClient>> {
    p.require_anywhere(codes::SSO_CLIENT_MANAGE)?;
    let mut tx = app.system_tx().await?;
    Ok(repo::clients(&mut tx)
        .await?
        .into_iter()
        .map(client_dto)
        .collect())
}

pub async fn create_client(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    input: &SsoClientInput,
) -> AppResult<SsoClientSecret> {
    p.require_anywhere(codes::SSO_CLIENT_MANAGE)?;
    let client_id = input.client_id.trim().to_owned();
    let valid_id = (3..=63).contains(&client_id.len())
        && client_id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        && !client_id.starts_with('-');
    if !valid_id {
        return Err(AppError::invalid("client_id", "sso.client_id_invalid"));
    }
    let name = super::validate::required("name", &input.name, 100)?;
    let uris = check_redirects(&input.redirect_uris)?;
    let secret = input.confidential.then(|| token::random_token(32));
    let id = Uuid::now_v7();
    let mut tx = app.system_tx().await?;
    if !repo::insert_client(
        &mut tx,
        id,
        &client_id,
        &name,
        secret.as_deref().map(token::digest).as_deref(),
        &uris,
        p.user_id.0,
    )
    .await?
    {
        return Err(AppError::invalid("client_id", "sso.client_id_taken"));
    }
    let mut r = audit(
        meta,
        Some(p.user_id.0),
        None,
        "sso.client.create",
        "sso_client",
    );
    r.resource_id = Some(id.to_string());
    r.details = json!({ "client_id": client_id, "redirect_uris": uris });
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    let row = repo::client(&mut tx, id)
        .await?
        .ok_or_else(|| AppError::Internal(anyhow::anyhow!("client vanished")))?;
    tx.commit().await?;
    Ok(SsoClientSecret {
        client: client_dto(row),
        client_secret: secret,
    })
}

pub async fn update_client(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    id: Uuid,
    input: &SsoClientUpdate,
) -> AppResult<SsoClient> {
    p.require_anywhere(codes::SSO_CLIENT_MANAGE)?;
    let name = super::validate::required("name", &input.name, 100)?;
    let uris = check_redirects(&input.redirect_uris)?;
    let mut tx = app.system_tx().await?;
    if !repo::update_client(&mut tx, id, &name, &uris, input.is_active).await? {
        return Err(AppError::NotFound("sso.client_not_found"));
    }
    let mut r = audit(
        meta,
        Some(p.user_id.0),
        None,
        "sso.client.update",
        "sso_client",
    );
    r.resource_id = Some(id.to_string());
    r.details = json!({ "redirect_uris": uris, "is_active": input.is_active });
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    let row = repo::client(&mut tx, id)
        .await?
        .ok_or(AppError::NotFound("sso.client_not_found"))?;
    tx.commit().await?;
    Ok(client_dto(row))
}

/// Gives a confidential client a new secret; the old one stops working
/// and its access tokens end.
pub async fn rotate_secret(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    id: Uuid,
) -> AppResult<SsoClientSecret> {
    p.require_anywhere(codes::SSO_CLIENT_MANAGE)?;
    let secret = token::random_token(32);
    let mut tx = app.system_tx().await?;
    if !repo::set_secret(&mut tx, id, &token::digest(&secret)).await? {
        return Err(AppError::Conflict("sso.client_public"));
    }
    let mut r = audit(
        meta,
        Some(p.user_id.0),
        None,
        "sso.client.rotate_secret",
        "sso_client",
    );
    r.resource_id = Some(id.to_string());
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    let row = repo::client(&mut tx, id)
        .await?
        .ok_or(AppError::NotFound("sso.client_not_found"))?;
    tx.commit().await?;
    Ok(SsoClientSecret {
        client: client_dto(row),
        client_secret: Some(secret),
    })
}

/// What the authorization endpoint does next.
pub enum Authorize {
    /// Nobody is signed in: show the sign-in page, then come back.
    Login,
    /// Go back to the application, with a code or an error.
    Redirect(String),
}

fn back(redirect: &str, params: &[(&str, Option<&str>)]) -> AppResult<Authorize> {
    let mut url = url::Url::parse(redirect)
        .map_err(|_| AppError::invalid("redirect_uri", "sso.redirect_uri_invalid"))?;
    {
        let mut q = url.query_pairs_mut();
        for (k, v) in params {
            if let Some(v) = v {
                q.append_pair(k, v);
            }
        }
    }
    Ok(Authorize::Redirect(url.to_string()))
}

/// The signed-in user of the request, if any: their id and when they
/// signed in (Unix seconds).
pub type SignedIn = Option<(Uuid, i64)>;

pub async fn authorize(
    app: &App,
    meta: &RequestMeta,
    user: SignedIn,
    q: &AuthorizeQuery,
) -> AppResult<Authorize> {
    issuer(app)?;
    let client_id = q.client_id.as_deref().unwrap_or_default();
    let mut tx = app.system_tx().await?;
    let client = repo::client_by_client_id(&mut tx, client_id)
        .await?
        .filter(|c| c.is_active)
        .ok_or(AppError::invalid("client_id", "sso.client_invalid"))?;
    drop(tx);
    // Without a registered redirect URI nothing may be sent back.
    let redirect = q
        .redirect_uri
        .as_deref()
        .filter(|r| client.redirect_uris.iter().any(|u| u == r))
        .ok_or(AppError::invalid(
            "redirect_uri",
            "sso.redirect_uri_invalid",
        ))?;
    let state = q.state.as_deref();
    let fail = |error: &str, description: &str| {
        back(
            redirect,
            &[
                ("error", Some(error)),
                ("error_description", Some(description)),
                ("state", state),
            ],
        )
    };
    if q.response_type.as_deref() != Some("code") {
        return fail(
            "unsupported_response_type",
            "only response_type=code is supported",
        );
    }
    let scopes: Vec<&str> = q.scope.as_deref().unwrap_or_default().split(' ').collect();
    if !scopes.contains(&"openid") {
        return fail("invalid_scope", "the openid scope is required");
    }
    let scope = SCOPES
        .iter()
        .filter(|s| scopes.contains(s))
        .copied()
        .collect::<Vec<_>>()
        .join(" ");
    let challenge = q.code_challenge.as_deref().filter(|c| !c.is_empty());
    match (challenge, q.code_challenge_method.as_deref()) {
        (Some(c), Some("S256")) if (43..=128).contains(&c.len()) => {}
        (Some(_), _) => return fail("invalid_request", "code_challenge_method must be S256"),
        (None, _) if client.secret_digest.is_none() => {
            return fail("invalid_request", "a public client must use PKCE");
        }
        (None, _) => {}
    }
    // An account that must still replace a temporary password, or that was
    // turned off, signs in to Rosela first; it gets no code for another
    // application.
    let user = match user {
        Some((id, at)) => {
            let mut tx = app.system_tx().await?;
            let ready = rosela_db::repo::iam::find_user(&mut tx, id)
                .await?
                .is_some_and(|u| u.is_active && !u.must_change_password);
            ready.then_some((id, at))
        }
        None => None,
    };
    let Some((user_id, auth_time)) = user else {
        if q.prompt.as_deref() == Some("none") {
            return fail("login_required", "nobody is signed in");
        }
        return Ok(Authorize::Login);
    };
    let code = token::random_token(32);
    let mut tx = app.system_tx().await?;
    repo::insert_code(
        &mut tx,
        &NewCode {
            digest: &token::digest(&code),
            client_id: client.id,
            user_id,
            redirect_uri: redirect,
            scope: &scope,
            nonce: q.nonce.as_deref(),
            code_challenge: challenge,
            auth_time: OffsetDateTime::from_unix_timestamp(auth_time)
                .unwrap_or_else(|_| OffsetDateTime::now_utc()),
            expires_at: OffsetDateTime::now_utc() + Duration::minutes(CODE_MINUTES),
        },
    )
    .await?;
    let mut r = audit(meta, Some(user_id), None, "sso.authorize", "sso_client");
    r.resource_id = Some(client.id.to_string());
    r.details = json!({ "client_id": client.client_id, "scope": scope });
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    tx.commit().await?;
    back(redirect, &[("code", Some(&code)), ("state", state)])
}

/// A failure of the token endpoint: the HTTP status and the OAuth error.
#[derive(Debug)]
pub struct TokenFailure {
    pub status: u16,
    pub body: TokenError,
}

fn token_error(status: u16, error: &str, description: &str) -> TokenFailure {
    TokenFailure {
        status,
        body: TokenError {
            error: error.into(),
            error_description: description.into(),
        },
    }
}

impl From<rosela_db::sqlx::Error> for TokenFailure {
    fn from(e: rosela_db::sqlx::Error) -> Self {
        AppError::from(e).into()
    }
}

impl From<AppError> for TokenFailure {
    fn from(_: AppError) -> Self {
        token_error(500, "server_error", "the token could not be issued")
    }
}

/// Exchanges a code for tokens. `basic` is the client id and secret of an
/// `Authorization: Basic` header.
pub async fn token(
    app: &App,
    meta: &RequestMeta,
    basic: Option<(String, String)>,
    req: &TokenRequest,
) -> Result<TokenResponse, TokenFailure> {
    let iss = issuer(app).map_err(|_| token_error(404, "invalid_request", "not enabled"))?;
    if req.grant_type != "authorization_code" {
        return Err(token_error(
            400,
            "unsupported_grant_type",
            "only authorization_code",
        ));
    }
    let (client_id, secret) = match (basic, &req.client_id) {
        (Some((id, secret)), _) => (id, Some(secret)),
        (None, Some(id)) => (id.clone(), req.client_secret.clone()),
        (None, None) => return Err(token_error(401, "invalid_client", "client unknown")),
    };
    let mut tx = app.system_tx().await?;
    let client = repo::client_by_client_id(&mut tx, &client_id)
        .await?
        .filter(|c| c.is_active)
        .ok_or_else(|| token_error(401, "invalid_client", "client unknown"))?;
    match (&client.secret_digest, &secret) {
        (Some(d), Some(s)) if token::constant_time_eq(d, &token::digest(s)) => {}
        (None, None) => {}
        _ => {
            return Err(token_error(
                401,
                "invalid_client",
                "client authentication failed",
            ));
        }
    }
    let code = req
        .code
        .as_deref()
        .ok_or_else(|| token_error(400, "invalid_request", "code is missing"))?;
    let grant = repo::take_code(&mut tx, &token::digest(code))
        .await?
        .filter(|g| g.client_id == client.id)
        .ok_or_else(|| token_error(400, "invalid_grant", "code is invalid or used"))?;
    // The code is spent now, whatever happens next.
    tx.commit().await?;
    if req.redirect_uri.as_deref() != Some(grant.redirect_uri.as_str()) {
        return Err(token_error(
            400,
            "invalid_grant",
            "redirect_uri does not match",
        ));
    }
    if let Some(challenge) = &grant.code_challenge {
        let verifier = req
            .code_verifier
            .as_deref()
            .ok_or_else(|| token_error(400, "invalid_grant", "code_verifier is missing"))?;
        let computed = URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()));
        if !token::constant_time_eq(&computed, challenge) {
            return Err(token_error(
                400,
                "invalid_grant",
                "code_verifier does not match",
            ));
        }
    }
    let mut tx = app.system_tx().await?;
    let (username, display_name, active) = repo::user_names(&mut tx, grant.user_id)
        .await?
        .ok_or_else(|| token_error(400, "invalid_grant", "user unknown"))?;
    if !active {
        return Err(token_error(400, "invalid_grant", "user is not active"));
    }
    let minutes = app.config.sso_provider.token_minutes.clamp(5, 24 * 60);
    let now = OffsetDateTime::now_utc();
    let access = token::random_token(32);
    repo::insert_token(
        &mut tx,
        &token::digest(&access),
        client.id,
        grant.user_id,
        &grant.scope,
        now + Duration::minutes(minutes),
    )
    .await?;
    let mut r = audit(meta, Some(grant.user_id), None, "sso.token", "sso_client");
    r.resource_id = Some(client.id.to_string());
    r.details = json!({ "client_id": client.client_id });
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    tx.commit().await?;
    let profile = grant.scope.split(' ').any(|s| s == "profile");
    let mut claims = json!({
        "iss": iss,
        "sub": grant.user_id.to_string(),
        "aud": client.client_id,
        "iat": now.unix_timestamp(),
        "exp": (now + Duration::minutes(minutes)).unix_timestamp(),
        "auth_time": grant.auth_time.unix_timestamp(),
    });
    if let Some(n) = &grant.nonce {
        claims["nonce"] = json!(n);
    }
    if profile {
        claims["name"] = json!(display_name);
        claims["preferred_username"] = json!(username);
    }
    let id_token = signer(app)
        .await?
        .sign(&claims)
        .map_err(|e| AppError::Internal(e.into()))?;
    Ok(TokenResponse {
        access_token: access,
        token_type: "Bearer".into(),
        expires_in: minutes * 60,
        id_token,
        scope: grant.scope,
    })
}

pub async fn userinfo(app: &App, bearer: &str) -> AppResult<UserInfo> {
    issuer(app)?;
    let mut tx = app.system_tx().await?;
    let t = repo::token_user(&mut tx, &token::digest(bearer))
        .await?
        .ok_or(AppError::Unauthenticated("sso.token_invalid"))?;
    let profile = t.scope.split(' ').any(|s| s == "profile");
    Ok(UserInfo {
        sub: t.user_id.to_string(),
        name: profile.then_some(t.display_name),
        preferred_username: profile.then_some(t.username),
    })
}
