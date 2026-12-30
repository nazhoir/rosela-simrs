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
    AuthorizeQuery, SsoClient, SsoClientInput, SsoClientSecret, SsoClientUpdate,
    SsoConsentDecision, SsoConsentInfo, SsoConsentResult, TokenError, TokenRequest, TokenResponse,
    UserInfo,
};
use crate::state::Tx;
use crate::{App, AppError, AppResult, RequestMeta};
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use rosela_auth::authz::Principal;
use rosela_auth::jws::{self, Signer};
use rosela_auth::token;
use rosela_db::repo::sso_provider::{self as repo, ClientRow, CodeRow, KeyRow, NewCode};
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
        first_party: c.first_party,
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
        input.first_party,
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
    r.details = json!({ "client_id": client_id, "redirect_uris": uris,
                        "first_party": input.first_party });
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
    if !repo::update_client(
        &mut tx,
        id,
        &name,
        &uris,
        input.is_active,
        input.first_party,
    )
    .await?
    {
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
    r.details = json!({ "redirect_uris": uris, "is_active": input.is_active,
                        "first_party": input.first_party });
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
    /// Nobody is signed in, or the request wants a fresh sign-in: show the
    /// sign-in page, then come back to this path of the authorization
    /// endpoint.
    Login(String),
    /// Ask the user whether the application may have their name, on the
    /// web app's consent page at this path.
    Consent(String),
    /// Go back to the application, with a code or an error.
    Redirect(String),
}

/// The authorization request as a query string, without empty fields.
fn query_string(q: &AuthorizeQuery) -> String {
    let mut out = url::form_urlencoded::Serializer::new(String::new());
    let fields = [
        ("response_type", q.response_type.clone()),
        ("client_id", q.client_id.clone()),
        ("redirect_uri", q.redirect_uri.clone()),
        ("scope", q.scope.clone()),
        ("state", q.state.clone()),
        ("nonce", q.nonce.clone()),
        ("code_challenge", q.code_challenge.clone()),
        ("code_challenge_method", q.code_challenge_method.clone()),
        ("prompt", q.prompt.clone()),
        ("max_age", q.max_age.map(|m| m.to_string())),
    ];
    for (k, v) in fields {
        if let Some(v) = v.filter(|v| !v.is_empty()) {
            out.append_pair(k, &v);
        }
    }
    out.finish()
}

/// The request with one prompt value taken out, so that the round trip
/// through the sign-in or consent page does not ask again.
fn without_prompt(q: &AuthorizeQuery, value: &str) -> AuthorizeQuery {
    let rest: Vec<&str> = q
        .prompt
        .as_deref()
        .unwrap_or_default()
        .split(' ')
        .filter(|p| !p.is_empty() && *p != value)
        .collect();
    AuthorizeQuery {
        prompt: (!rest.is_empty()).then(|| rest.join(" ")),
        ..q.clone()
    }
}

/// How recent a sign-in must be after `prompt=login`: long enough for the
/// trip through the sign-in page, short enough to mean "just now".
const FRESH_LOGIN_SECS: i64 = 600;

fn authorize_path(q: &AuthorizeQuery) -> String {
    format!("/api/v1/sso/authorize?{}", query_string(q))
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

/// The scopes Rosela gives out of those asked for; none without `openid`.
fn requested_scope(q: &AuthorizeQuery) -> Option<String> {
    let asked: Vec<&str> = q.scope.as_deref().unwrap_or_default().split(' ').collect();
    asked.contains(&"openid").then(|| {
        SCOPES
            .iter()
            .filter(|s| asked.contains(s))
            .copied()
            .collect::<Vec<_>>()
            .join(" ")
    })
}

/// The PKCE challenge of a request, or what is wrong with it. A public
/// client must send one.
fn pkce_challenge(q: &AuthorizeQuery, public: bool) -> Result<Option<&str>, &'static str> {
    let challenge = q.code_challenge.as_deref().filter(|c| !c.is_empty());
    match (challenge, q.code_challenge_method.as_deref()) {
        (Some(c), Some("S256")) if (43..=128).contains(&c.len()) => Ok(challenge),
        (Some(_), _) => Err("code_challenge_method must be S256"),
        (None, _) if public => Err("a public client must use PKCE"),
        (None, _) => Ok(None),
    }
}

async fn may_sign_in(app: &App, user_id: Uuid) -> AppResult<bool> {
    let mut tx = app.system_tx().await?;
    Ok(rosela_db::repo::iam::find_user(&mut tx, user_id)
        .await?
        .is_some_and(|u| u.is_active && !u.must_change_password))
}

/// True when the user already allowed the client every scope it asks for.
async fn has_consented(app: &App, user_id: Uuid, client_id: Uuid, scope: &str) -> AppResult<bool> {
    let mut tx = app.system_tx().await?;
    let allowed = repo::consent(&mut tx, user_id, client_id).await?;
    Ok(allowed.is_some_and(|a| {
        scope
            .split(' ')
            .all(|s| a.split(' ').any(|granted| granted == s))
    }))
}

