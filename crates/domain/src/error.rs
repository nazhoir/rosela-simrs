// SPDX-License-Identifier: AGPL-3.0-or-later
use thiserror::Error;

/// Errors raised by domain rules. Each variant maps to a stable error code
/// that clients translate with `@rosela/i18n`.
#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum DomainError {
    #[error("invalid value for {field}")]
    InvalidValue {
        field: &'static str,
        code: &'static str,
    },
}

impl DomainError {
    pub fn code(&self) -> &'static str {
        match self {
            DomainError::InvalidValue { code, .. } => code,
        }
    }
}
