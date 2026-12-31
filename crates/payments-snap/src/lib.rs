// SPDX-License-Identifier: Apache-2.0
//! Bank adapter for SNAP (Standar Nasional Open API Pembayaran) of Bank
//! Indonesia: closed-amount virtual accounts, dynamic QRIS (MPM) and the
//! account statement used for reconciliation.
//!
//! The access token is requested with an asymmetric signature:
//! SHA256withRSA over `client_key|timestamp` with the facility's private
//! key. Every transaction carries a symmetric signature: HMAC-SHA512, keyed
//! with the client secret, over
//! `METHOD:path:access_token:lowercase(hex(sha256(minified body))):timestamp`.
//!
//! The paths, field names and status codes follow the SNAP standard as it is
//! commonly published. Each bank adds its own details (service codes,
//! optional fields, how the customer number is padded, sandbox addresses),
//! so check them against the documentation the bank gives the facility
//! together with its credentials, in the bank's sandbox, before production.
//! Base URLs and credentials come from configuration; nothing is
//! hard-coded. Secrets never appear in `Debug` output or errors.
//!
//! Notifications the bank sends to the hospital are verified with
//! [`verify_notification`], but a notification never marks a bill paid on
//! its own: the caller confirms it with a status inquiry.

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use hmac::{Hmac, KeyInit, Mac};
use ring::rand::SystemRandom;
use ring::signature::{RSA_PKCS1_SHA256, RsaKeyPair};
use rosela_payments_core::{
    CreatedPayment, Method, PaymentError, PaymentProvider, PaymentRequest, PaymentStatus, Rupiah,
    StatementLine, check_amount,
};
use serde_json::{Value, json};
use sha2::{Digest, Sha256, Sha512};
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// SNAP credentials and identifiers of one facility at one bank.
#[derive(Clone)]
pub struct SnapConfig {
    pub base_url: String,
    /// `X-CLIENT-KEY`; also sent as `X-PARTNER-ID`.
    pub client_key: String,
    pub client_secret: String,
    /// The facility's RSA private key, PKCS#8 PEM (`BEGIN PRIVATE KEY`).
    pub private_key_pem: String,
    /// `CHANNEL-ID` agreed with the bank.
    pub channel_id: String,
    /// The bank's prefix of the facility's virtual accounts (BIN and
    /// company code), up to 8 digits.
    pub partner_service_id: String,
    /// QRIS merchant id.
    pub merchant_id: String,
    /// The account statements are read from.
    pub account_no: String,
}

impl std::fmt::Debug for SnapConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SnapConfig")
            .field("base_url", &self.base_url)
            .field("client_key", &self.client_key)
            .field("client_secret", &"***")
            .field("private_key_pem", &"***")
            .field("channel_id", &self.channel_id)
            .field("partner_service_id", &self.partner_service_id)
            .field("merchant_id", &self.merchant_id)
            .field("account_no", &self.account_no)
            .finish()
    }
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("SNAP configuration: {0}")]
    Config(String),
    #[error("bank unreachable: {0}")]
    Network(String),
    #[error("bank rejected the credentials")]
    Unauthorized,
    #[error("bank answered HTTP {status}")]
    Status { status: u16 },
    #[error("bank refused ({code}): {message}")]
    Refused { code: String, message: String },
    #[error("bank answer not understood: {0}")]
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

impl From<Error> for PaymentError {
    fn from(e: Error) -> Self {
        PaymentError::Provider(e.to_string())
    }
}

/// HTTPS, except a loopback address for tests and local mock servers.
pub fn check_url(value: &str) -> Result<url::Url, Error> {
    let u = url::Url::parse(value.trim()).map_err(|e| Error::Config(e.to_string()))?;
    let loopback = matches!(u.host_str(), Some("localhost" | "127.0.0.1" | "[::1]"));
    if u.scheme() == "https" || (u.scheme() == "http" && loopback) {
        Ok(u)
    } else {
        Err(Error::Config("URL must use https".into()))
    }
}

