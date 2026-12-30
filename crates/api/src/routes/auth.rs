// SPDX-License-Identifier: AGPL-3.0-or-later
use crate::error::{ApiResult, ErrorBody};
use crate::extract::{Auth, Meta, PendingAuth, is_native_client};
use axum::extract::{Path, State};
use axum::response::{IntoResponse, Response};
use axum::routing::{delete, get, post};
use axum::{Json, Router};
use http::{HeaderMap, HeaderValue, StatusCode, header};
use rosela_app::App;
use rosela_app::dto::{
    List, LoginRequest, LoginResponse, Me, MfaVerifyRequest, PasskeyAdded, PasskeyInfo,
    PasskeyLoginRequest, PasskeyOptions, PasskeyRegisterRequest, RecoveryCodes, RefreshRequest,
    RevokedSessions, SecurityNotification, SessionInfo, TotpConfirmRequest, TotpSetupResponse,
};
use rosela_app::sessions::SessionKind;
use rosela_app::usecase::auth::{self, LoginOutcome};
use rosela_app::usecase::passkeys;
use uuid::Uuid;

pub fn routes() -> Router<App> {
    Router::new()
        .route("/auth/login", post(login))
        .route("/auth/mfa/verify", post(verify_mfa))
        .route("/auth/logout", post(logout))
        .route("/auth/me", get(me))
        .route("/auth/mfa/totp/setup", post(totp_setup))
        .route("/auth/mfa/totp/confirm", post(totp_confirm))
        .route("/auth/refresh", post(refresh))
        .route("/auth/passkeys", get(list_passkeys))
        .route(
            "/auth/passkeys/register/start",
            post(passkey_register_start),
        )
        .route(
            "/auth/passkeys/register/finish",
            post(passkey_register_finish),
        )
        .route("/auth/passkeys/{passkey_id}", delete(delete_passkey))
        .route("/auth/mfa/passkey/start", post(passkey_sign_in_start))
        .route("/auth/mfa/passkey/finish", post(passkey_sign_in_finish))
        .route("/auth/sessions", get(list_sessions))
        .route("/auth/sessions/revoke-others", post(revoke_other_sessions))
        .route("/auth/sessions/{session_id}", delete(revoke_session))
        .route("/auth/notifications", get(list_notifications))
        .route(
            "/auth/notifications/read-all",
            post(mark_all_notifications_read),
        )
        .route(
            "/auth/notifications/{notification_id}/read",
            post(mark_notification_read),
        )
}

/// Browsers keep the device cookie for 400 days, the most they allow.
const DEVICE_COOKIE_SECS: u64 = 400 * 86_400;

pub(crate) fn cookie_header(app: &App, name: &str, value: &str, max_age_secs: u64) -> HeaderValue {
    let secure = if app.config.security.cookie_secure {
        "; Secure"
    } else {
        ""
    };
    let value =
        format!("{name}={value}; Path=/; HttpOnly; SameSite=Lax; Max-Age={max_age_secs}{secure}");
    HeaderValue::from_str(&value).unwrap_or_else(|_| HeaderValue::from_static(""))
}

fn session_cookie(app: &App, token: &str, max_age_secs: u64) -> HeaderValue {
    cookie_header(app, app.config.cookie_name(), token, max_age_secs)
}

fn kind(headers: &HeaderMap) -> SessionKind {
    if is_native_client(headers) {
        SessionKind::Native
    } else {
        SessionKind::Browser
    }
}

fn login_response(app: &App, outcome: LoginOutcome) -> Response {
    let native = outcome.session.kind == SessionKind::Native;
    let body = LoginResponse {
        status: outcome.status,
        csrf_token: outcome.session.csrf_token.clone(),
        access_token: native.then(|| outcome.tokens.token.clone()),
        refresh_token: outcome.tokens.refresh_token.clone().filter(|_| native),
        expires_in: native.then_some(outcome.tokens.expires_in),
        device_id: outcome.new_device_id.clone().filter(|_| native),
        mfa_methods: (!outcome.mfa_methods.is_empty()).then(|| outcome.mfa_methods.clone()),
    };
    let mut res = Json(body).into_response();
    if native {
        return res;
    }
    for c in browser_cookies(app, &outcome) {
        res.headers_mut().append(header::SET_COOKIE, c);
    }
    res
}

