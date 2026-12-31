// SPDX-License-Identifier: Apache-2.0
//! The E-Klaim web service of the INA-CBG grouper, which a hospital runs on
//! its own network (Kemenkes): new claims, claim data, grouping, finalising
//! and sending the claim to BPJS Kesehatan.
//!
//! Every request is `{"metadata": {"method": ...}, "data": {...}}`,
//! encrypted with the installation's encryption key (64 hex characters,
//! AES-256-CBC with a random IV, PKCS#7), signed with the first 10 bytes of
//! HMAC-SHA256 of the ciphertext under the same key, and sent as
//! Base64(signature, IV, ciphertext) between `----BEGIN ENCRYPTED DATA----`
//! and `----END ENCRYPTED DATA----`. Answers come back the same way; their
//! `metadata.code` is 200 on success.
//!
//! This follows the E-Klaim web service manual as commonly published.
//! Check it against the manual of the E-Klaim version the hospital runs,
//! in its own test installation, before use. Secrets never appear in
//! `Debug` output or errors.

use aes::cipher::{BlockModeDecrypt, BlockModeEncrypt, KeyIvInit, block_padding::Pkcs7};
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use hmac::{Hmac, KeyInit, Mac};
use serde_json::{Value, json};
use sha2::Sha256;
use std::time::Duration;

const BEGIN: &str = "----BEGIN ENCRYPTED DATA----";
const END: &str = "----END ENCRYPTED DATA----";

#[derive(Clone)]
pub struct EklaimConfig {
    /// For example `http://eklaim.rs.local/E-Klaim/ws.php`.
    pub url: String,
    /// The encryption key of the E-Klaim installation, 64 hex characters.
    pub key_hex: String,
}

impl std::fmt::Debug for EklaimConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("EklaimConfig")
            .field("url", &self.url)
            .field("key_hex", &"***")
            .finish()
    }
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("E-Klaim configuration: {0}")]
    Config(String),
    #[error("E-Klaim unreachable: {0}")]
    Network(String),
    #[error("E-Klaim answered HTTP {status}")]
    Status { status: u16 },
    #[error("E-Klaim refused ({code}): {message}")]
    Refused { code: String, message: String },
    #[error("E-Klaim answer not understood: {0}")]
    Decode(String),
}

/// The E-Klaim service usually runs on the hospital's own network, so
/// plain HTTP is accepted besides HTTPS.
pub fn check_url(value: &str) -> Result<url::Url, Error> {
    let u = url::Url::parse(value.trim()).map_err(|e| Error::Config(e.to_string()))?;
    if matches!(u.scheme(), "http" | "https") && u.host_str().is_some() {
        Ok(u)
    } else {
        Err(Error::Config("URL must use http or https".into()))
    }
}

pub fn parse_key(hex_key: &str) -> Result<[u8; 32], Error> {
    let bytes = hex::decode(hex_key.trim())
        .map_err(|_| Error::Config("key must be 64 hex characters".into()))?;
    bytes
        .try_into()
        .map_err(|_| Error::Config("key must be 64 hex characters".into()))
}

fn signature(key: &[u8; 32], data: &[u8]) -> [u8; 10] {
    let mut out = [0u8; 10];
    if let Ok(mut mac) = Hmac::<Sha256>::new_from_slice(key) {
        mac.update(data);
        out.copy_from_slice(&mac.finalize().into_bytes()[..10]);
    }
    out
}

/// Encrypts a payload as E-Klaim expects it, with the given IV.
pub fn encrypt_with_iv(key: &[u8; 32], iv: [u8; 16], plain: &str) -> String {
    let data = cbc::Encryptor::<aes::Aes256>::new(key.into(), &iv.into())
        .encrypt_padded_vec::<Pkcs7>(plain.as_bytes());
    let mut packed = Vec::with_capacity(26 + data.len());
    packed.extend_from_slice(&signature(key, &data));
    packed.extend_from_slice(&iv);
    packed.extend_from_slice(&data);
    STANDARD.encode(packed)
}

pub fn encrypt(key: &[u8; 32], plain: &str) -> String {
    let mut iv = [0u8; 16];
    iv.copy_from_slice(&uuid::Uuid::new_v4().into_bytes());
    encrypt_with_iv(key, iv, plain)
}

