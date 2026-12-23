// SPDX-License-Identifier: AGPL-3.0-or-later
use crate::error::{ApiResult, ErrorBody};
use crate::extract::{Auth, Meta, PendingAuth, is_native_client};
use axum::Json;
use axum::extract::State;
use axum::response::{IntoResponse, Response};
use http::{HeaderMap, HeaderValue, StatusCode, header};
use rosela_app::App;
use rosela_app::dto::{
    LoginRequest, LoginResponse, Me, MfaVerifyRequest, RecoveryCodes, TotpConfirmRequest,
    TotpSetupResponse,
};
use rosela_app::usecase::auth::{self, LoginOutcome};

fn session_cookie(app: &App, token: &str, max_age_secs: u64) -> HeaderValue {
    let secure = if app.config.security.cookie_secure {
        "; Secure"
    } else {
        ""
    };
    let value = format!(
        "{}={token}; Path=/; HttpOnly; SameSite=Lax; Max-Age={max_age_secs}{secure}",
        app.config.cookie_name()
    );
    HeaderValue::from_str(&value).unwrap_or_else(|_| HeaderValue::from_static(""))
}

fn login_response(app: &App, native: bool, outcome: LoginOutcome) -> Response {
    let body = LoginResponse {
        status: outcome.status,
        csrf_token: outcome.session.csrf_token.clone(),
        access_token: native.then(|| outcome.token.clone()),
    };
    if native {
        return Json(body).into_response();
    }
    let max_age = app.config.session.absolute_minutes * 60;
    let mut res = Json(body).into_response();
    res.headers_mut().insert(
        header::SET_COOKIE,
        session_cookie(app, &outcome.token, max_age),
    );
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
    let outcome = auth::login(&app, &meta, &req.username, &req.password).await?;
    Ok(login_response(&app, is_native_client(&headers), outcome))
}

/// Completes a login that needs a second factor. Issues a new session token.
#[utoipa::path(post, path = "/api/v1/auth/mfa/verify", operation_id = "verifyMfa", tag = "auth", request_body = MfaVerifyRequest,
    responses((status = 200, body = LoginResponse), (status = 401, body = ErrorBody)))]
pub async fn verify_mfa(
    State(app): State<App>,
    Meta(meta): Meta,
    pending: PendingAuth,
    headers: HeaderMap,
    Json(req): Json<MfaVerifyRequest>,
) -> ApiResult<Response> {
    let outcome = auth::verify_mfa(&app, &meta, &pending.token, &req.code).await?;
    Ok(login_response(&app, is_native_client(&headers), outcome))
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
