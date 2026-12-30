// SPDX-License-Identifier: AGPL-3.0-or-later
//! Rosela as an OpenID Connect provider: discovery, keys, the
//! authorization and token endpoints, user info and the registered
//! applications.

use crate::error::{ApiResult, ErrorBody};
use crate::extract::{Auth, Meta, authorization, session_token};
use axum::extract::{Path, Query, State};
use axum::response::{IntoResponse, Redirect, Response};
use axum::routing::{get, post, put};
use axum::{Form, Json, Router};
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use http::{HeaderMap, HeaderValue, StatusCode, header};
use rosela_app::App;
use rosela_app::dto::{
    AuthorizeQuery, List, SsoClient, SsoClientInput, SsoClientSecret, SsoClientUpdate,
    SsoConsentDecision, SsoConsentInfo, SsoConsentResult, TokenError, TokenRequest, TokenResponse,
    UserInfo,
};
use rosela_app::usecase::auth;
use rosela_app::usecase::sso_provider::{self as uc, Authorize};
use serde::Serialize;
use serde_json::Value;
use uuid::Uuid;

pub fn routes() -> Router<App> {
    Router::new()
        .route("/sso/.well-known/openid-configuration", get(discovery))
        .route("/sso/jwks", get(jwks))
        .route("/sso/authorize", get(authorize))
        .route("/sso/token", post(token))
        .route("/sso/consent", get(consent_info).post(decide_consent))
        .route("/sso/userinfo", get(userinfo).post(userinfo))
        .route("/sso/clients", get(clients).post(create_client))
        .route("/sso/clients/{client_id}", put(update_client))
        .route("/sso/clients/{client_id}/secret", post(rotate_secret))
}

/// The OpenID Connect discovery document, also served at
/// `/.well-known/openid-configuration`
#[utoipa::path(get, path = "/api/v1/sso/.well-known/openid-configuration", operation_id = "ssoDiscovery", tag = "sso",
    responses((status = 200, body = Object), (status = 404, body = ErrorBody)))]
pub async fn discovery(State(app): State<App>) -> ApiResult<Json<Value>> {
    Ok(Json(uc::discovery(&app).await?))
}

#[utoipa::path(get, path = "/api/v1/sso/jwks", operation_id = "ssoJwks", tag = "sso",
    responses((status = 200, body = Object), (status = 404, body = ErrorBody)))]
pub async fn jwks(State(app): State<App>) -> ApiResult<Json<Value>> {
    Ok(Json(uc::jwks(&app).await?))
}

/// Starts or completes a sign-in for an application. Without a session
/// the browser goes to the sign-in page and comes back here.
#[utoipa::path(get, path = "/api/v1/sso/authorize", operation_id = "ssoAuthorize", tag = "sso",
    params(AuthorizeQuery),
    responses((status = 303), (status = 422, body = ErrorBody)))]
pub async fn authorize(
    State(app): State<App>,
    Meta(meta): Meta,
    headers: HeaderMap,
    Query(q): Query<AuthorizeQuery>,
) -> ApiResult<Response> {
    let user = match session_token(&headers, app.config.cookie_name()) {
        Some((token, _)) => auth::authenticate(&app, &token)
            .await
            .ok()
            .map(|(session, principal)| (principal.user_id.0, session.created_at)),
        None => None,
    };
    Ok(match uc::authorize(&app, &meta, user, &q).await? {
        Authorize::Redirect(to) => Redirect::to(&to).into_response(),
        Authorize::Login(back) => {
            let next: String = url::form_urlencoded::byte_serialize(back.as_bytes()).collect();
            Redirect::to(&format!(
                "{}?next={next}",
                app.config.sso_provider.login_path
            ))
            .into_response()
        }
        Authorize::Consent(page) => Redirect::to(&page).into_response(),
    })
}

pub(crate) fn basic(headers: &HeaderMap) -> Option<(String, String)> {
    let value = headers
        .get(header::AUTHORIZATION)?
        .to_str()
        .ok()?
        .strip_prefix("Basic ")?;
    let decoded = String::from_utf8(STANDARD.decode(value.trim()).ok()?).ok()?;
    let (id, secret) = decoded.split_once(':')?;
    let unescape = |s: &str| {
        url::form_urlencoded::parse(format!("v={s}").as_bytes())
            .next()
            .map(|(_, v)| v.into_owned())
    };
    Some((unescape(id)?, unescape(secret)?))
}

/// What a 401 says about a missing, wrong or expired access token.
pub(crate) const INVALID_TOKEN: &str = "Bearer error=\"invalid_token\"";

pub(crate) fn challenge(res: &mut Response, value: &'static str) {
    res.headers_mut()
        .insert(header::WWW_AUTHENTICATE, HeaderValue::from_static(value));
}

/// The answer of a token endpoint that refuses a client; a 401 also names
/// how to authenticate.
pub(crate) fn token_refused(status: u16, body: &impl Serialize, realm: &'static str) -> Response {
    let status = StatusCode::from_u16(status).unwrap_or(StatusCode::BAD_REQUEST);
    let mut res = (status, Json(body)).into_response();
    if status == StatusCode::UNAUTHORIZED {
        challenge(&mut res, realm);
    }
    res
}