/// Decrypts a payload and checks its signature. The markers around it, if
/// present, are removed first.
pub fn decrypt(key: &[u8; 32], text: &str) -> Result<String, Error> {
    let body: String = text
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && *l != BEGIN && *l != END)
        .collect();
    let data = STANDARD
        .decode(body)
        .map_err(|_| Error::Decode("answer is not base64".into()))?;
    if data.len() < 26 + 16 {
        return Err(Error::Decode("answer is too short".into()));
    }
    let (sig, rest) = data.split_at(10);
    let (iv, cipher) = rest.split_at(16);
    use subtle::ConstantTimeEq;
    if !bool::from(signature(key, cipher).ct_eq(sig)) {
        return Err(Error::Decode("answer signature does not match".into()));
    }
    let mut iv16 = [0u8; 16];
    iv16.copy_from_slice(iv);
    let plain = cbc::Decryptor::<aes::Aes256>::new(key.into(), &iv16.into())
        .decrypt_padded_vec::<Pkcs7>(cipher)
        .map_err(|_| Error::Decode("answer could not be decrypted".into()))?;
    String::from_utf8(plain).map_err(|_| Error::Decode("answer is not UTF-8".into()))
}

/// Wraps an encrypted payload in its markers.
pub fn envelope(payload: &str) -> String {
    format!("{BEGIN}\n{payload}\n{END}\n")
}

pub struct Client {
    http: reqwest::Client,
    url: url::Url,
    key: [u8; 32],
}

impl std::fmt::Debug for Client {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Client")
            .field("url", &self.url.as_str())
            .finish_non_exhaustive()
    }
}

impl Client {
    pub fn new(config: &EklaimConfig) -> Result<Self, Error> {
        let url = check_url(&config.url)?;
        let key = parse_key(&config.key_hex)?;
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(60))
            .build()
            .map_err(|e| Error::Config(e.to_string()))?;
        Ok(Self { http, url, key })
    }

    /// Calls one method and returns its `response` once `metadata.code`
    /// is 200.
    pub async fn call(&self, method: &str, data: Value) -> Result<Value, Error> {
        let request = json!({ "metadata": { "method": method }, "data": data }).to_string();
        let res = self
            .http
            .post(self.url.clone())
            .header("Content-Type", "text/plain")
            .body(envelope(&encrypt(&self.key, &request)))
            .send()
            .await
            .map_err(|e| Error::Network(e.without_url().to_string()))?;
        let status = res.status().as_u16();
        let text = res
            .text()
            .await
            .map_err(|e| Error::Network(e.without_url().to_string()))?;
        if status >= 400 {
            return Err(Error::Status { status });
        }
        // Errors before decryption come back as plain JSON.
        let plain = if text.trim_start().starts_with('{') {
            text
        } else {
            decrypt(&self.key, &text)?
        };
        let answer: Value =
            serde_json::from_str(&plain).map_err(|_| Error::Decode("answer is not JSON".into()))?;
        let code = match &answer["metadata"]["code"] {
            Value::Number(n) => n.to_string(),
            Value::String(s) => s.clone(),
            _ => String::new(),
        };
        if code == "200" {
            Ok(answer.get("response").cloned().unwrap_or(Value::Null))
        } else {
            Err(Error::Refused {
                message: answer["metadata"]["message"]
                    .as_str()
                    .unwrap_or("")
                    .chars()
                    .take(300)
                    .collect(),
                code: answer["metadata"]["error_no"]
                    .as_str()
                    .map(str::to_owned)
                    .unwrap_or(code),
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip() {
        let key = parse_key(&"ab".repeat(32)).unwrap_or([0; 32]);
        let text = r#"{"metadata":{"method":"grouper"}}"#;
        let sealed = encrypt(&key, text);
        assert_eq!(
            decrypt(&key, &envelope(&sealed)).ok().as_deref(),
            Some(text)
        );
        let other = parse_key(&"cd".repeat(32)).unwrap_or([0; 32]);
        assert!(decrypt(&other, &sealed).is_err());
        assert!(parse_key("abc").is_err());
    }
}
