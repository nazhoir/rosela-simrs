// SPDX-License-Identifier: AGPL-3.0-or-later
//! Uniform error body: `{"error": {"code", "message", "params"}}`. The
//! message is an English fallback for logs and developers; clients display
//! the Indonesian text for `code` from `@rosela/i18n`.

use axum::Json;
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
