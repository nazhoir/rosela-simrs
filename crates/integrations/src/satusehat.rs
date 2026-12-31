// SPDX-License-Identifier: Apache-2.0
//! SATUSEHAT platform (FHIR R4). Base URLs and credentials come from
//! configuration per facility; nothing is hard-coded, because the Ministry
//! of Health publishes them per environment in its own documentation.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Environment {
    Development,
    Staging,
    Production,
}

/// Connection settings for one facility. Secrets are held by the caller and
/// are never logged; `Debug` hides them.
#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub struct SatusehatConfig {
    pub environment: Environment,
    pub auth_url: String,
    pub base_url: String,
    pub organization_id: String,
    pub client_id: String,
    pub client_secret: String,
}

impl std::fmt::Debug for SatusehatConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SatusehatConfig")
            .field("environment", &self.environment)
            .field("base_url", &self.base_url)
            .field("organization_id", &self.organization_id)
            .field("client_id", &"***")
            .field("client_secret", &"***")
            .finish()
    }
}

/// NIK identifier system of SATUSEHAT patients and practitioners.
pub const NIK_SYSTEM: &str = "https://fhir.kemkes.go.id/id/nik";

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("SATUSEHAT configuration: {0}")]
    Config(String),
    #[error("SATUSEHAT unreachable: {0}")]
    Network(String),
    #[error("SATUSEHAT rejected the credentials")]
    Unauthorized,
    #[error("SATUSEHAT answered {status}: {body}")]
    Status { status: u16, body: String },
    #[error("SATUSEHAT answer not understood: {0}")]
    Decode(String),
}

impl Error {
    /// Whether sending again later may succeed: network trouble, rate
    /// limits and server errors. Rejected data or credentials need a person.
    pub fn is_retryable(&self) -> bool {
        match self {
            Error::Network(_) => true,
            Error::Status { status, .. } => *status == 429 || *status >= 500,
            Error::Config(_) | Error::Unauthorized | Error::Decode(_) => false,
        }
    }
}

/// Checks the two base URLs: HTTPS, except a loopback address for tests
/// and local mock servers.
pub fn check_url(value: &str) -> Result<url::Url, Error> {
    crate::https_url(value).map_err(Error::Config)
}

/// One resource that SATUSEHAT created from a transaction bundle.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Created {
    pub resource_type: String,
    pub id: String,
}

/// A client for one facility. It fetches an access token with the client
/// credentials grant and keeps it until shortly before it expires.
pub struct Client {
    http: reqwest::Client,
    auth_url: url::Url,
    base_url: url::Url,
    client_id: String,
    client_secret: String,
    token: tokio::sync::Mutex<Option<(String, std::time::Instant)>>,
}

impl std::fmt::Debug for Client {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Client")
            .field("base_url", &self.base_url.as_str())
            .finish_non_exhaustive()
    }
}

fn join(base: &url::Url, path: &str) -> Result<url::Url, Error> {
    let mut text = base.as_str().trim_end_matches('/').to_owned();
    text.push('/');
    text.push_str(path.trim_start_matches('/'));
    url::Url::parse(&text).map_err(|e| Error::Config(e.to_string()))
}

