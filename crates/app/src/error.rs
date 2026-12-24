// SPDX-License-Identifier: AGPL-3.0-or-later
//! Errors returned by use cases. Each carries a stable code; clients show
//! the Indonesian text for that code from `@rosela/i18n`.

use std::collections::BTreeMap;
use thiserror::Error;

pub type AppResult<T> = Result<T, AppError>;

#[derive(Debug, Error)]
pub enum AppError {
    #[error("validation failed: {code}")]
    Validation {
        code: &'static str,
        field: Option<&'static str>,
    },
    #[error("not authenticated: {0}")]
    Unauthenticated(&'static str),
    #[error("permission {permission} is required")]
    Forbidden { permission: String },
    #[error("not found: {0}")]
    NotFound(&'static str),
    #[error("conflict: {0}")]
    Conflict(&'static str),
    /// Another system (BPJS) refused the request; its message is shown
    /// to the operator as it came.
    #[error("refused: {code}")]
    Refused { code: &'static str, message: String },
    #[error("too many attempts")]
    RateLimited,
    #[error("account locked for {retry_after} s")]
    Locked { retry_after: i64 },
    #[error(transparent)]
    Internal(#[from] anyhow::Error),
}

impl AppError {
    pub fn code(&self) -> &str {
        match self {
            AppError::Validation { code, .. } => code,
            AppError::Unauthenticated(code) => code,
            AppError::Forbidden { .. } => "auth.forbidden",
            AppError::NotFound(code) => code,
            AppError::Conflict(code) => code,
            AppError::Refused { code, .. } => code,
            AppError::RateLimited => "auth.rate_limited",
            AppError::Locked { .. } => "auth.locked",
            AppError::Internal(_) => "common.internal",
        }
    }

    pub fn params(&self) -> BTreeMap<String, String> {
        let mut p = BTreeMap::new();
        match self {
            AppError::Validation {
                field: Some(field), ..
            } => {
                p.insert("field".into(), (*field).into());
            }
            AppError::Forbidden { permission } => {
                p.insert("permission".into(), permission.clone());
            }
            AppError::Refused { message, .. } => {
                p.insert("message".into(), message.clone());
            }
            AppError::Locked { retry_after } => {
                p.insert("minutes".into(), ((retry_after + 59) / 60).to_string());
            }
            _ => {}
        }
        p
    }

    pub fn invalid(field: &'static str, code: &'static str) -> Self {
        AppError::Validation {
            code,
            field: Some(field),
        }
    }
}

impl From<sqlx_error::Error> for AppError {
    fn from(err: sqlx_error::Error) -> Self {
        if rosela_db::is_unique_violation(&err) {
            AppError::Conflict("common.duplicate")
        } else {
            AppError::Internal(err.into())
        }
    }
}

impl From<rosela_auth::authz::Forbidden> for AppError {
    fn from(err: rosela_auth::authz::Forbidden) -> Self {
        AppError::Forbidden {
            permission: err.permission,
        }
    }
}

impl From<rosela_domain::DomainError> for AppError {
    fn from(err: rosela_domain::DomainError) -> Self {
        match err {
            rosela_domain::DomainError::InvalidValue { field, code } => {
                AppError::invalid(field, code)
            }
        }
    }
}

impl From<redis::RedisError> for AppError {
    fn from(err: redis::RedisError) -> Self {
        AppError::Internal(err.into())
    }
}

mod sqlx_error {
    pub use rosela_db::sqlx::Error;
}