/// Stores a new authorization code as a digest and returns the code.
async fn issue_code(
    app: &App,
    meta: &RequestMeta,
    client: &ClientRow,
    grant: NewCode<'_>,
) -> AppResult<String> {
    let code = token::random_token(32);
    let mut tx = app.system_tx().await?;
    repo::insert_code(
        &mut tx,
        &NewCode {
            digest: &token::digest(&code),
            ..grant
        },
    )
    .await?;
    let mut r = audit(
        meta,
        Some(grant.user_id),
        None,
        "sso.authorize",
        "sso_client",
    );
    r.resource_id = Some(client.id.to_string());
    r.details = json!({ "client_id": client.client_id, "scope": grant.scope });
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    tx.commit().await?;
    Ok(code)
}

/// The active client of the request and its registered redirect URI. Without
/// both nothing may be sent back.
async fn registered<'q>(app: &App, q: &'q AuthorizeQuery) -> AppResult<(ClientRow, &'q str)> {
    let client_id = q.client_id.as_deref().unwrap_or_default();
    let mut tx = app.system_tx().await?;
    let client = repo::client_by_client_id(&mut tx, client_id)
        .await?
        .filter(|c| c.is_active)
        .ok_or(AppError::invalid("client_id", "sso.client_invalid"))?;
    let redirect = q
        .redirect_uri
        .as_deref()
        .filter(|r| client.redirect_uris.iter().any(|u| u == r))
        .ok_or(AppError::invalid(
            "redirect_uri",
            "sso.redirect_uri_invalid",
        ))?;
    Ok((client, redirect))
}

/// What the client asked for with `prompt`.
struct Prompts {
    none: bool,
    login: bool,
    consent: bool,
}

/// Reads `prompt` and `max_age`, or says what is wrong with them.
fn prompts(q: &AuthorizeQuery) -> Result<Prompts, &'static str> {
    let asked: Vec<&str> = q
        .prompt
        .as_deref()
        .unwrap_or_default()
        .split(' ')
        .filter(|p| !p.is_empty())
        .collect();
    let none = asked.contains(&"none");
    if none && asked.len() > 1 {
        return Err("prompt=none cannot be combined");
    }
    if q.max_age.is_some_and(|m| m < 0) {
        return Err("max_age must not be negative");
    }
    Ok(Prompts {
        none,
        login: asked.contains(&"login"),
        consent: asked.contains(&"consent"),
    })
}

/// The request to repeat after signing in again, when the client wants a
/// fresher sign-in than the one at `auth_time`. It comes back without
/// prompt=login, but still asks for a recent sign-in.
fn fresh_login(q: &AuthorizeQuery, prompts: &Prompts, auth_time: i64) -> Option<AuthorizeQuery> {
    let age = OffsetDateTime::now_utc().unix_timestamp() - auth_time;
    let too_old = q.max_age.is_some_and(|m| age > m);
    if !prompts.login && !too_old {
        return None;
    }
    let mut next = without_prompt(q, "login");
    if prompts.login {
        next.max_age = Some(q.max_age.unwrap_or(FRESH_LOGIN_SECS).min(FRESH_LOGIN_SECS));
    }
    Some(next)
}