impl Client {
    pub fn new(config: &SatusehatConfig) -> Result<Self, Error> {
        let http = reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(30))
            .user_agent("rosela-integrations")
            .build()
            .map_err(|e| Error::Config(e.to_string()))?;
        Ok(Self {
            http,
            auth_url: check_url(&config.auth_url)?,
            base_url: check_url(&config.base_url)?,
            client_id: config.client_id.clone(),
            client_secret: config.client_secret.clone(),
            token: tokio::sync::Mutex::new(None),
        })
    }

    /// An access token, fetched again when the cached one is about to expire.
    pub async fn token(&self) -> Result<String, Error> {
        let mut cached = self.token.lock().await;
        if let Some((token, until)) = cached.as_ref()
            && std::time::Instant::now() < *until
        {
            return Ok(token.clone());
        }
        let mut url = join(&self.auth_url, "accesstoken")?;
        url.query_pairs_mut()
            .append_pair("grant_type", "client_credentials");
        let res = self
            .http
            .post(url)
            .form(&[
                ("client_id", self.client_id.as_str()),
                ("client_secret", self.client_secret.as_str()),
            ])
            .send()
            .await
            .map_err(|e| Error::Network(e.without_url().to_string()))?;
        let status = res.status().as_u16();
        if status == 401 || status == 403 {
            return Err(Error::Unauthorized);
        }
        let body: serde_json::Value = read(res, status).await?;
        let token = body["access_token"]
            .as_str()
            .ok_or_else(|| Error::Decode("no access_token".into()))?
            .to_owned();
        // `expires_in` comes as a number or a string of seconds.
        let secs = body["expires_in"]
            .as_u64()
            .or_else(|| body["expires_in"].as_str().and_then(|s| s.parse().ok()))
            .unwrap_or(3600);
        let until =
            std::time::Instant::now() + std::time::Duration::from_secs(secs.saturating_sub(60));
        *cached = Some((token.clone(), until));
        Ok(token)
    }

    /// Sends a request with the access token. A token that SATUSEHAT ended
    /// early is replaced once.
    async fn send(&self, request: reqwest::RequestBuilder) -> Result<serde_json::Value, Error> {
        let mut replaced = false;
        loop {
            let attempt = request
                .try_clone()
                .ok_or_else(|| Error::Config("request cannot be repeated".into()))?;
            let res = attempt
                .bearer_auth(self.token().await?)
                .send()
                .await
                .map_err(|e| Error::Network(e.without_url().to_string()))?;
            let status = res.status().as_u16();
            if status != 401 {
                return read(res, status).await;
            }
            self.token.lock().await.take();
            if replaced {
                return Err(Error::Unauthorized);
            }
            replaced = true;
        }
    }

    async fn get(&self, path: &str, query: &[(&str, &str)]) -> Result<serde_json::Value, Error> {
        let mut url = join(&self.base_url, path)?;
        url.query_pairs_mut().extend_pairs(query);
        self.send(self.http.get(url)).await
    }

    /// The SATUSEHAT id of the first resource of `kind` with this NIK.
    async fn find_by_nik(&self, kind: &str, nik: &str) -> Result<Option<String>, Error> {
        let identifier = format!("{NIK_SYSTEM}|{nik}");
        let bundle = self
            .get(kind, &[("identifier", identifier.as_str())])
            .await?;
        Ok(bundle["entry"]
            .as_array()
            .and_then(|e| e.first())
            .and_then(|e| e["resource"]["id"].as_str())
            .map(str::to_owned))
    }

    pub async fn find_patient_by_nik(&self, nik: &str) -> Result<Option<String>, Error> {
        self.find_by_nik("Patient", nik).await
    }

    pub async fn find_practitioner_by_nik(&self, nik: &str) -> Result<Option<String>, Error> {
        self.find_by_nik("Practitioner", nik).await
    }

    /// Posts a transaction bundle and returns what was created, in the
    /// order of the bundle's entries.
    pub async fn post_bundle(&self, bundle: &serde_json::Value) -> Result<Vec<Created>, Error> {
        // A transaction is posted to the base URL itself.
        let url = url::Url::parse(self.base_url.as_str().trim_end_matches('/'))
            .map_err(|e| Error::Config(e.to_string()))?;
        let body = self.send(self.http.post(url).json(bundle)).await?;
        let entries = body["entry"]
            .as_array()
            .ok_or_else(|| Error::Decode("bundle answer without entry".into()))?;
        entries.iter().map(created).collect()
    }
}

/// Reads one entry of a transaction answer: `resourceType` and
/// `resourceID`, or else the `location` (`Encounter/abc/_history/1`).
fn created(entry: &serde_json::Value) -> Result<Created, Error> {
    let r = &entry["response"];
    if let (Some(t), Some(id)) = (r["resourceType"].as_str(), r["resourceID"].as_str()) {
        return Ok(Created {
            resource_type: t.to_owned(),
            id: id.to_owned(),
        });
    }
    let location = r["location"]
        .as_str()
        .ok_or_else(|| Error::Decode("entry without resource id".into()))?;
    let mut parts = location.trim_start_matches('/').split('/');
    match (parts.next(), parts.next()) {
        (Some(t), Some(id)) => Ok(Created {
            resource_type: t.to_owned(),
            id: id.to_owned(),
        }),
        _ => Err(Error::Decode("entry location not understood".into())),
    }
}