/// Reads a PKCS#8 PEM private key into DER.
pub fn pem_to_der(pem: &str) -> Result<Vec<u8>, Error> {
    let body: String = pem
        .lines()
        .map(str::trim)
        .skip_while(|l| !l.starts_with("-----BEGIN PRIVATE KEY-----"))
        .skip(1)
        .take_while(|l| !l.starts_with("-----END"))
        .collect();
    if body.is_empty() {
        return Err(Error::Config("private key must be PKCS#8 PEM".into()));
    }
    STANDARD
        .decode(body)
        .map_err(|_| Error::Config("private key is not valid PEM".into()))
}

/// `X-TIMESTAMP`: local time in Western Indonesia, `2026-12-24T10:15:00+07:00`.
pub fn timestamp(now: time::OffsetDateTime) -> String {
    let wib = time::UtcOffset::from_hms(7, 0, 0).unwrap_or(time::UtcOffset::UTC);
    let t = now.to_offset(wib);
    format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}+07:00",
        t.year(),
        u8::from(t.month()),
        t.day(),
        t.hour(),
        t.minute(),
        t.second()
    )
}

/// Removes whitespace outside strings, as SNAP's "minify" before hashing.
pub fn minify(body: &str) -> String {
    let mut out = String::with_capacity(body.len());
    let mut in_string = false;
    let mut escaped = false;
    for c in body.chars() {
        if in_string {
            out.push(c);
            if escaped {
                escaped = false;
            } else if c == '\\' {
                escaped = true;
            } else if c == '"' {
                in_string = false;
            }
        } else if c == '"' {
            in_string = true;
            out.push(c);
        } else if !c.is_whitespace() {
            out.push(c);
        }
    }
    out
}

fn body_hash(body: &str) -> String {
    hex::encode(Sha256::digest(minify(body).as_bytes()))
}

fn hmac_base64(secret: &str, text: &str) -> String {
    // HMAC accepts keys of any length, so this cannot fail.
    let Ok(mut mac) = Hmac::<Sha512>::new_from_slice(secret.as_bytes()) else {
        return String::new();
    };
    mac.update(text.as_bytes());
    STANDARD.encode(mac.finalize().into_bytes())
}

/// The symmetric signature of a transaction request.
pub fn transaction_signature(
    secret: &str,
    method: &str,
    path: &str,
    access_token: &str,
    body: &str,
    timestamp: &str,
) -> String {
    hmac_base64(
        secret,
        &format!(
            "{method}:{path}:{access_token}:{}:{timestamp}",
            body_hash(body)
        ),
    )
}

/// The signature of a notification the bank sends to the hospital:
/// HMAC-SHA512 keyed with the notification secret over
/// `METHOD:path:lowercase(hex(sha256(minified body))):timestamp`.
pub fn notification_signature(
    secret: &str,
    method: &str,
    path: &str,
    body: &str,
    timestamp: &str,
) -> String {
    hmac_base64(
        secret,
        &format!("{method}:{path}:{}:{timestamp}", body_hash(body)),
    )
}

/// Checks a notification's `X-SIGNATURE` in constant time.
pub fn verify_notification(
    secret: &str,
    method: &str,
    path: &str,
    body: &str,
    timestamp: &str,
    signature: &str,
) -> bool {
    use subtle::ConstantTimeEq;
    let expected = notification_signature(secret, method, path, body, timestamp);
    !secret.is_empty()
        && expected
            .as_bytes()
            .ct_eq(signature.trim().as_bytes())
            .into()
}

/// What a notification names: Rosela's reference (the virtual account's
/// `trxId` or QRIS `originalPartnerReferenceNo`) when it gives one.
pub fn notification_reference(body: &Value) -> Option<String> {
    for key in ["trxId", "originalPartnerReferenceNo", "partnerReferenceNo"] {
        if let Some(v) = body.get(key).and_then(Value::as_str)
            && !v.trim().is_empty()
        {
            return Some(v.trim().to_owned());
        }
    }
    None
}

