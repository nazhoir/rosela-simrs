// SPDX-License-Identifier: AGPL-3.0-or-later
//! `Idempotency-Key` middleware. A signed-in client may send the header on
//! POST, PUT, PATCH and DELETE; repeating the same request with the same
//! key returns the first response (with `Idempotent-Replayed: true`)
//! instead of running it again. Reusing a key for a different request is
//! refused, and so is a repeat that arrives while the first still runs.

use crate::error::ApiError;
use crate::extract::{check_csrf, session_token};
use axum::body::{Body, Bytes};
use axum::extract::{Request, State};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use http::{HeaderName, HeaderValue, Method, header};
use rosela_app::usecase::{auth, idempotency};
use rosela_app::{App, AppError};

pub const KEY_HEADER: HeaderName = HeaderName::from_static("idempotency-key");
pub const REPLAYED_HEADER: HeaderName = HeaderName::from_static("idempotent-replayed");
const BODY_LIMIT: usize = 1024 * 1024;

pub async fn layer(State(app): State<App>, req: Request, next: Next) -> Response {
    match handle(&app, req, next).await {
        Ok(res) => res,
        Err(err) => err.into_response(),
    }
}

async fn handle(app: &App, req: Request, next: Next) -> Result<Response, ApiError> {
    let unsafe_method = matches!(
        *req.method(),
        Method::POST | Method::PUT | Method::PATCH | Method::DELETE
    );
    let Some(key) = req.headers().get(&KEY_HEADER).cloned() else {
        return Ok(next.run(req).await);
    };
    // Sign-in and setup responses hold tokens; they are never stored.
    let path = req.uri().path();
    // Scanned documents are too large to keep, and the same one twice is
    // refused anyway.
    let document = path.ends_with("/files");
    if !unsafe_method
        || document
        || path.starts_with("/api/v1/auth/")
        || path.starts_with("/api/v1/setup")
    {
        return Ok(next.run(req).await);
    }
    let key = key
        .to_str()
        .ok()
        .filter(|k| idempotency::valid_key(k))
        .ok_or_else(|| AppError::invalid("Idempotency-Key", "common.idempotency_key_invalid"))?
        .to_owned();
    // Keys belong to a user; requests without a valid session go through
    // and the handler refuses them as usual.
    let Some((token, source)) = session_token(req.headers(), app.config.cookie_name()) else {
        return Ok(next.run(req).await);
    };
    let Ok((session, _)) = auth::authenticate(app, &token).await else {
        return Ok(next.run(req).await);
    };
    let user_id = session.user_id;

    let (parts, body) = req.into_parts();
    // A replay must pass the same CSRF check as the request itself.
    check_csrf(&parts, source, &session)?;
    let bytes = axum::body::to_bytes(body, BODY_LIMIT)
        .await
        .map_err(|_| AppError::invalid("body", "common.body_too_large"))?;
    let path = parts
        .uri
        .path_and_query()
        .map(|p| p.as_str())
        .unwrap_or_default();
    let fingerprint = idempotency::fingerprint(parts.method.as_str(), path, &bytes);

    match idempotency::begin(app, user_id, &key, &fingerprint).await? {
        idempotency::Begin::Replay(stored) => Ok(replay(stored)),
        idempotency::Begin::Proceed => {
            let mut guard = CutOff {
                app: app.clone(),
                user_id,
                key: key.clone(),
                fingerprint: fingerprint.clone(),
                armed: true,
            };
            let res = next
                .run(Request::from_parts(parts, Body::from(bytes)))
                .await;
            guard.armed = false;
            settle(app, user_id, &key, &fingerprint, res).await
        }
    }
}

/// Marks the key when the request is dropped before it answers (the
/// request timeout, or the client went away). Whether the change was made
/// is then unknown, so the key must never run the request again.
struct CutOff {
    app: App,
    user_id: uuid::Uuid,
    key: String,
    fingerprint: String,
    armed: bool,
}

impl Drop for CutOff {
    fn drop(&mut self) {
        if !self.armed {
            return;
        }
        let (app, user_id) = (self.app.clone(), self.user_id);
        let (key, fingerprint) = (
            std::mem::take(&mut self.key),
            std::mem::take(&mut self.fingerprint),
        );
        tokio::spawn(async move {
            if let Err(err) = idempotency::mark_unknown(&app, user_id, &key, &fingerprint).await {
                tracing::warn!(error = ?err, "idempotency key of a cut-off request not marked");
            }
        });
    }
}

async fn settle(
    app: &App,
    user_id: uuid::Uuid,
    key: &str,
    fingerprint: &str,
    res: Response,
) -> Result<Response, ApiError> {
    let status = res.status();
    // A server error may be temporary: let the client retry with the key.
    if status.is_server_error() {
        idempotency::release(app, user_id, key).await?;
        return Ok(res);
    }
    let (parts, body) = res.into_parts();
    let bytes = match axum::body::to_bytes(body, idempotency::MAX_STORED_BYTES).await {
        Ok(b) => b,
        Err(_) => {
            idempotency::release(app, user_id, key).await?;
            return Err(AppError::Internal(anyhow::anyhow!("response too large to keep")).into());
        }
    };
    let stored = idempotency::StoredResponse {
        status: status.as_u16(),
        content_type: parts
            .headers
            .get(header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .map(str::to_owned),
        body: bytes.to_vec(),
    };
    idempotency::finish(app, user_id, key, fingerprint, &stored).await?;
    Ok(Response::from_parts(parts, Body::from(bytes)))
}

fn replay(stored: idempotency::StoredResponse) -> Response {
    let mut res = Response::new(Body::from(Bytes::from(stored.body)));
    *res.status_mut() = http::StatusCode::from_u16(stored.status).unwrap_or(http::StatusCode::OK);
    if let Some(ct) = stored
        .content_type
        .and_then(|c| HeaderValue::from_str(&c).ok())
    {
        res.headers_mut().insert(header::CONTENT_TYPE, ct);
    }
    res.headers_mut()
        .insert(REPLAYED_HEADER, HeaderValue::from_static("true"));
    res
}
