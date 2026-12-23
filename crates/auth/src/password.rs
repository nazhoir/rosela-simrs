// SPDX-License-Identifier: AGPL-3.0-or-later
//! Password hashing with Argon2id and the password policy.
//!
//! Policy (see the architecture document): at least 12 characters, at most
//! 128, no forced composition rules, and a check against known-breached
//! passwords through [`BreachedPasswordCheck`].

use argon2::password_hash::{
    PasswordHash, PasswordHasher, PasswordVerifier, SaltString, rand_core::OsRng,
};
use argon2::{Algorithm, Argon2, Params, Version};
use thiserror::Error;

pub const MIN_LENGTH: usize = 12;
pub const MAX_LENGTH: usize = 128;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum PasswordError {
    #[error("password is too short")]
    TooShort,
    #[error("password is too long")]
    TooLong,
    #[error("password appears in a list of breached passwords")]
    Breached,
    #[error("password hashing failed")]
    Hashing,
}

impl PasswordError {
    pub fn code(&self) -> &'static str {
        match self {
            PasswordError::TooShort => "auth.password_too_short",
            PasswordError::TooLong => "auth.password_too_long",
            PasswordError::Breached => "auth.password_breached",
            PasswordError::Hashing => "common.internal",
        }
    }
}

/// Source of known-breached passwords. Installations can plug in a local
/// copy of a breach corpus; the default only rejects a few obvious choices.
pub trait BreachedPasswordCheck: Send + Sync {
    fn is_breached(&self, password: &str) -> bool;
}

/// Minimal built-in list. Replace with a real corpus in production.
pub struct BuiltinBreachedList;

impl BreachedPasswordCheck for BuiltinBreachedList {
    fn is_breached(&self, password: &str) -> bool {
        const COMMON: &[&str] = &[
            "123456789012",
            "password1234",
            "passwordpassword",
            "qwertyuiop12",
            "rumahsakit123",
            "administrator",
        ];
        let lower = password.to_lowercase();
        COMMON.contains(&lower.as_str())
    }
}

/// Argon2id cost settings. Tune `memory_kib` and `iterations` so one hash
/// takes about half a second on the production server.
#[derive(Debug, Clone, Copy)]
pub struct HashCost {
    pub memory_kib: u32,
    pub iterations: u32,
    pub parallelism: u32,
}

impl Default for HashCost {
    fn default() -> Self {
        Self {
            memory_kib: 64 * 1024,
            iterations: 3,
            parallelism: 1,
        }
    }
}

pub struct PasswordHasherService {
    argon2: Argon2<'static>,
}

impl PasswordHasherService {
    pub fn new(cost: HashCost) -> Result<Self, PasswordError> {
        let params = Params::new(cost.memory_kib, cost.iterations, cost.parallelism, None)
            .map_err(|_| PasswordError::Hashing)?;
        Ok(Self {
            argon2: Argon2::new(Algorithm::Argon2id, Version::V0x13, params),
        })
    }

    pub fn check_policy(
        &self,
        password: &str,
        breached: &dyn BreachedPasswordCheck,
    ) -> Result<(), PasswordError> {
        let len = password.chars().count();
        if len < MIN_LENGTH {
            return Err(PasswordError::TooShort);
        }
        if len > MAX_LENGTH {
            return Err(PasswordError::TooLong);
        }
        if breached.is_breached(password) {
            return Err(PasswordError::Breached);
        }
        Ok(())
    }

    /// Hashes a password into a PHC string (`$argon2id$v=19$...`).
    pub fn hash(&self, password: &str) -> Result<String, PasswordError> {
        let salt = SaltString::generate(&mut OsRng);
        self.argon2
            .hash_password(password.as_bytes(), &salt)
            .map(|h| h.to_string())
            .map_err(|_| PasswordError::Hashing)
    }

    /// Verifies a password against a stored PHC string. Returns false for any
    /// malformed hash rather than an error, so callers cannot leak details.
    pub fn verify(&self, password: &str, phc: &str) -> bool {
        match PasswordHash::new(phc) {
            Ok(parsed) => self
                .argon2
                .verify_password(password.as_bytes(), &parsed)
                .is_ok(),
            Err(_) => false,
        }
    }

    /// Runs a hash so that a login for an unknown user costs as much time as
    /// a login for a known one.
    pub fn burn_time(&self, password: &str) {
        let _ = self.hash(password);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fast() -> PasswordHasherService {
        PasswordHasherService::new(HashCost {
            memory_kib: 1024,
            iterations: 1,
            parallelism: 1,
        })
        .unwrap()
    }

    #[test]
    fn hash_and_verify() {
        let svc = fast();
        let hash = svc.hash("kata sandi yang panjang").unwrap();
        assert!(hash.starts_with("$argon2id$"));
        assert!(svc.verify("kata sandi yang panjang", &hash));
        assert!(!svc.verify("salah", &hash));
        assert!(!svc.verify("x", "not-a-hash"));
    }

    #[test]
    fn policy() {
        let svc = fast();
        let list = BuiltinBreachedList;
        assert_eq!(
            svc.check_policy("pendek", &list),
            Err(PasswordError::TooShort)
        );
        assert_eq!(
            svc.check_policy("Password1234", &list),
            Err(PasswordError::Breached)
        );
        assert!(svc.check_policy("kuda-baterai-staples", &list).is_ok());
        assert_eq!(
            svc.check_policy(&"a".repeat(129), &list),
            Err(PasswordError::TooLong)
        );
    }
}