/// The session cookie and, for a new browser, the device cookie.
pub(crate) fn browser_cookies(app: &App, outcome: &LoginOutcome) -> Vec<HeaderValue> {
    let max_age = app.config.session.absolute_minutes * 60;
    let mut cookies = vec![session_cookie(app, &outcome.tokens.token, max_age)];
    if let Some(device) = &outcome.new_device_id {
        cookies.push(cookie_header(
            app,
            app.config.device_cookie_name(),
            device,
            DEVICE_COOKIE_SECS,
        ));
    }
    cookies
}

/// Signs in with username and password. Browsers receive an HttpOnly
/// cookie; native clients (`X-Rosela-Client: native`) receive the token.
#[utoipa::path(post, path = "/api/v1/auth/login", operation_id = "login", tag = "auth", request_body = LoginRequest,
    responses((status = 200, body = LoginResponse), (status = 401, body = ErrorBody), (status = 429, body = ErrorBody)))]
pub async fn login(
    State(app): State<App>,
    Meta(meta): Meta,
    headers: HeaderMap,
    Json(req): Json<LoginRequest>,
) -> ApiResult<Response> {
    let outcome = auth::login(&app, &meta, &req.username, &req.password, kind(&headers)).await?;
    Ok(login_response(&app, outcome))
}

/// Completes a login that needs a second factor. Issues a new session token.
#[utoipa::path(post, path = "/api/v1/auth/mfa/verify", operation_id = "verifyMfa", tag = "auth", request_body = MfaVerifyRequest,
    responses((status = 200, body = LoginResponse), (status = 401, body = ErrorBody)))]
pub async fn verify_mfa(
    State(app): State<App>,
    Meta(meta): Meta,
    pending: PendingAuth,
    Json(req): Json<MfaVerifyRequest>,
) -> ApiResult<Response> {
    let outcome = auth::verify_mfa(&app, &meta, &pending.token, &req.code).await?;
    Ok(login_response(&app, outcome))
}

#[utoipa::path(post, path = "/api/v1/auth/logout", operation_id = "logout", tag = "auth", responses((status = 204)))]
pub async fn logout(State(app): State<App>, Meta(meta): Meta, a: Auth) -> ApiResult<Response> {
    auth::logout(&app, &meta, &a.token, &a.session).await?;
    let mut res = StatusCode::NO_CONTENT.into_response();
    res.headers_mut()
        .insert(header::SET_COOKIE, session_cookie(&app, "", 0));
    Ok(res)
}

/// The signed-in user, their facilities and permissions per facility.
#[utoipa::path(get, path = "/api/v1/auth/me", operation_id = "getMe", tag = "auth", responses((status = 200, body = Me), (status = 401, body = ErrorBody)))]
pub async fn me(State(app): State<App>, a: Auth) -> ApiResult<Json<Me>> {
    Ok(Json(auth::me(&app, &a.session, &a.principal).await?))
}

#[utoipa::path(post, path = "/api/v1/auth/mfa/totp/setup", operation_id = "startTotpSetup", tag = "auth",
    responses((status = 200, body = TotpSetupResponse), (status = 409, body = ErrorBody)))]
pub async fn totp_setup(State(app): State<App>, a: Auth) -> ApiResult<Json<TotpSetupResponse>> {
    Ok(Json(auth::start_totp(&app, &a.principal).await?))
}