/// The answer the bank expects to a notification.
pub fn notification_ack(service_code: &str) -> Value {
    json!({ "responseCode": format!("200{service_code}00"), "responseMessage": "Successful" })
}

/// `200xx00`-style codes: HTTP status, service code, case code.
fn is_success(code: &str) -> bool {
    code.len() == 7 && code.starts_with('2') && code.ends_with("00")
}

/// SHA256withRSA over `client_key|timestamp`, Base64.
pub fn token_signature(key_der: &[u8], client_key: &str, ts: &str) -> Result<String, Error> {
    let pair = RsaKeyPair::from_pkcs8(key_der)
        .map_err(|_| Error::Config("private key is not a usable RSA key".into()))?;
    let mut sig = vec![0u8; pair.public().modulus_len()];
    pair.sign(
        &RSA_PKCS1_SHA256,
        &SystemRandom::new(),
        format!("{client_key}|{ts}").as_bytes(),
        &mut sig,
    )
    .map_err(|_| Error::Config("could not sign with the private key".into()))?;
    Ok(STANDARD.encode(sig))
}

/// The partner service id, left-padded with spaces to 8 characters.
fn padded_service_id(id: &str) -> String {
    format!("{:>8}", id.trim())
}

pub struct SnapClient {
    http: reqwest::Client,
    base: url::Url,
    config: SnapConfig,
    key_der: Vec<u8>,
    token: Mutex<Option<(String, Instant)>>,
}

impl std::fmt::Debug for SnapClient {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SnapClient")
            .field("base", &self.base.as_str())
            .finish_non_exhaustive()
    }
}

