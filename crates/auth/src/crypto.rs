// SPDX-License-Identifier: AGPL-3.0-or-later
//! Application-level encryption for secrets stored in the database (TOTP
//! secrets now; BPJS, SATUSEHAT and bank credentials later). The key lives
//! outside the database, in configuration (`ROSELA__SECURITY__DATA_KEY`).

use aes_gcm::aead::consts::U12;
use aes_gcm::aead::{Aead, KeyInit};
use aes_gcm::{Aes256Gcm, Nonce};
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use rand::RngCore;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum CryptoError {
    #[error("data key must be 32 bytes encoded as base64")]
    BadKey,
    #[error("decryption failed")]
    Decrypt,
}

/// AES-256-GCM with a random 96-bit nonce prepended to the ciphertext.
#[derive(Clone)]
pub struct DataCipher {
    cipher: Aes256Gcm,
}

impl DataCipher {
    pub fn from_base64(key: &str) -> Result<Self, CryptoError> {
        let bytes = STANDARD
            .decode(key.trim())
            .map_err(|_| CryptoError::BadKey)?;
        if bytes.len() != 32 {
            return Err(CryptoError::BadKey);
        }
        let cipher = Aes256Gcm::new_from_slice(&bytes).map_err(|_| CryptoError::BadKey)?;
        Ok(Self { cipher })
    }

    /// Generates a new random key, base64 encoded, for `.env` files.
    pub fn generate_key() -> String {
        let mut key = [0u8; 32];
        rand::rng().fill_bytes(&mut key);
        STANDARD.encode(key)
    }

    pub fn encrypt(&self, plaintext: &[u8], associated: &[u8]) -> Vec<u8> {
        let mut nonce = [0u8; 12];
        rand::rng().fill_bytes(&mut nonce);
        let payload = aes_gcm::aead::Payload {
            msg: plaintext,
            aad: associated,
        };
        let mut out = nonce.to_vec();
        // Encryption with a valid key and nonce cannot fail.
        if let Ok(ct) = self.cipher.encrypt(&Nonce::from(nonce), payload) {
            out.extend(ct);
        }
        out
    }

    pub fn decrypt(&self, data: &[u8], associated: &[u8]) -> Result<Vec<u8>, CryptoError> {
        if data.len() < 12 {
            return Err(CryptoError::Decrypt);
        }
        let (nonce, ct) = data.split_at(12);
        let nonce = <&Nonce<U12>>::try_from(nonce).map_err(|_| CryptoError::Decrypt)?;
        let payload = aes_gcm::aead::Payload {
            msg: ct,
            aad: associated,
        };
        self.cipher
            .decrypt(nonce, payload)
            .map_err(|_| CryptoError::Decrypt)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_with_associated_data() {
        let cipher = DataCipher::from_base64(&DataCipher::generate_key()).unwrap();
        let ct = cipher.encrypt(b"rahasia", b"user:1");
        assert_eq!(cipher.decrypt(&ct, b"user:1").unwrap(), b"rahasia");
        assert!(cipher.decrypt(&ct, b"user:2").is_err());
    }

    #[test]
    fn rejects_short_key() {
        assert!(DataCipher::from_base64("c2hvcnQ=").is_err());
    }
}