/// Turns MFA on and returns ten one-time recovery codes. Signs out every
/// other session of the user.
#[utoipa::path(post, path = "/api/v1/auth/mfa/totp/confirm", operation_id = "confirmTotp", tag = "auth", request_body = TotpConfirmRequest,
    responses((status = 200, body = RecoveryCodes), (status = 422, body = ErrorBody)))]
pub async fn totp_confirm(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Json(req): Json<TotpConfirmRequest>,
) -> ApiResult<Json<RecoveryCodes>> {
    Ok(Json(
        auth::confirm_totp(&app, &meta, &a.principal, a.session.id, &req.code).await?,
    ))
}

/// Native clients: trades a refresh token for a new access token and a new
/// refresh token. The old refresh token stops working; presenting it again
/// signs the device out.
#[utoipa::path(post, path = "/api/v1/auth/refresh", operation_id = "refreshToken", tag = "auth", request_body = RefreshRequest,
    responses((status = 200, body = LoginResponse), (status = 401, body = ErrorBody), (status = 429, body = ErrorBody)))]
pub async fn refresh(
    State(app): State<App>,
    Meta(meta): Meta,
    Json(req): Json<RefreshRequest>,
) -> ApiResult<Json<LoginResponse>> {
    let (tokens, session) = auth::refresh(&app, &meta, &req.refresh_token).await?;
    Ok(Json(LoginResponse {
        status: rosela_app::dto::LoginStatus::Ok,
        csrf_token: session.csrf_token,
        access_token: Some(tokens.token),
        refresh_token: tokens.refresh_token,
        expires_in: Some(tokens.expires_in),
        device_id: None,
        mfa_methods: None,
    }))
}

/// Devices where the current user is signed in.
#[utoipa::path(get, path = "/api/v1/auth/sessions", operation_id = "listSessions", tag = "auth",
    responses((status = 200, body = List<SessionInfo>)))]
pub async fn list_sessions(State(app): State<App>, a: Auth) -> ApiResult<Json<List<SessionInfo>>> {
    Ok(Json(List {
        items: auth::list_sessions(&app, &a.session).await?,
    }))
}

/// Signs out one device of the current user.
#[utoipa::path(delete, path = "/api/v1/auth/sessions/{session_id}", operation_id = "revokeSession", tag = "auth",
    params(("session_id" = Uuid, Path)), responses((status = 204), (status = 404, body = ErrorBody)))]
pub async fn revoke_session(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path(session_id): Path<Uuid>,
) -> ApiResult<StatusCode> {
    auth::revoke_session(&app, &meta, &a.session, session_id).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Signs out every other device of the current user.
#[utoipa::path(post, path = "/api/v1/auth/sessions/revoke-others", operation_id = "revokeOtherSessions", tag = "auth",
    responses((status = 200, body = RevokedSessions)))]
pub async fn revoke_other_sessions(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
) -> ApiResult<Json<RevokedSessions>> {
    Ok(Json(
        auth::revoke_other_sessions(&app, &meta, &a.session).await?,
    ))
}

/// Security notices for the current user, newest first.
#[utoipa::path(get, path = "/api/v1/auth/notifications", operation_id = "listNotifications", tag = "auth",
    responses((status = 200, body = List<SecurityNotification>)))]
pub async fn list_notifications(
    State(app): State<App>,
    a: Auth,
) -> ApiResult<Json<List<SecurityNotification>>> {
    Ok(Json(List {
        items: auth::list_notifications(&app, &a.session).await?,
    }))
}

#[utoipa::path(post, path = "/api/v1/auth/notifications/{notification_id}/read", operation_id = "markNotificationRead", tag = "auth",
    params(("notification_id" = Uuid, Path)), responses((status = 204)))]
pub async fn mark_notification_read(
    State(app): State<App>,
    a: Auth,
    Path(notification_id): Path<Uuid>,
) -> ApiResult<StatusCode> {
    auth::mark_notifications_read(&app, &a.session, Some(notification_id)).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(post, path = "/api/v1/auth/notifications/read-all", operation_id = "markAllNotificationsRead", tag = "auth",
    responses((status = 204)))]