impl SnapClient {
    pub fn new(config: SnapConfig) -> Result<Self, Error> {
        let base = check_url(&config.base_url)?;
        let key_der = pem_to_der(&config.private_key_pem)?;
        RsaKeyPair::from_pkcs8(&key_der)
            .map_err(|_| Error::Config("private key is not a usable RSA key".into()))?;
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(20))
            .build()
            .map_err(|e| Error::Config(e.to_string()))?;
        Ok(Self {
            http,
            base,
            config,
            key_der,
            token: Mutex::new(None),
        })
    }

    fn url(&self, path: &str) -> Result<url::Url, Error> {
        let mut u = self.base.clone();
        let prefix = u.path().trim_end_matches('/').to_owned();
        u.set_path(&format!("{prefix}{path}"));
        Ok(u)
    }

    async fn access_token(&self) -> Result<String, Error> {
        if let Ok(guard) = self.token.lock()
            && let Some((t, until)) = guard.as_ref()
            && Instant::now() < *until
        {
            return Ok(t.clone());
        }
        let ts = timestamp(time::OffsetDateTime::now_utc());
        let sig = token_signature(&self.key_der, &self.config.client_key, &ts)?;
        let res = self
            .http
            .post(self.url("/snap/v1.0/access-token/b2b")?)
            .header("X-TIMESTAMP", &ts)
            .header("X-CLIENT-KEY", &self.config.client_key)
            .header("X-SIGNATURE", sig)
            .json(&json!({ "grantType": "client_credentials" }))
            .send()
            .await
            .map_err(|e| Error::Network(e.without_url().to_string()))?;
        let status = res.status().as_u16();
        if status == 401 || status == 403 {
            return Err(Error::Unauthorized);
        }
        let body: Value = res
            .json()
            .await
            .map_err(|_| Error::Decode("token answer is not JSON".into()))?;
        let token = body
            .get("accessToken")
            .and_then(Value::as_str)
            .ok_or_else(|| {
                if status >= 400 {
                    Error::Status { status }
                } else {
                    Error::Decode("no access token".into())
                }
            })?
            .to_owned();
        let seconds = body
            .get("expiresIn")
            .and_then(|v| {
                v.as_u64()
                    .or_else(|| v.as_str().and_then(|s| s.parse().ok()))
            })
            .unwrap_or(900);
        // Renew a minute early.
        let until = Instant::now() + Duration::from_secs(seconds.saturating_sub(60).max(30));
        if let Ok(mut guard) = self.token.lock() {
            *guard = Some((token.clone(), until));
        }
        Ok(token)
    }

    /// Sends a signed transaction request and returns the answer once its
    /// `responseCode` reports success.
    pub async fn call(&self, path: &str, body: &Value) -> Result<Value, Error> {
        let token = self.access_token().await?;
        let text = serde_json::to_string(body).map_err(|e| Error::Decode(e.to_string()))?;
        let ts = timestamp(time::OffsetDateTime::now_utc());
        let sig =
            transaction_signature(&self.config.client_secret, "POST", path, &token, &text, &ts);
        let external_id: String = uuid::Uuid::new_v4()
            .as_u128()
            .to_string()
            .chars()
            .take(20)
            .collect();
        let res = self
            .http
            .post(self.url(path)?)
            .header("Authorization", format!("Bearer {token}"))
            .header("X-TIMESTAMP", &ts)
            .header("X-SIGNATURE", sig)
            .header("X-PARTNER-ID", &self.config.client_key)
            .header("X-EXTERNAL-ID", external_id)
            .header("CHANNEL-ID", &self.config.channel_id)
            .header("Content-Type", "application/json")
            .body(text)
            .send()
            .await
            .map_err(|e| Error::Network(e.without_url().to_string()))?;
        let status = res.status().as_u16();
        if status == 401 {
            if let Ok(mut guard) = self.token.lock() {
                *guard = None;
            }
            return Err(Error::Unauthorized);
        }
        let answer: Value = match res.json().await {
            Ok(v) => v,
            Err(_) if status >= 400 => return Err(Error::Status { status }),
            Err(_) => return Err(Error::Decode("answer is not JSON".into())),
        };
        let code = answer
            .get("responseCode")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned();
        if is_success(&code) {
            Ok(answer)
        } else if status >= 500 || status == 429 {
            Err(Error::Status { status })
        } else {
            Err(Error::Refused {
                message: answer
                    .get("responseMessage")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .chars()
                    .take(200)
                    .collect(),
                code,
            })
        }
    }

    fn amount(value: Rupiah) -> Value {
        json!({ "value": value.to_decimal_string(), "currency": "IDR" })
    }

    async fn create_va(&self, r: &PaymentRequest) -> Result<CreatedPayment, Error> {
        let service = padded_service_id(&self.config.partner_service_id);
        let va = format!("{service}{}", r.reference);
        let body = json!({
            "partnerServiceId": service,
            "customerNo": r.reference,
            "virtualAccountNo": va,
            "virtualAccountName": r.payer_name.chars().take(60).collect::<String>(),
            "trxId": r.reference,
            "totalAmount": Self::amount(r.amount),
            "virtualAccountTrxType": "C",
            "expiredDate": r.expires_at,
        });
        let answer = self.call("/snap/v1.0/transfer-va/create-va", &body).await?;
        let data = answer.get("virtualAccountData").unwrap_or(&Value::Null);
        let number = data
            .get("virtualAccountNo")
            .and_then(Value::as_str)
            .unwrap_or(&va)
            .trim()
            .to_owned();
        Ok(CreatedPayment {
            provider_reference: number.clone(),
            virtual_account_no: Some(number),
            qr_content: None,
        })
    }

    async fn create_qris(&self, r: &PaymentRequest) -> Result<CreatedPayment, Error> {
        let body = json!({
            "partnerReferenceNo": r.reference,
            "amount": Self::amount(r.amount),
            "merchantId": self.config.merchant_id,
            "validityPeriod": r.expires_at,
        });
        let answer = self.call("/snap/v1.0/qr/qr-mpm-generate", &body).await?;
        let qr = answer
            .get("qrContent")
            .and_then(Value::as_str)
            .ok_or_else(|| Error::Decode("no qrContent".into()))?
            .to_owned();
        let reference = answer
            .get("referenceNo")
            .and_then(Value::as_str)
            .unwrap_or(&r.reference)
            .to_owned();
        Ok(CreatedPayment {
            provider_reference: reference,
            virtual_account_no: None,
            qr_content: Some(qr),
        })
    }
}

