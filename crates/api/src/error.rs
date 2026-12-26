// SPDX-License-Identifier: AGPL-3.0-or-later
//! Uniform error body: `{"error": {"code", "message", "params"}}`. The
//! message is an English fallback for logs and developers; clients display
//! the Indonesian text for `code` from `@rosela/i18n`.

use axum::Json;
use axum::extract::Request;
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use http::StatusCode;
use rosela_app::AppError;
use serde::Serialize;
use std::collections::BTreeMap;
use utoipa::ToSchema;

#[derive(Debug, Serialize, ToSchema)]
pub struct ErrorBody {
    pub error: ErrorDetail,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ErrorDetail {
    /// Stable machine-readable code, for example `auth.invalid_credentials`.
    pub code: String,
    pub message: String,
    pub params: BTreeMap<String, String>,
}

pub struct ApiError(pub AppError);

impl From<AppError> for ApiError {
    fn from(err: AppError) -> Self {
        ApiError(err)
    }
}

impl ApiError {
    pub fn status(&self) -> StatusCode {
        match &self.0 {
            AppError::Validation { .. } => StatusCode::UNPROCESSABLE_ENTITY,
            AppError::Unauthenticated(_) => StatusCode::UNAUTHORIZED,
            AppError::Forbidden { .. } => StatusCode::FORBIDDEN,
            AppError::NotFound(_) => StatusCode::NOT_FOUND,
            AppError::Conflict(_) => StatusCode::CONFLICT,
            AppError::Refused { .. } => StatusCode::UNPROCESSABLE_ENTITY,
            AppError::RateLimited | AppError::Locked { .. } => StatusCode::TOO_MANY_REQUESTS,
            AppError::Internal(_) => StatusCode::INTERNAL_SERVER_ERROR,
        }
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let status = self.status();
        let message = match &self.0 {
            AppError::Internal(err) => {
                // Details go to the log only, never to the client.
                tracing::error!(error = ?err, "internal error");
                "internal error".to_owned()
            }
            other => other.to_string(),
        };
        let body = ErrorBody {
            error: ErrorDetail {
                code: self.0.code().to_owned(),
                message,
                params: self.0.params(),
            },
        };
        let mut res = (status, Json(body)).into_response();
        if let AppError::Locked { retry_after } = &self.0
            && let Ok(v) = http::HeaderValue::from_str(&retry_after.to_string())
        {
            res.headers_mut().insert(http::header::RETRY_AFTER, v);
        }
        res
    }
}

pub type ApiResult<T> = Result<T, ApiError>;

/// Gives refusals of the framework's extractors (a body or query that does
/// not parse) the uniform error body. They are plain text otherwise, which
/// clients cannot tell from a broken connection.
pub async fn uniform_rejections(req: Request, next: Next) -> Response {
    let res = next.run(req).await;
    let code = match res.status() {
        StatusCode::BAD_REQUEST
        | StatusCode::UNPROCESSABLE_ENTITY
        | StatusCode::UNSUPPORTED_MEDIA_TYPE => "common.request_invalid",
        StatusCode::PAYLOAD_TOO_LARGE => "common.body_too_large",
        _ => return res,
    };
    let plain = res
        .headers()
        .get(http::header::CONTENT_TYPE)
        .is_some_and(|v| v.as_bytes().starts_with(b"text/plain"));
    if !plain {
        return res;
    }
    let status = res.status();
    let message = axum::body::to_bytes(res.into_body(), 4096)
        .await
        .map(|b| String::from_utf8_lossy(&b).into_owned())
        .unwrap_or_default();
    let error = ErrorDetail {
        code: code.to_owned(),
        message,
        params: BTreeMap::new(),
    };
    (status, Json(ErrorBody { error })).into_response()
}