pub async fn mark_all_notifications_read(State(app): State<App>, a: Auth) -> ApiResult<StatusCode> {
    auth::mark_notifications_read(&app, &a.session, None).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// The current user's passkeys.
#[utoipa::path(get, path = "/api/v1/auth/passkeys", operation_id = "listPasskeys", tag = "auth",
    responses((status = 200, body = List<PasskeyInfo>)))]
pub async fn list_passkeys(State(app): State<App>, a: Auth) -> ApiResult<Json<List<PasskeyInfo>>> {
    Ok(Json(List {
        items: passkeys::list(&app, &a.session).await?,
    }))
}

/// Starts adding a passkey: options for `navigator.credentials.create()`.
#[utoipa::path(post, path = "/api/v1/auth/passkeys/register/start", operation_id = "startPasskeyRegistration", tag = "auth",
    responses((status = 200, body = PasskeyOptions), (status = 409, body = ErrorBody)))]
pub async fn passkey_register_start(
    State(app): State<App>,
    a: Auth,
) -> ApiResult<Json<PasskeyOptions>> {
    Ok(Json(passkeys::start_registration(&app, &a.session).await?))
}

/// Stores the new passkey. The account's first second factor also turns
/// two-step verification on, returns recovery codes and signs out every
/// other session.
#[utoipa::path(post, path = "/api/v1/auth/passkeys/register/finish", operation_id = "finishPasskeyRegistration", tag = "auth",
    request_body = PasskeyRegisterRequest,
    responses((status = 201, body = PasskeyAdded), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn passkey_register_finish(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Json(req): Json<PasskeyRegisterRequest>,
) -> ApiResult<(StatusCode, Json<PasskeyAdded>)> {
    let added =
        passkeys::finish_registration(&app, &meta, &a.session, &req.name, &req.credential).await?;
    Ok((StatusCode::CREATED, Json(added)))
}

/// Removes a passkey. The account's only second factor cannot be removed.
#[utoipa::path(delete, path = "/api/v1/auth/passkeys/{passkey_id}", operation_id = "deletePasskey", tag = "auth",
    params(("passkey_id" = Uuid, Path)),
    responses((status = 204), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody)))]
pub async fn delete_passkey(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path(passkey_id): Path<Uuid>,
) -> ApiResult<StatusCode> {
    passkeys::delete(&app, &meta, &a.session, passkey_id).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Second factor with a passkey, step 1: options for `navigator.credentials.get()`.
#[utoipa::path(post, path = "/api/v1/auth/mfa/passkey/start", operation_id = "startPasskeySignIn", tag = "auth",
    responses((status = 200, body = PasskeyOptions), (status = 401, body = ErrorBody), (status = 409, body = ErrorBody)))]
pub async fn passkey_sign_in_start(
    State(app): State<App>,
    pending: PendingAuth,
) -> ApiResult<Json<PasskeyOptions>> {
    Ok(Json(passkeys::start_sign_in(&app, &pending.token).await?))
}

/// Second factor with a passkey, step 2: checks the signature and completes
/// the sign-in with a new session token.
#[utoipa::path(post, path = "/api/v1/auth/mfa/passkey/finish", operation_id = "finishPasskeySignIn", tag = "auth",
    request_body = PasskeyLoginRequest,
    responses((status = 200, body = LoginResponse), (status = 401, body = ErrorBody), (status = 409, body = ErrorBody)))]
pub async fn passkey_sign_in_finish(
    State(app): State<App>,
    Meta(meta): Meta,
    pending: PendingAuth,
    Json(req): Json<PasskeyLoginRequest>,
) -> ApiResult<Response> {
    let outcome = passkeys::finish_sign_in(&app, &meta, &pending.token, &req.credential).await?;
    Ok(login_response(&app, outcome))
}
