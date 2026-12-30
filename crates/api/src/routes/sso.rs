// SPDX-License-Identifier: AGPL-3.0-or-later
//! Single sign-on (OpenID Connect) for browsers.

use crate::error::{ApiResult, ErrorBody};
use crate::extract::{Auth, Meta, PendingAuth, cookie};
use crate::routes::auth::{browser_cookies, cookie_header};
use axum::extract::{Query, State};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use http::{HeaderMap, HeaderValue, StatusCode, header};
use rosela_app::App;
use rosela_app::dto::{List, MfaMethods, SsoCallback, SsoIdentity, SsoRedirect, SsoStatus};
use rosela_app::usecase::{auth, sso};

pub fn routes() -> Router<App> {
    Router::new()
        .route("/auth/oidc", get(status))
        .route("/auth/oidc/start", get(start))
        .route("/auth/oidc/callback", get(callback))
        .route("/auth/oidc/link", post(link))
        .route("/auth/oidc/identities", get(identities).delete(unlink))
        .route("/auth/mfa/methods", get(mfa_methods))
}

/// Ties the provider's callback to the browser that started the sign-in.
const FLOW_COOKIE: &str = "rosela_oidc";
const FLOW_COOKIE_SECS: u64 = 600;

fn app_path(app: &App, path: &str) -> String {
    let base = app
        .sso
        .as_ref()
        .map(|s| s.app_url())
        .unwrap_or("/")
        .trim_end_matches('/');
    format!("{base}/{path}")
}

fn redirect(to: &str, cookies: Vec<HeaderValue>) -> Response {
    let mut res = StatusCode::SEE_OTHER.into_response();
    if let Ok(v) = HeaderValue::from_str(to) {
        res.headers_mut().insert(header::LOCATION, v);
    }
    for c in cookies {
        res.headers_mut().append(header::SET_COOKIE, c);
    }
    res
}

/// Whether single sign-on is offered, and the provider's name
#[utoipa::path(get, path = "/api/v1/auth/oidc", operation_id = "ssoStatus", tag = "auth",
    responses((status = 200, body = SsoStatus)))]
pub async fn status(State(app): State<App>) -> Json<SsoStatus> {
    Json(SsoStatus {
        enabled: app.sso.is_some(),
        label: app.sso.as_ref().map(|s| s.label().to_owned()),
    })
}

/// Sends the browser to the identity provider
#[utoipa::path(get, path = "/api/v1/auth/oidc/start", operation_id = "ssoStart", tag = "auth",
    responses((status = 303, description = "Redirect to the provider"), (status = 404, body = ErrorBody)))]
pub async fn start(State(app): State<App>) -> ApiResult<Response> {
    let (url, binding) = sso::start(&app, None).await?;
    let c = cookie_header(&app, FLOW_COOKIE, &binding, FLOW_COOKIE_SECS);
    Ok(redirect(&url, vec![c]))
}

/// Starts linking a provider account to the signed-in account
#[utoipa::path(post, path = "/api/v1/auth/oidc/link", operation_id = "ssoLink", tag = "auth",
    responses((status = 200, body = SsoRedirect), (status = 404, body = ErrorBody)))]
pub async fn link(State(app): State<App>, a: Auth) -> ApiResult<Response> {
    let (url, binding) = sso::start(&app, Some(&a.session)).await?;
    let mut res = Json(SsoRedirect {
        authorization_url: url,
    })
    .into_response();
    res.headers_mut().append(
        header::SET_COOKIE,
        cookie_header(&app, FLOW_COOKIE, &binding, FLOW_COOKIE_SECS),
    );
    Ok(res)
}

/// Where the provider sends the browser back
///
/// Redirects to the web app: home, the sign-in page for the second factor
/// (`?sso=mfa`), the account security page after linking, or the sign-in
/// page with `?sso_error=<code>`.
#[utoipa::path(get, path = "/api/v1/auth/oidc/callback", operation_id = "ssoCallback", tag = "auth",
    params(SsoCallback), responses((status = 303, description = "Redirect to the web app")))]
pub async fn callback(
    State(app): State<App>,
    Meta(meta): Meta,
    headers: HeaderMap,
    Query(q): Query<SsoCallback>,
) -> Response {
    let clear = cookie_header(&app, FLOW_COOKIE, "", 0);
    let binding = cookie(&headers, FLOW_COOKIE);
    let result = match (&q.error, &q.state, &q.code) {
        (None, Some(state), Some(code)) => {
            sso::callback(&app, &meta, binding.as_deref(), state, code).await
        }
        _ => Err(rosela_app::AppError::Unauthenticated("auth.sso_cancelled")),
    };
    match result {
        Ok(sso::CallbackResult::SignedIn(outcome)) => {
            let mut cookies = browser_cookies(&app, &outcome);
            cookies.push(clear);
            let to = if outcome.session.mfa_pending {
                app_path(&app, "login?sso=mfa")
            } else {
                app_path(&app, "")
            };
            redirect(&to, cookies)
        }
        Ok(sso::CallbackResult::Linked) => {
            redirect(&app_path(&app, "settings/security?sso=linked"), vec![clear])
        }
        Err(err) => {
            let code = err.code();
            redirect(
                &app_path(&app, &format!("login?sso_error={code}")),
                vec![clear],
            )
        }
    }
}

/// Second factors of the account that is waiting to sign in
#[utoipa::path(get, path = "/api/v1/auth/mfa/methods", operation_id = "pendingMfaMethods", tag = "auth",
    responses((status = 200, body = MfaMethods), (status = 401, body = ErrorBody)))]
pub async fn mfa_methods(
    State(app): State<App>,
    pending: PendingAuth,
) -> ApiResult<Json<MfaMethods>> {
    let session = auth::pending_session(&app, &pending.token).await?;
    Ok(Json(MfaMethods {
        mfa_methods: auth::pending_mfa_methods(&app, &session).await?,
        csrf_token: session.csrf_token.clone(),
    }))
}

#[utoipa::path(get, path = "/api/v1/auth/oidc/identities", operation_id = "listSsoIdentities", tag = "auth",
    responses((status = 200, body = List<SsoIdentity>)))]
pub async fn identities(State(app): State<App>, a: Auth) -> ApiResult<Json<List<SsoIdentity>>> {
    Ok(Json(List {
        items: sso::identities(&app, &a.session).await?,
    }))
}

/// Removes the provider accounts linked to the signed-in account
#[utoipa::path(delete, path = "/api/v1/auth/oidc/identities", operation_id = "unlinkSsoIdentities", tag = "auth",
    responses((status = 204)))]
pub async fn unlink(State(app): State<App>, Meta(meta): Meta, a: Auth) -> ApiResult<StatusCode> {
    sso::unlink(&app, &meta, &a.session).await?;
    Ok(StatusCode::NO_CONTENT)
}