impl PaymentProvider for SnapClient {
    async fn create(&self, request: &PaymentRequest) -> Result<CreatedPayment, PaymentError> {
        check_amount(request.method, request.amount)?;
        if request.reference.is_empty() || !request.reference.bytes().all(|b| b.is_ascii_digit()) {
            return Err(PaymentError::Provider("reference must be digits".into()));
        }
        Ok(match request.method {
            Method::VirtualAccount => self.create_va(request).await?,
            Method::QrisDynamic => self.create_qris(request).await?,
            Method::HostToHost => {
                return Err(PaymentError::Provider(
                    "host-to-host payments are matched from the statement".into(),
                ));
            }
        })
    }

    async fn status(
        &self,
        method: Method,
        reference: &str,
        provider_reference: &str,
    ) -> Result<PaymentStatus, PaymentError> {
        match method {
            Method::VirtualAccount => {
                let service = padded_service_id(&self.config.partner_service_id);
                let body = json!({
                    "partnerServiceId": service,
                    "customerNo": reference,
                    "virtualAccountNo": provider_reference,
                    "inquiryRequestId": uuid::Uuid::new_v4().to_string(),
                });
                let answer = self.call("/snap/v1.0/transfer-va/status", &body).await?;
                let flag = answer
                    .pointer("/virtualAccountData/paymentFlagStatus")
                    .and_then(Value::as_str)
                    .unwrap_or("");
                Ok(if flag == "00" {
                    PaymentStatus::Paid
                } else {
                    PaymentStatus::Pending
                })
            }
            Method::QrisDynamic => {
                let body = json!({
                    "originalReferenceNo": provider_reference,
                    "originalPartnerReferenceNo": reference,
                    "serviceCode": "47",
                    "merchantId": self.config.merchant_id,
                });
                let answer = self.call("/snap/v1.0/qr/qr-mpm-query", &body).await?;
                let status = answer
                    .get("latestTransactionStatus")
                    .and_then(Value::as_str)
                    .unwrap_or("");
                Ok(match status {
                    "00" => PaymentStatus::Paid,
                    "05" | "06" => PaymentStatus::Cancelled,
                    _ => PaymentStatus::Pending,
                })
            }
            Method::HostToHost => Ok(PaymentStatus::Pending),
        }
    }

    async fn statement(&self, from: &str, to: &str) -> Result<Vec<StatementLine>, PaymentError> {
        let body = json!({
            "partnerReferenceNo": uuid::Uuid::new_v4().simple().to_string(),
            "accountNo": self.config.account_no,
            "fromDateTime": from,
            "toDateTime": to,
        });
        let answer = self.call("/snap/v1.0/bank-statement", &body).await?;
        let mut out = Vec::new();
        for (n, line) in answer
            .get("detailData")
            .and_then(Value::as_array)
            .map(Vec::as_slice)
            .unwrap_or_default()
            .iter()
            .enumerate()
        {
            let Some(amount) = line
                .pointer("/amount/value")
                .and_then(Value::as_str)
                .and_then(Rupiah::parse_decimal)
            else {
                continue;
            };
            let debit = line
                .get("type")
                .and_then(Value::as_str)
                .is_some_and(|t| t.eq_ignore_ascii_case("debit") || t.eq_ignore_ascii_case("d"));
            let booked_at = line
                .get("transactionDate")
                .and_then(Value::as_str)
                .unwrap_or(to)
                .to_owned();
            let description = line
                .get("remark")
                .and_then(Value::as_str)
                .unwrap_or("")
                .chars()
                .take(300)
                .collect::<String>();
            let bank_reference = line
                .get("referenceNo")
                .or_else(|| line.pointer("/detailInfo/referenceNo"))
                .and_then(Value::as_str)
                .map(str::to_owned)
                .unwrap_or_else(|| format!("{booked_at}#{n}"));
            out.push(StatementLine {
                bank_reference,
                booked_at,
                amount: if debit {
                    Rupiah(-amount.0.abs())
                } else {
                    amount
                },
                description,
            });
        }
        Ok(out)
    }
}

