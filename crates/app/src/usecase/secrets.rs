// SPDX-License-Identifier: AGPL-3.0-or-later
//! Credentials of integrations, kept encrypted. The associated data (`aad`)
//! ties each secret to its facility and purpose; changing it makes the
//! stored secrets unreadable.

use super::validate;
use crate::{App, AppError, AppResult};
use uuid::Uuid;

/// Longest key, token or password a settings form accepts.
pub const MAX_LEN: usize = 500;

/// Associated data of the BPJS credentials. VClaim, Antrean and Aplicares
/// share the consumer secret.
pub fn bpjs_aad(facility: Uuid, what: &str) -> Vec<u8> {
    format!("bpjs:{what}:{facility}").into_bytes()
}

/// Whether a settings form carries a new secret; blank keeps the old one.
pub fn given(value: Option<&str>) -> bool {
    value.is_some_and(|s| !s.trim().is_empty())
}

/// Encrypts a new secret, or keeps the stored one when the form left it
/// blank. A secret that was never set is required.
pub fn seal_or_keep(
    app: &App,
    aad: &[u8],
    field: &'static str,
    value: Option<&str>,
    max: usize,
    stored: Option<&Vec<u8>>,
) -> AppResult<Vec<u8>> {
    match validate::optional(field, value, max)? {
        Some(v) => Ok(app.cipher.encrypt(v.as_bytes(), aad)),
        None => stored
            .cloned()
            .ok_or(AppError::invalid(field, "common.required")),
    }
}

/// Decrypts a stored secret. `unreadable` is the error code when the data
/// key changed or the value is damaged.
pub fn open(app: &App, aad: &[u8], sealed: &[u8], unreadable: &'static str) -> AppResult<String> {
    app.cipher
        .decrypt(sealed, aad)
        .ok()
        .and_then(|v| String::from_utf8(v).ok())
        .ok_or(AppError::Conflict(unreadable))
}

/// Decrypts a BPJS credential.
pub fn open_bpjs(app: &App, facility: Uuid, what: &str, sealed: &[u8]) -> AppResult<String> {
    open(
        app,
        &bpjs_aad(facility, what),
        sealed,
        "bpjs.secret_unreadable",
    )
}
