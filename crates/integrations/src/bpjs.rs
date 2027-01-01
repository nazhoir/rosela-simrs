// SPDX-License-Identifier: Apache-2.0
//! BPJS Kesehatan bridging: VClaim (participants, referrals, SEP, control
//! letters), the Mobile JKN online queue (Antrean) and bed availability
//! (Aplicares).
//!
//! Every request carries the consumer id, a Unix timestamp, an
//! HMAC-SHA256 signature of `cons_id&timestamp` keyed with the consumer
//! secret, and the user key. Answers are wrapped in `metaData` (or
//! `metadata`) and `response`; VClaim 2.0 and Antrean encrypt `response`
//! with AES-256-CBC (key: SHA-256 of `cons_id + secret + timestamp`, IV:
//! its first 16 bytes) over an LZ-String (encoded URI component) payload.
//! Aplicares answers in plain JSON and reports success with code 1.
//!
//! This scheme follows how bridging libraries in use describe it. Check
//! it against the TrustMark documentation BPJS gives each facility with
//! its credentials, in the development environment, before production.
//! Base URLs and credentials come from configuration; nothing is
//! hard-coded. Secrets never appear in `Debug` output or errors.

use aes::cipher::{BlockModeDecrypt, BlockModeEncrypt, KeyIvInit, block_padding::Pkcs7};
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use hmac::{Hmac, KeyInit, Mac};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// Services that are bridged.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Service {
    VClaim,
    Antrean,
    Aplicares,
    /// The care history of a participant (i-Care).
    Icare,
    /// Primary care facilities.
    Pcare,
    /// Apotek Online.
    Pharmacy,
    /// The medical record of a claim (e-RM).
    MedicalRecord,
}

/// Credentials of one facility for one service.
#[derive(Clone, Serialize, Deserialize)]
pub struct BpjsConfig {
    pub base_url: String,
    pub cons_id: String,
    pub secret: String,
    pub user_key: String,
}

impl std::fmt::Debug for BpjsConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("BpjsConfig")
            .field("base_url", &self.base_url)
            .field("cons_id", &self.cons_id)
            .field("secret", &"***")
            .field("user_key", &"***")
            .finish()
    }
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("BPJS configuration: {0}")]
    Config(String),
    #[error("BPJS unreachable: {0}")]
    Network(String),
    #[error("BPJS rejected the credentials")]
    Unauthorized,
    #[error("BPJS answered HTTP {status}")]
    Status { status: u16 },
    /// The service answered with a code other than 200 in its metadata,
    /// for example a participant who is not active or a SEP that exists.
    #[error("BPJS refused ({code}): {message}")]
    Refused { code: String, message: String },
    #[error("BPJS answer not understood: {0}")]
    Decode(String),
}

impl Error {
    /// Whether trying again later may succeed.
    pub fn is_retryable(&self) -> bool {
        match self {
            Error::Network(_) => true,
            Error::Status { status } => *status == 429 || *status >= 500,
            _ => false,
        }
    }
}

/// HTTPS, except a loopback address for tests and local mock servers.
pub fn check_url(value: &str) -> Result<url::Url, Error> {
    crate::https_url(value).map_err(Error::Config)
}

/// `X-signature`: Base64 of HMAC-SHA256(`cons_id&timestamp`, secret).
pub fn signature(cons_id: &str, secret: &str, timestamp: &str) -> String {
    // HMAC accepts keys of any length, so this cannot fail.
    let Ok(mut mac) = Hmac::<Sha256>::new_from_slice(secret.as_bytes()) else {
        return String::new();
    };
    mac.update(format!("{cons_id}&{timestamp}").as_bytes());
    STANDARD.encode(mac.finalize().into_bytes())
}

fn key_iv(cons_id: &str, secret: &str, timestamp: &str) -> ([u8; 32], [u8; 16]) {
    let key: [u8; 32] = Sha256::digest(format!("{cons_id}{secret}{timestamp}").as_bytes()).into();
    let mut iv = [0u8; 16];
    iv.copy_from_slice(&key[..16]);
    (key, iv)
}

/// Decrypts and decompresses a `response` value.
pub fn decrypt(
    cons_id: &str,
    secret: &str,
    timestamp: &str,
    payload: &str,
) -> Result<String, Error> {
    let (key, iv) = key_iv(cons_id, secret, timestamp);
    let data = STANDARD
        .decode(payload.trim())
        .map_err(|_| Error::Decode("response is not base64".into()))?;
    let plain = cbc::Decryptor::<aes::Aes256>::new(&key.into(), &iv.into())
        .decrypt_padded_vec::<Pkcs7>(&data)
        .map_err(|_| Error::Decode("response could not be decrypted".into()))?;
    let text =
        String::from_utf8(plain).map_err(|_| Error::Decode("response is not UTF-8".into()))?;
    let words = lz_str::decompress_from_encoded_uri_component(&text)
        .ok_or_else(|| Error::Decode("response could not be decompressed".into()))?;
    String::from_utf16(&words).map_err(|_| Error::Decode("response is not text".into()))
}

