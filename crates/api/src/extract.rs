// SPDX-License-Identifier: AGPL-3.0-or-later
//! Extractors for request facts and the signed-in user.

use crate::{CLIENT_HEADER, CSRF_HEADER, DEVICE_HEADER, REQUEST_ID, error::ApiError};
use axum::extract::{ConnectInfo, FromRequestParts};
use http::request::Parts;
use http::{HeaderMap, Method, header};
use rosela_app::sessions::Session;
use rosela_app::usecase::auth;
use rosela_app::{App, AppError, RequestMeta};
use rosela_auth::authz::Principal;
use std::net::SocketAddr;

/// IP address and request ID for audit events.
pub struct Meta(pub RequestMeta);

impl FromRequestParts<App> for Meta {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, app: &App) -> Result<Self, Self::Rejection> {
        let peer = parts
            .extensions
            .get::<ConnectInfo<SocketAddr>>()
            .map(|c| c.0.ip().to_string());
        let forwarded = app
            .config
            .server
            .trust_proxy_headers
            .then(|| {
                parts
                    .headers
                    .get("x-forwarded-for")
                    .and_then(|v| v.to_str().ok())
            })
            .flatten()
            // The reverse proxy appends the client address last.
            .and_then(|v| v.rsplit(',').next())
            .map(|v| v.trim().to_owned());
        let request_id = parts
            .headers
            .get(REQUEST_ID)
            .and_then(|v| v.to_str().ok())
            .map(str::to_owned);
        let user_agent = parts
            .headers
            .get(header::USER_AGENT)
            .and_then(|v| v.to_str().ok())
            .map(|v| v.chars().take(200).collect());
        let device_id = parts
            .headers
            .get(DEVICE_HEADER)
            .and_then(|v| v.to_str().ok())
            .map(str::to_owned)
            .or_else(|| cookie(&parts.headers, app.config.device_cookie_name()));
        Ok(Meta(RequestMeta {
            ip: forwarded.or(peer),
            request_id,
            user_agent,
            device_id,
        }))
    }
}

/// Where the session token came from. Cookie requests must pass the CSRF
/// check on every method that changes data; bearer requests cannot be
/// forged by another site, so they need none.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TokenSource {
    Cookie,
    Bearer,
}

pub fn session_token(headers: &HeaderMap, cookie_name: &str) -> Option<(String, TokenSource)> {
    if let Some(bearer) = headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
    {
        return Some((bearer.trim().to_owned(), TokenSource::Bearer));
    }
    cookie(headers, cookie_name).map(|value| (value, TokenSource::Cookie))
}

/// Value of one cookie in the request.
pub fn cookie(headers: &HeaderMap, name: &str) -> Option<String> {
    headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(';'))
        .filter_map(|pair| pair.trim().split_once('='))
        .find(|(n, _)| *n == name)
        .map(|(_, value)| value.to_owned())
}

fn is_safe(method: &Method) -> bool {
    matches!(*method, Method::GET | Method::HEAD | Method::OPTIONS)
}

pub fn check_csrf(parts: &Parts, source: TokenSource, session: &Session) -> Result<(), ApiError> {
    if source == TokenSource::Bearer || is_safe(&parts.method) {
        return Ok(());
    }
    let sent = parts
        .headers
        .get(CSRF_HEADER)
        .and_then(|v| v.to_str().ok())
        .unwrap_or_default();
    if rosela_auth::token::constant_time_eq(sent, &session.csrf_token) {
        Ok(())
    } else {
        Err(AppError::Forbidden {
            permission: "csrf".into(),
        }
        .into())
    }
}

/// A fully signed-in user (password and, if enabled, second factor).
pub struct Auth {
    pub token: String,
    pub session: Session,
    pub principal: Principal,
}

impl FromRequestParts<App> for Auth {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, app: &App) -> Result<Self, Self::Rejection> {
        let (token, source) = session_token(&parts.headers, app.config.cookie_name())
            .ok_or(AppError::Unauthenticated("auth.session_missing"))?;
        let (session, principal) = auth::authenticate(app, &token).await?;
        check_csrf(parts, source, &session)?;
        Ok(Auth {
            token,
            session,
            principal,
        })
    }
}

/// A session that still waits for its second factor.
pub struct PendingAuth {
    pub token: String,
}

impl FromRequestParts<App> for PendingAuth {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, app: &App) -> Result<Self, Self::Rejection> {
        let (token, source) = session_token(&parts.headers, app.config.cookie_name())
            .ok_or(AppError::Unauthenticated("auth.session_missing"))?;
        let session = auth::pending_session(app, &token).await?;
        check_csrf(parts, source, &session)?;
        Ok(PendingAuth { token })
    }
}

/// True for native clients (desktop, mobile) that keep the token themselves.
pub fn is_native_client(headers: &HeaderMap) -> bool {
    headers.get(CLIENT_HEADER).and_then(|v| v.to_str().ok()) == Some("native")
}

/// A paired kiosk or queue display (`Authorization: Device <token>`).
pub struct DeviceAuth(pub rosela_app::dto::DeviceSelf);

impl FromRequestParts<App> for DeviceAuth {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, app: &App) -> Result<Self, Self::Rejection> {
        let token = parts
            .headers
            .get(header::AUTHORIZATION)
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.strip_prefix("Device "))
            .map(str::trim)
            .filter(|t| !t.is_empty())
            .ok_or(AppError::Unauthenticated("device.invalid"))?;
        Ok(DeviceAuth(
            rosela_app::usecase::devices::authenticate(app, token).await?,
        ))
    }
}

/// The cookie of a patient portal session.
pub const PORTAL_COOKIE: &str = "rosela_portal";

/// The cookie that makes a browser known to the portal accounts it signed
/// in to, so that other people's failed tries do not turn it away.
pub const PORTAL_DEVICE_COOKIE: &str = "rosela_portal_device";

/// A patient signed in to the portal (cookie only; requests that change
/// data carry the portal session's CSRF token).
pub struct PortalAuth {
    pub token: String,
    pub session: rosela_app::usecase::portal::PortalSession,
}

impl FromRequestParts<App> for PortalAuth {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, app: &App) -> Result<Self, Self::Rejection> {
        let token = cookie(&parts.headers, PORTAL_COOKIE)
            .filter(|t| !t.is_empty())
            .ok_or(AppError::Unauthenticated("portal.session_missing"))?;
        let session = rosela_app::usecase::portal::authenticate(app, &token).await?;
        if !is_safe(&parts.method) {
            let sent = parts
                .headers
                .get(CSRF_HEADER)
                .and_then(|v| v.to_str().ok())
                .unwrap_or_default();
            if !rosela_auth::token::constant_time_eq(sent, &session.csrf_token) {
                return Err(AppError::Forbidden {
                    permission: "csrf".into(),
                }
                .into());
            }
        }
        Ok(PortalAuth { token, session })
    }
}