// ----- money going out -----------------------------------------------------------------

/// How a transfer travels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransferService {
    /// Within the same bank.
    Internal,
    /// To another bank, at once.
    Online,
    /// To another bank by the national clearing (SKNBI).
    Clearing,
    Rtgs,
}

impl TransferService {
    fn path(self) -> &'static str {
        match self {
            TransferService::Internal => "/snap/v1.0/transfer-intrabank",
            TransferService::Online => "/snap/v1.0/transfer-interbank",
            TransferService::Clearing => "/snap/v1.0/transfer-skn",
            TransferService::Rtgs => "/snap/v1.0/transfer-rtgs",
        }
    }

    /// The number of the service in the standard, asked for by the inquiry.
    fn code(self) -> &'static str {
        match self {
            TransferService::Internal => "17",
            TransferService::Online => "18",
            TransferService::Rtgs => "22",
            TransferService::Clearing => "23",
        }
    }
}

#[derive(Debug, Clone)]
pub struct Transfer<'a> {
    pub service: TransferService,
    /// Ours, digits only, new for every transfer.
    pub reference: &'a str,
    pub amount: Rupiah,
    pub bank_code: &'a str,
    pub bank_name: &'a str,
    pub account_no: &'a str,
    pub holder_name: &'a str,
    pub holder_is_business: bool,
    pub remark: &'a str,
    /// Why the money goes, in the codes of BI-FAST, for an online transfer.
    pub purpose_code: Option<&'a str>,
    pub at: time::OffsetDateTime,
}

/// What became of a transfer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TransferState {
    Done {
        bank_reference: Option<String>,
    },
    InProgress {
        bank_reference: Option<String>,
    },
    Failed {
        message: String,
    },
    /// The bank knows nothing of it.
    Unknown,
}

fn text_of(v: &Value, key: &str) -> Option<String> {
    v.get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
}

impl SnapClient {
    /// The name of an account, as its bank has it.
    pub async fn account_holder(
        &self,
        same_bank: bool,
        bank_code: &str,
        account_no: &str,
        reference: &str,
    ) -> Result<String, Error> {
        let (path, body) = if same_bank {
            (
                "/snap/v1.0/account-inquiry-internal",
                json!({ "partnerReferenceNo": reference, "beneficiaryAccountNo": account_no }),
            )
        } else {
            (
                "/snap/v1.0/account-inquiry-external",
                json!({ "partnerReferenceNo": reference, "beneficiaryBankCode": bank_code,
                        "beneficiaryAccountNo": account_no }),
            )
        };
        let answer = self.call(path, &body).await?;
        text_of(&answer, "beneficiaryAccountName")
            .ok_or_else(|| Error::Decode("no beneficiaryAccountName".into()))
    }

    /// Sends money. After an error that is not a clear refusal the money may
    /// have gone all the same: ask with [`SnapClient::transfer_state`] and
    /// never send it again.
    pub async fn transfer(&self, t: &Transfer<'_>) -> Result<TransferState, Error> {
        let mut body = json!({
            "partnerReferenceNo": t.reference,
            "amount": Self::amount(t.amount),
            "beneficiaryAccountName": t.holder_name,
            "beneficiaryAccountNo": t.account_no,
            "currency": "IDR",
            "customerReference": t.reference,
            "feeType": "OUR",
            "remark": t.remark,
            "sourceAccountNo": self.config.account_no,
            "transactionDate": timestamp(t.at),
        });
        if let Some(o) = body.as_object_mut() {
            if t.service != TransferService::Internal {
                o.insert("beneficiaryBankCode".into(), t.bank_code.into());
                o.insert("beneficiaryBankName".into(), t.bank_name.into());
            }
            if matches!(t.service, TransferService::Clearing | TransferService::Rtgs) {
                let kind = if t.holder_is_business { "2" } else { "1" };
                o.insert("beneficiaryCustomerResidence".into(), "1".into());
                o.insert("beneficiaryCustomerType".into(), kind.into());
                o.insert("senderCustomerResidence".into(), "1".into());
                o.insert("senderCustomerType".into(), "2".into());
            }
            if let Some(code) = t.purpose_code {
                o.insert("additionalInfo".into(), json!({ "purposeCode": code }));
            }
        }
        let answer = self.call(t.service.path(), &body).await?;
        let bank_reference = text_of(&answer, "referenceNo");
        // 202: taken in, and not finished yet.
        let accepted = text_of(&answer, "responseCode").is_some_and(|c| c.starts_with("202"));
        Ok(if accepted {
            TransferState::InProgress { bank_reference }
        } else {
            TransferState::Done { bank_reference }
        })
    }

