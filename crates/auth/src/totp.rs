// SPDX-License-Identifier: AGPL-3.0-or-later
//! Time-based one-time passwords (RFC 6238) as a second factor, for users
//! without a passkey and as a fallback. Passkeys are the preferred factor.

use totp_rs::{Algorithm, Secret, TOTP};

pub const ISSUER: &str = "Rosela-SIMRS";

pub struct TotpEnrollment {
    /// Raw secret bytes, to be encrypted before storage.
    pub secret: Vec<u8>,
    pub secret_base32: String,
    pub otpauth_uri: String,
}

fn build(secret: Vec<u8>, account: &str) -> Option<TOTP> {
    TOTP::new(
        Algorithm::SHA1,
        6,
        1,
        30,
        secret,
        Some(ISSUER.to_owned()),
        account.to_owned(),
    )
    .ok()
}

/// Creates a new secret for `account` (the username).
pub fn enroll(account: &str) -> Option<TotpEnrollment> {
    let secret = Secret::generate_secret().to_bytes().ok()?;
    let totp = build(secret.clone(), account)?;
    Some(TotpEnrollment {
        secret_base32: totp.get_secret_base32(),
        otpauth_uri: totp.get_url(),
        secret,
    })
}

/// Checks a 6-digit code, allowing one 30-second step of clock drift.
pub fn verify(secret: &[u8], account: &str, code: &str, unix_time: u64) -> bool {
    let code = code.trim();
    if code.len() != 6 || !code.bytes().all(|b| b.is_ascii_digit()) {
        return false;
    }
    build(secret.to_vec(), account).is_some_and(|t| t.check(code, unix_time))
}

/// Current code, used by tests and by the development seed only.
pub fn current_code(secret: &[u8], account: &str, unix_time: u64) -> Option<String> {
    build(secret.to_vec(), account).map(|t| t.generate(unix_time))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enroll_and_verify() {
        let e = enroll("admin").unwrap();
        assert!(e.otpauth_uri.starts_with("otpauth://totp/"));
        let now = 1_766_500_000;
        let code = current_code(&e.secret, "admin", now).unwrap();
        assert!(verify(&e.secret, "admin", &code, now));
        assert!(verify(&e.secret, "admin", &code, now + 30));
        assert!(!verify(&e.secret, "admin", &code, now + 120));
        assert!(!verify(&e.secret, "admin", "abcdef", now));
    }
}