/// The reverse of [`decrypt`], for mock servers and tests.
pub fn encrypt(cons_id: &str, secret: &str, timestamp: &str, text: &str) -> String {
    let (key, iv) = key_iv(cons_id, secret, timestamp);
    let packed = lz_str::compress_to_encoded_uri_component(text);
    let data = cbc::Encryptor::<aes::Aes256>::new(&key.into(), &iv.into())
        .encrypt_padded_vec::<Pkcs7>(packed.as_bytes());
    STANDARD.encode(data)
}

/// The reverse of [`Client::pack_record`], for mock servers and tests.
pub fn unpack_record(
    cons_id: &str,
    secret: &str,
    ppk_code: &str,
    payload: &str,
) -> Result<String, Error> {
    use std::io::Read;
    let wrong = |what: &str| Error::Decode(format!("record is not {what}"));
    let (key, iv) = key_iv(cons_id, secret, ppk_code);
    let data = STANDARD.decode(payload).map_err(|_| wrong("base64"))?;
    let plain = cbc::Decryptor::<aes::Aes256>::new(&key.into(), &iv.into())
        .decrypt_padded_vec::<Pkcs7>(&data)
        .map_err(|_| wrong("encrypted with this key"))?;
    let packed = STANDARD.decode(plain).map_err(|_| wrong("base64"))?;
    let mut text = String::new();
    flate2::read::GzDecoder::new(packed.as_slice())
        .read_to_string(&mut text)
        .map_err(|_| wrong("gzip"))?;
    Ok(text)
}

/// A client of one service for one facility.
pub struct Client {
    http: reqwest::Client,
    service: Service,
    base_url: url::Url,
    cons_id: String,
    secret: String,
    user_key: String,
    /// `X-authorization` of PCare.
    authorization: Option<String>,
}

impl std::fmt::Debug for Client {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Client")
            .field("service", &self.service)
            .field("base_url", &self.base_url.as_str())
            .finish_non_exhaustive()
    }
}

