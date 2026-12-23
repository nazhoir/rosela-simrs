// SPDX-License-Identifier: AGPL-3.0-or-later
use crate::error::{ApiResult, ErrorBody};
use crate::extract::{Auth, Meta, PendingAuth, is_native_client};
use axum::Json;
use axum::extract::{Path, State};
use axum::response::{IntoResponse, Response};
use http::{HeaderMap, HeaderValue, StatusCode, header};
use rosela_app::App;
use rosela_app::dto::{
    List, LoginRequest, LoginResponse, Me, MfaVerifyRequest, RecoveryCodes, RefreshRequest,
    RevokedSessions, SecurityNotification, SessionInfo, TotpConfirmRequest, TotpSetupResponse,
};
use rosela_app::sessions::SessionKind;
use rosela_app::usecase::auth::{self, LoginOutcome};
use uuid::Uuid;

/// Browsers keep the device cookie for 400 days, the most they allow.
const DEVICE_COOKIE_SECS: u64 = 400 * 86_400;

fn cookie_header(app: &App, name: &str, value: &str, max_age_secs: u64) -> HeaderValue {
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
    };
    let mut res = Json(body).into_response();
    if native {
        return res;
    }
    let max_age = app.config.session.absolute_minutes * 60;
    let headers = res.headers_mut();
    headers.append(
        header::SET_COOKIE,
        session_cookie(app, &outcome.tokens.token, max_age),
    );
    if let Some(device) = &outcome.new_device_id {
        headers.append(
            header::SET_COOKIE,
            cookie_header(
                app,
                app.config.device_cookie_name(),
                device,
                DEVICE_COOKIE_SECS,
            ),
        );
    }
    res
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
        auth::confirm_totp(&app, &meta, &a.principal, &req.code).await?,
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