    /// Asks what became of a transfer.
    pub async fn transfer_state(
        &self,
        service: TransferService,
        reference: &str,
        bank_reference: Option<&str>,
        amount: Rupiah,
        sent_at: time::OffsetDateTime,
    ) -> Result<TransferState, Error> {
        let mut body = json!({
            "originalPartnerReferenceNo": reference,
            "serviceCode": service.code(),
            "transactionDate": timestamp(sent_at),
            "amount": Self::amount(amount),
        });
        if let (Some(o), Some(r)) = (body.as_object_mut(), bank_reference) {
            o.insert("originalReferenceNo".into(), r.into());
        }
        let answer = match self.call("/snap/v1.0/transfer/status", &body).await {
            Ok(v) => v,
            // 404 with case 01: transaction not found.
            Err(Error::Refused { code, .. }) if code.starts_with("404") && code.ends_with("01") => {
                return Ok(TransferState::Unknown);
            }
            Err(e) => return Err(e),
        };
        let bank_reference = text_of(&answer, "originalReferenceNo")
            .or_else(|| text_of(&answer, "referenceNo"))
            .or_else(|| bank_reference.map(str::to_owned));
        let message = text_of(&answer, "transactionStatusDesc").unwrap_or_default();
        Ok(
            match text_of(&answer, "latestTransactionStatus").as_deref() {
                Some("00") => TransferState::Done { bank_reference },
                Some("04") => TransferState::Failed {
                    message: format!("refunded {message}").trim().to_owned(),
                },
                Some("05") => TransferState::Failed {
                    message: format!("cancelled {message}").trim().to_owned(),
                },
                Some("06") => TransferState::Failed {
                    message: format!("failed {message}").trim().to_owned(),
                },
                Some("07") => TransferState::Unknown,
                _ => TransferState::InProgress { bank_reference },
            },
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn minify_keeps_strings() {
        assert_eq!(
            minify("{ \"a\" : \"b c\",\n \"d\": [1, 2] }"),
            "{\"a\":\"b c\",\"d\":[1,2]}"
        );
        assert_eq!(minify(r#"{"q": "say \"hi\" "}"#), r#"{"q":"say \"hi\" "}"#);
    }

    #[test]
    fn timestamps_are_wib() {
        let t = time::macros::datetime!(2026-12-24 03:15:09 UTC);
        assert_eq!(timestamp(t), "2026-12-24T10:15:09+07:00");
    }

    #[test]
    fn notifications() {
        let body = r#"{"trxId": "000123", "paidAmount": {"value": "1.00"}}"#;
        let sig = notification_signature("s3cret", "POST", "/notify", body, "T");
        assert!(verify_notification(
            "s3cret", "POST", "/notify", body, "T", &sig
        ));
        assert!(!verify_notification(
            "other", "POST", "/notify", body, "T", &sig
        ));
        assert!(!verify_notification("", "POST", "/notify", body, "T", &sig));
        let v: Value = serde_json::from_str(body).unwrap_or_default();
        assert_eq!(notification_reference(&v).as_deref(), Some("000123"));
    }

    #[test]
    fn codes() {
        assert!(is_success("2002700"));
        assert!(!is_success("4012700"));
        assert!(!is_success("2002701"));
        assert_eq!(padded_service_id("1234"), "    1234");
    }
}