pub async fn authorize(
    app: &App,
    meta: &RequestMeta,
    user: SignedIn,
    q: &AuthorizeQuery,
) -> AppResult<Authorize> {
    issuer(app)?;
    let (client, redirect) = registered(app, q).await?;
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
    let Some(scope) = requested_scope(q) else {
        return fail("invalid_scope", "the openid scope is required");
    };
    let challenge = match pkce_challenge(q, client.secret_digest.is_none()) {
        Ok(challenge) => challenge,
        Err(problem) => return fail("invalid_request", problem),
    };
    // An account that must still replace a temporary password, or that was
    // turned off, signs in to Rosela first; it gets no code for another
    // application.
    let user = match user {
        Some((id, at)) => may_sign_in(app, id).await?.then_some((id, at)),
        None => None,
    };
    let prompts = match prompts(q) {
        Ok(prompts) => prompts,
        Err(problem) => return fail("invalid_request", problem),
    };
    let Some((user_id, auth_time)) = user else {
        if prompts.none {
            return fail("login_required", "nobody is signed in");
        }
        return Ok(Authorize::Login(authorize_path(q)));
    };
    if let Some(next) = fresh_login(q, &prompts, auth_time) {
        if prompts.none {
            return fail("login_required", "a fresh sign-in is needed");
        }
        return Ok(Authorize::Login(authorize_path(&next)));
    }
    if !client.first_party {
        let covered = has_consented(app, user_id, client.id, &scope).await?;
        if prompts.consent || !covered {
            if prompts.none {
                return fail(
                    "consent_required",
                    "the user has not allowed this application",
                );
            }
            let next = without_prompt(q, "consent");
            return Ok(Authorize::Consent(format!(
                "/sso/consent?{}",
                query_string(&next)
            )));
        }
    }
    let code = issue_code(
        app,
        meta,
        &client,
        NewCode {
            digest: "",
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

/// Finds the client of a token request and checks its secret, if it has one.
async fn authenticate_client(
    tx: &mut Tx,
    basic: Option<(String, String)>,
    req: &TokenRequest,
) -> Result<ClientRow, TokenFailure> {
    let (client_id, secret) = match (basic, &req.client_id) {
        (Some((id, secret)), _) => (id, Some(secret)),
        (None, Some(id)) => (id.clone(), req.client_secret.clone()),
        (None, None) => return Err(token_error(401, "invalid_client", "client unknown")),
    };
    let client = repo::client_by_client_id(tx, &client_id)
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
    Ok(client)
}

/// The request must repeat the redirect URI of the code and, with PKCE,
/// prove it knows the verifier.
fn check_proof(grant: &CodeRow, req: &TokenRequest) -> Result<(), TokenFailure> {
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
    Ok(())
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
    let mut tx = app.system_tx().await?;
    let client = authenticate_client(&mut tx, basic, req).await?;
    let code = req
        .code
        .as_deref()
        .ok_or_else(|| token_error(400, "invalid_request", "code is missing"))?;
    let code_digest = token::digest(code);
    let grant = repo::take_code(&mut tx, &code_digest)
        .await?
        .filter(|g| g.client_id == client.id);
    let Some(grant) = grant else {
        // A code that comes back after it was used may have been stolen:
        // the tokens it gave end too.
        if let Some(revoked) = repo::replayed_code(&mut tx, &code_digest).await? {
            let mut r = audit(meta, None, None, "sso.code_replayed", "sso_client");
            r.outcome = rosela_audit::Outcome::Failure;
            r.resource_id = Some(client.id.to_string());
            r.details = json!({ "client_id": client.client_id, "tokens_revoked": revoked });
            rosela_db::repo::audit::append(&mut tx, &r).await?;
        }
        tx.commit().await?;
        return Err(token_error(400, "invalid_grant", "code is invalid or used"));
    };
    // The code is spent now, whatever happens next.
    tx.commit().await?;
    check_proof(&grant, req)?;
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
        &code_digest,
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

fn granted_scope(requested: Option<&str>) -> String {
    let asked: Vec<&str> = requested.unwrap_or_default().split(' ').collect();
    SCOPES
        .iter()
        .filter(|s| asked.contains(s))
        .copied()
        .collect::<Vec<_>>()
        .join(" ")
}

/// What the consent page shows the signed-in user.
pub async fn consent_info(
    app: &App,
    client_id: &str,
    scope: Option<&str>,
) -> AppResult<SsoConsentInfo> {
    issuer(app)?;
    let mut tx = app.system_tx().await?;
    let client = repo::client_by_client_id(&mut tx, client_id)
        .await?
        .filter(|c| c.is_active)
        .ok_or(AppError::invalid("client_id", "sso.client_invalid"))?;
    Ok(SsoConsentInfo {
        client_id: client.client_id,
        name: client.name,
        scopes: granted_scope(scope)
            .split(' ')
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
            .collect(),
    })
}

/// Records the user's answer on the consent page. Yes goes back to the
/// authorization endpoint, which then gives a code; no goes back to the
/// application with `access_denied`.
pub async fn decide_consent(
    app: &App,
    meta: &RequestMeta,
    user_id: Uuid,
    d: &SsoConsentDecision,
) -> AppResult<SsoConsentResult> {
    issuer(app)?;
    let q = &d.request;
    let mut tx = app.system_tx().await?;
    let client = repo::client_by_client_id(&mut tx, q.client_id.as_deref().unwrap_or_default())
        .await?
        .filter(|c| c.is_active)
        .ok_or(AppError::invalid("client_id", "sso.client_invalid"))?;
    let redirect = q
        .redirect_uri
        .as_deref()
        .filter(|r| client.redirect_uris.iter().any(|u| u == r))
        .ok_or(AppError::invalid(
            "redirect_uri",
            "sso.redirect_uri_invalid",
        ))?;
    let scope = granted_scope(q.scope.as_deref());
    let action = if d.approve {
        repo::save_consent(&mut tx, user_id, client.id, &scope).await?;
        "sso.consent.grant"
    } else {
        "sso.consent.deny"
    };
    let mut r = audit(meta, Some(user_id), None, action, "sso_client");
    r.resource_id = Some(client.id.to_string());
    r.details = json!({ "client_id": client.client_id, "scope": scope });
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    tx.commit().await?;
    let to = if d.approve {
        authorize_path(&without_prompt(q, "consent"))
    } else {
        match back(
            redirect,
            &[
                ("error", Some("access_denied")),
                (
                    "error_description",
                    Some("the user did not allow the application"),
                ),
                ("state", q.state.as_deref()),
            ],
        )? {
            Authorize::Redirect(u) => u,
            _ => unreachable!("back always redirects"),
        }
    };
    Ok(SsoConsentResult { redirect: to })
}