async fn read(res: reqwest::Response, status: u16) -> Result<serde_json::Value, Error> {
    let text = res
        .text()
        .await
        .map_err(|e| Error::Network(e.without_url().to_string()))?;
    if !(200..300).contains(&status) {
        // Keep a short excerpt: OperationOutcome text helps the operator.
        let body: String = text.chars().take(500).collect();
        return Err(Error::Status { status, body });
    }
    serde_json::from_str(&text).map_err(|e| Error::Decode(e.to_string()))
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn debug_hides_secrets() {
        let c = SatusehatConfig {
            environment: Environment::Development,
            auth_url: "https://auth.example".into(),
            base_url: "https://fhir.example".into(),
            organization_id: "org".into(),
            client_id: "id-123".into(),
            client_secret: "secret-456".into(),
        };
        let text = format!("{c:?}");
        assert!(!text.contains("id-123") && !text.contains("secret-456"));
    }

    #[test]
    fn urls() {
        assert!(check_url("https://api.example/fhir-r4/v1").is_ok());
        assert!(check_url("http://127.0.0.1:9000/fhir").is_ok());
        assert!(check_url("http://api.example/fhir").is_err());
        assert!(check_url("ftp://api.example").is_err());
        let base = url::Url::parse("https://a.example/fhir-r4/v1/").unwrap();
        assert_eq!(
            join(&base, "Patient").unwrap().as_str(),
            "https://a.example/fhir-r4/v1/Patient"
        );
    }

    #[test]
    fn created_entries() {
        let a =
            serde_json::json!({ "response": { "resourceType": "Encounter", "resourceID": "e1" } });
        assert_eq!(created(&a).unwrap().id, "e1");
        let b = serde_json::json!({ "response": { "location": "Condition/c9/_history/1" } });
        let c = created(&b).unwrap();
        assert_eq!(
            (c.resource_type.as_str(), c.id.as_str()),
            ("Condition", "c9")
        );
        assert!(created(&serde_json::json!({})).is_err());
    }

    #[test]
    fn retryable() {
        assert!(Error::Network("x".into()).is_retryable());
        assert!(
            Error::Status {
                status: 503,
                body: String::new()
            }
            .is_retryable()
        );
        assert!(
            !Error::Status {
                status: 400,
                body: String::new()
            }
            .is_retryable()
        );
        assert!(!Error::Unauthorized.is_retryable());
    }

    #[tokio::test]
    async fn token_search_and_bundle_against_a_mock() {
        use axum::routing::{get, post};
        use axum::{Json, Router};
        let app = Router::new()
            .route(
                "/oauth2/v1/accesstoken",
                post(|| async { Json(serde_json::json!({ "access_token": "t0k", "expires_in": "3599" })) }),
            )
            .route(
                "/fhir/Patient",
                get(|q: axum::extract::RawQuery, h: axum::http::HeaderMap| async move {
                    assert_eq!(h["authorization"], "Bearer t0k");
                    let q = q.0.unwrap_or_default();
                    assert!(q.contains("3301010101010001"), "{q}");
                    Json(serde_json::json!({ "entry": [{ "resource": { "id": "P001" } }] }))
                }),
            )
            .route(
                "/fhir/Practitioner",
                get(|| async { Json(serde_json::json!({ "total": 0, "entry": [] })) }),
            )
            .route(
                "/fhir",
                post(|Json(b): Json<serde_json::Value>| async move {
                    let n = b["entry"].as_array().unwrap().len();
                    let entry: Vec<_> = (0..n)
                        .map(|i| serde_json::json!({ "response": { "resourceType": "Encounter", "resourceID": format!("r{i}") } }))
                        .collect();
                    Json(serde_json::json!({ "resourceType": "Bundle", "entry": entry }))
                }),
            );
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        let client = Client::new(&SatusehatConfig {
            environment: Environment::Development,
            auth_url: format!("http://{addr}/oauth2/v1"),
            base_url: format!("http://{addr}/fhir"),
            organization_id: "org".into(),
            client_id: "id".into(),
            client_secret: "secret".into(),
        })
        .unwrap();
        assert_eq!(
            client
                .find_patient_by_nik("3301010101010001")
                .await
                .unwrap(),
            Some("P001".into())
        );
        assert_eq!(client.find_practitioner_by_nik("1").await.unwrap(), None);
        let made = client
            .post_bundle(&serde_json::json!({ "resourceType": "Bundle", "type": "transaction", "entry": [{}, {}] }))
            .await
            .unwrap();
        assert_eq!(made.len(), 2);
        assert_eq!(made[1].id, "r1");
    }

    #[tokio::test]
    async fn a_token_ended_early_is_replaced_once() {
        use axum::http::{HeaderMap, StatusCode};
        use axum::routing::{get, post};
        use axum::{Json, Router};
        use std::sync::Arc;
        use std::sync::atomic::{AtomicUsize, Ordering};
        let issued = Arc::new(AtomicUsize::new(0));
        // SATUSEHAT accepts tokens from this number on.
        let valid_from = Arc::new(AtomicUsize::new(1));
        let (tokens, accepts) = (issued.clone(), valid_from.clone());
        let app = Router::new()
            .route(
                "/oauth2/v1/accesstoken",
                post(move || async move {
                    let n = tokens.fetch_add(1, Ordering::SeqCst) + 1;
                    Json(serde_json::json!({ "access_token": n.to_string(), "expires_in": 3599 }))
                }),
            )
            .route(
                "/fhir/Patient",
                get(move |h: HeaderMap| async move {
                    let token = h["authorization"].to_str().unwrap().replace("Bearer ", "");
                    if token.parse::<usize>().unwrap() < accepts.load(Ordering::SeqCst) {
                        return Err(StatusCode::UNAUTHORIZED);
                    }
                    Ok(Json(serde_json::json!({ "entry": [] })))
                }),
            );
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        let client = Client::new(&SatusehatConfig {
            environment: Environment::Development,
            auth_url: format!("http://{addr}/oauth2/v1"),
            base_url: format!("http://{addr}/fhir"),
            organization_id: "org".into(),
            client_id: "id".into(),
            client_secret: "secret".into(),
        })
        .unwrap();
        for _ in 0..3 {
            client.find_patient_by_nik("1").await.unwrap();
        }
        assert_eq!(issued.load(Ordering::SeqCst), 1);
        valid_from.store(2, Ordering::SeqCst);
        client.find_patient_by_nik("1").await.unwrap();
        assert_eq!(issued.load(Ordering::SeqCst), 2);
        // Refused with a new token too: the credentials are the problem.
        valid_from.store(usize::MAX, Ordering::SeqCst);
        assert!(matches!(
            client.find_patient_by_nik("1").await,
            Err(Error::Unauthorized)
        ));
        assert_eq!(issued.load(Ordering::SeqCst), 3);
    }
}