impl Client {
    pub fn new(service: Service, config: &BpjsConfig) -> Result<Self, Error> {
        if config.cons_id.trim().is_empty() || config.secret.is_empty() {
            return Err(Error::Config("consumer id and secret are required".into()));
        }
        let http = reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(30))
            .user_agent("rosela-integrations")
            .build()
            .map_err(|e| Error::Config(e.to_string()))?;
        Ok(Self {
            http,
            service,
            base_url: check_url(&config.base_url)?,
            cons_id: config.cons_id.trim().to_owned(),
            secret: config.secret.clone(),
            user_key: config.user_key.clone(),
            authorization: None,
        })
    }

    /// Signs in as a user of the facility, which PCare asks for with every
    /// request besides the signature.
    #[must_use]
    pub fn signed_in(mut self, username: &str, password: &str) -> Self {
        // The code PCare gives to every bridging application.
        let plain = format!("{username}:{password}:095");
        self.authorization = Some(format!("Basic {}", STANDARD.encode(plain)));
        self
    }

    fn url(&self, path: &str) -> Result<url::Url, Error> {
        let mut text = self.base_url.as_str().trim_end_matches('/').to_owned();
        text.push('/');
        text.push_str(path.trim_start_matches('/'));
        url::Url::parse(&text).map_err(|e| Error::Config(e.to_string()))
    }

    /// Sends a request and returns the decrypted `response` (JSON), or
    /// `Null` when there is none. A metadata code other than 200 is
    /// [`Error::Refused`].
    pub async fn call(
        &self,
        method: http::Method,
        path: &str,
        body: Option<&serde_json::Value>,
    ) -> Result<serde_json::Value, Error> {
        let timestamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_err(|e| Error::Config(e.to_string()))?
            .as_secs()
            .to_string();
        let mut req = self
            .http
            .request(method, self.url(path)?)
            .header("X-cons-id", &self.cons_id)
            .header("X-timestamp", &timestamp)
            .header(
                "X-signature",
                signature(&self.cons_id, &self.secret, &timestamp),
            )
            .header("user_key", &self.user_key);
        if let Some(a) = &self.authorization {
            req = req.header("X-authorization", a);
        }
        if let Some(b) = body {
            // VClaim reads the JSON text with a form content type.
            let kind = match self.service {
                Service::VClaim | Service::Pharmacy => "Application/x-www-form-urlencoded",
                Service::Pcare | Service::MedicalRecord => "text/plain",
                Service::Antrean | Service::Aplicares | Service::Icare => "application/json",
            };
            req = req.header("Content-Type", kind).body(b.to_string());
        }
        let res = req
            .send()
            .await
            .map_err(|e| Error::Network(e.without_url().to_string()))?;
        let status = res.status().as_u16();
        if status == 401 || status == 403 {
            return Err(Error::Unauthorized);
        }
        if !(200..300).contains(&status) {
            return Err(Error::Status { status });
        }
        let body: serde_json::Value = res
            .json()
            .await
            .map_err(|_| Error::Decode("answer is not JSON".into()))?;
        let meta = body
            .get("metaData")
            .or_else(|| body.get("metadata"))
            .ok_or_else(|| Error::Decode("answer without metadata".into()))?;
        let code = match &meta["code"] {
            serde_json::Value::String(s) => s.clone(),
            serde_json::Value::Number(n) => n.to_string(),
            _ => String::new(),
        };
        let ok = code == "200"
            || (self.service == Service::Aplicares && code == "1")
            // PCare answers 201 to what it created.
            || (self.service == Service::Pcare && code == "201");
        if !ok {
            return Err(Error::Refused {
                code,
                message: meta["message"].as_str().unwrap_or_default().to_owned(),
            });
        }
        match &body["response"] {
            serde_json::Value::String(s) if !s.is_empty() => {
                let text = decrypt(&self.cons_id, &self.secret, &timestamp, s)?;
                serde_json::from_str(&text)
                    .map_err(|_| Error::Decode("response is not JSON".into()))
            }
            serde_json::Value::String(_) | serde_json::Value::Null => Ok(serde_json::Value::Null),
            // Some development endpoints answer in plain JSON.
            other => Ok(other.clone()),
        }
    }

    /// A medical record as the claim service takes it: gzipped, in Base64,
    /// encrypted with a key of the facility and in Base64 again.
    pub fn pack_record(&self, ppk_code: &str, document: &str) -> Result<String, Error> {
        use std::io::Write;
        let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
        let packed = gz
            .write_all(document.as_bytes())
            .and_then(|()| gz.finish())
            .map_err(|e| Error::Decode(e.to_string()))?;
        let (key, iv) = key_iv(&self.cons_id, &self.secret, ppk_code);
        let data = cbc::Encryptor::<aes::Aes256>::new(&key.into(), &iv.into())
            .encrypt_padded_vec::<Pkcs7>(STANDARD.encode(packed).as_bytes());
        Ok(STANDARD.encode(data))
    }

    pub async fn get(&self, path: &str) -> Result<serde_json::Value, Error> {
        self.call(http::Method::GET, path, None).await
    }

    pub async fn post(
        &self,
        path: &str,
        body: &serde_json::Value,
    ) -> Result<serde_json::Value, Error> {
        self.call(http::Method::POST, path, Some(body)).await
    }

    pub async fn put(
        &self,
        path: &str,
        body: &serde_json::Value,
    ) -> Result<serde_json::Value, Error> {
        self.call(http::Method::PUT, path, Some(body)).await
    }

    /// A DELETE that says everything in its path.
    pub async fn remove(&self, path: &str) -> Result<serde_json::Value, Error> {
        self.call(http::Method::DELETE, path, None).await
    }

    pub async fn delete(
        &self,
        path: &str,
        body: &serde_json::Value,
    ) -> Result<serde_json::Value, Error> {
        self.call(http::Method::DELETE, path, Some(body)).await
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    #[test]
    fn signature_is_hmac_of_cons_id_and_timestamp() {
        let s = signature("1234", "rahasia", "1700000000");
        let mut mac = Hmac::<Sha256>::new_from_slice(b"rahasia").unwrap();
        mac.update(b"1234&1700000000");
        assert_eq!(s, STANDARD.encode(mac.finalize().into_bytes()));
        assert_ne!(s, signature("1234", "rahasia", "1700000001"));
    }

    #[test]
    fn decrypt_reverses_encrypt() {
        let text = r#"{"peserta":{"nama":"CONTOH","noKartu":"0001234567890"}}"#;
        let sealed = encrypt("1234", "rahasia", "1700000000", text);
        assert_eq!(
            decrypt("1234", "rahasia", "1700000000", &sealed).unwrap(),
            text
        );
        assert!(decrypt("1234", "rahasia", "1700000001", &sealed).is_err());
    }

    #[test]
    fn urls_must_be_https() {
        assert!(check_url("http://apijkn.example/vclaim").is_err());
        assert!(check_url("https://apijkn.example/vclaim").is_ok());
        assert!(check_url("http://127.0.0.1:9000/vclaim").is_ok());
    }
}