/// Exchanges an authorization code for an access token and an ID token
#[utoipa::path(post, path = "/api/v1/sso/token", operation_id = "ssoToken", tag = "sso",
    request_body(content = TokenRequest, content_type = "application/x-www-form-urlencoded"),
    responses((status = 200, body = TokenResponse), (status = 400, body = TokenError), (status = 401, body = TokenError)))]
pub async fn token(
    State(app): State<App>,
    Meta(meta): Meta,
    headers: HeaderMap,
    Form(req): Form<TokenRequest>,
) -> Response {
    match uc::token(&app, &meta, basic(&headers), &req).await {
        Ok(t) => Json(t).into_response(),
        Err(f) => token_refused(f.status, &f.body, "Basic realm=\"rosela\""),
    }
}

/// Claims about the user of an access token
#[utoipa::path(get, path = "/api/v1/sso/userinfo", operation_id = "ssoUserinfo", tag = "sso",
    responses((status = 200, body = UserInfo), (status = 401, body = ErrorBody)))]
pub async fn userinfo(State(app): State<App>, headers: HeaderMap) -> ApiResult<Response> {
    let bearer = authorization(&headers, "Bearer").unwrap_or_default();
    match uc::userinfo(&app, bearer).await {
        Ok(u) => Ok(Json(u).into_response()),
        Err(rosela_app::AppError::Unauthenticated(_)) => {
            let mut res = StatusCode::UNAUTHORIZED.into_response();
            challenge(&mut res, INVALID_TOKEN);
            Ok(res)
        }
        Err(e) => Err(e.into()),
    }
}

#[utoipa::path(get, path = "/api/v1/sso/clients", operation_id = "listSsoClients", tag = "sso",
    responses((status = 200, body = List<SsoClient>), (status = 403, body = ErrorBody)))]
pub async fn clients(State(app): State<App>, a: Auth) -> ApiResult<Json<List<SsoClient>>> {
    Ok(Json(List {
        items: uc::clients(&app, &a.principal).await?,
    }))
}

/// Registers an application; its secret is shown only in this answer
#[utoipa::path(post, path = "/api/v1/sso/clients", operation_id = "createSsoClient", tag = "sso",
    request_body = SsoClientInput,
    responses((status = 201, body = SsoClientSecret), (status = 403, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn create_client(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Json(req): Json<SsoClientInput>,
) -> ApiResult<(StatusCode, Json<SsoClientSecret>)> {
    Ok((
        StatusCode::CREATED,
        Json(uc::create_client(&app, &meta, &a.principal, &req).await?),
    ))
}

#[utoipa::path(put, path = "/api/v1/sso/clients/{client_id}", operation_id = "updateSsoClient", tag = "sso",
    params(("client_id" = Uuid, Path)), request_body = SsoClientUpdate,
    responses((status = 200, body = SsoClient), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody)))]
pub async fn update_client(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path(id): Path<Uuid>,
    Json(req): Json<SsoClientUpdate>,
) -> ApiResult<Json<SsoClient>> {
    Ok(Json(
        uc::update_client(&app, &meta, &a.principal, id, &req).await?,
    ))
}

/// Gives a confidential application a new secret
#[utoipa::path(post, path = "/api/v1/sso/clients/{client_id}/secret", operation_id = "rotateSsoSecret", tag = "sso",
    params(("client_id" = Uuid, Path)),
    responses((status = 200, body = SsoClientSecret), (status = 403, body = ErrorBody), (status = 409, body = ErrorBody)))]
pub async fn rotate_secret(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path(id): Path<Uuid>,
) -> ApiResult<Json<SsoClientSecret>> {
    Ok(Json(
        uc::rotate_secret(&app, &meta, &a.principal, id).await?,
    ))
}

#[derive(Debug, serde::Deserialize, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ConsentQuery {
    pub client_id: String,
    pub scope: Option<String>,
}

/// The application and scopes the consent page asks about
#[utoipa::path(get, path = "/api/v1/sso/consent", operation_id = "getSsoConsent", tag = "sso",
    params(ConsentQuery),
    responses((status = 200, body = SsoConsentInfo), (status = 401, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn consent_info(
    State(app): State<App>,
    _a: Auth,
    Query(q): Query<ConsentQuery>,
) -> ApiResult<Json<SsoConsentInfo>> {
    Ok(Json(
        uc::consent_info(&app, &q.client_id, q.scope.as_deref()).await?,
    ))
}

/// The signed-in user's answer on the consent page
#[utoipa::path(post, path = "/api/v1/sso/consent", operation_id = "decideSsoConsent", tag = "sso",
    request_body = SsoConsentDecision,
    responses((status = 200, body = SsoConsentResult), (status = 401, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn decide_consent(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Json(req): Json<SsoConsentDecision>,
) -> ApiResult<Json<SsoConsentResult>> {
    Ok(Json(
        uc::decide_consent(&app, &meta, a.principal.user_id.0, &req).await?,
    ))
}
