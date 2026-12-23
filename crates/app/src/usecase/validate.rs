// SPDX-License-Identifier: AGPL-3.0-or-later
use crate::AppError;

/// Trims and checks a required text field.
pub fn required(field: &'static str, value: &str, max: usize) -> Result<String, AppError> {
    let v = value.trim();
    if v.is_empty() {
        return Err(AppError::invalid(field, "common.required"));
    }
    if v.chars().count() > max {
        return Err(AppError::invalid(field, "common.too_long"));
    }
    Ok(v.to_owned())
}

pub fn optional(
    field: &'static str,
    value: Option<&str>,
    max: usize,
) -> Result<Option<String>, AppError> {
    match value.map(str::trim).filter(|v| !v.is_empty()) {
        None => Ok(None),
        Some(v) if v.chars().count() > max => Err(AppError::invalid(field, "common.too_long")),
        Some(v) => Ok(Some(v.to_owned())),
    }
}

/// Usernames: 3 to 64 characters of a-z, 0-9, dot, dash and underscore.
pub fn username(value: &str) -> Result<String, AppError> {
    let v = value.trim().to_lowercase();
    let ok = (3..=64).contains(&v.len())
        && v.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"._-".contains(&b));
    if ok {
        Ok(v)
    } else {
        Err(AppError::invalid("username", "auth.username_invalid"))
    }
}

/// A light email shape check; delivery is what proves an address.
pub fn email(value: Option<&str>) -> Result<Option<String>, AppError> {
    match optional("contact_email", value, 254)? {
        None => Ok(None),
        Some(v) => {
            let parts: Vec<&str> = v.split('@').collect();
            if parts.len() == 2 && !parts[0].is_empty() && parts[1].contains('.') {
                Ok(Some(v))
            } else {
                Err(AppError::invalid("contact_email", "common.email_invalid"))
            }
        }
    }
}
