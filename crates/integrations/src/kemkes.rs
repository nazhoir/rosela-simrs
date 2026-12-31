// SPDX-License-Identifier: Apache-2.0
//! Clients of two services of the Ministry of Health: Sisrute (referrals
//! between facilities) and SIRS Online (the beds of a hospital).
//!
//! Sisrute signs each request with HMAC-SHA256 of the facility's code and
//! the time, keyed with the MD5 of its password. SIRS Online takes the
//! password itself in a header, as its bridging document (version 3) says.

use crate::bpjs::signature;
use md5::{Digest, Md5};
use serde_json::{Value, json};

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("configuration: {0}")]
    Config(String),
    #[error("unreachable: {0}")]
    Network(String),
    #[error("the service rejected the credentials")]
    Unauthorized,
    #[error("the service answered HTTP {status}")]
    Status { status: u16 },
    /// The service said no, in its own words.
    #[error("refused: {0}")]
    Refused(String),
    #[error("answer not understood: {0}")]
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

/// Where a service is and as whom to speak to it.
#[derive(Clone)]
pub struct Config {
    pub base_url: String,
    pub user: String,
    pub password: String,
}

impl std::fmt::Debug for Config {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Config")
            .field("base_url", &self.base_url)
            .finish_non_exhaustive()
    }
}

/// What the two clients share.
#[derive(Debug)]
struct Connection {
    http: reqwest::Client,
    base: url::Url,
    config: Config,
}

impl Connection {
    fn new(config: Config) -> Result<Self, Error> {
        if config.user.trim().is_empty() || config.password.is_empty() {
            return Err(Error::Config("code and password are required".into()));
        }
        Ok(Self {
            http: reqwest::Client::builder()
                .timeout(std::time::Duration::from_secs(30))
                .user_agent("rosela-integrations")
                .build()
                .map_err(|e| Error::Config(e.to_string()))?,
            base: check_url(&config.base_url)?,
            config,
        })
    }

    /// The address of a path; each part is encoded, so a number with a
    /// slash stays one part.
    fn url(&self, path: &[&str], query: &[(&str, &str)]) -> Result<url::Url, Error> {
        let mut url = self.base.clone();
        url.path_segments_mut()
            .map_err(|()| Error::Config("URL cannot hold a path".into()))?
            .pop_if_empty()
            .extend(path);
        if !query.is_empty() {
            url.query_pairs_mut().extend_pairs(query);
        }
        Ok(url)
    }

    fn request(&self, method: http::Method, url: url::Url) -> reqwest::RequestBuilder {
        self.http.request(method, url)
    }
}

fn unix_seconds() -> String {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
        .to_string()
}

/// Sends a request; the answer with its HTTP status.
async fn answer(req: reqwest::RequestBuilder) -> Result<(u16, Option<Value>), Error> {
    let res = req
        .send()
        .await
        .map_err(|e| Error::Network(e.without_url().to_string()))?;
    let status = res.status().as_u16();
    if status == 401 || status == 403 {
        return Err(Error::Unauthorized);
    }
    let text = res
        .text()
        .await
        .map_err(|e| Error::Network(e.without_url().to_string()))?;
    Ok((status, serde_json::from_str(&text).ok()))
}

/// A value the services send as text or as a number.
fn plain(v: &Value) -> String {
    match v {
        Value::String(s) => s.trim().to_owned(),
        Value::Number(n) => n.to_string(),
        _ => String::new(),
    }
}

/// A code list of Sisrute.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reference {
    Facility,
    Reason,
    Diagnosis,
    Service,
    /// Criteria for referring a diagnosis.
    Criterion,
    SpecialCriterion,
    Staff,
    ServiceCategory,
    CareClass,
    CareKind,
    Equipment,
    Infrastructure,
}

impl Reference {
    fn path(self) -> &'static [&'static str] {
        match self {
            Self::Facility => &["referensi", "faskes"],
            Self::Reason => &["referensi", "alasanrujukan"],
            Self::Diagnosis => &["referensi", "diagnosa"],
            Self::Service => &["rsonline", "referensi", "pelayanan"],
            Self::Criterion => &["referensi", "kriteria", "rujukan"],
            Self::SpecialCriterion => &["referensi", "kriteria", "khusus"],
            Self::Staff => &["rsonline", "referensi", "sdm"],
            Self::ServiceCategory => &["rsonline", "referensi", "kategorilayanan"],
            Self::CareClass => &["rsonline", "referensi", "kelas"],
            Self::CareKind => &["referensi", "jenispelayanan"],
            Self::Equipment => &["rsonline", "referensi", "alkes"],
            Self::Infrastructure => &["rsonline", "referensi", "sarana"],
        }
    }
}

/// An entry of a code list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub code: String,
    pub name: String,
}

/// Referrals between facilities.
#[derive(Debug)]
pub struct Sisrute {
    connection: Connection,
    key: String,
}

impl Sisrute {
    pub fn new(config: Config) -> Result<Self, Error> {
        let key = sisrute_key(&config.password);
        Ok(Self {
            connection: Connection::new(config)?,
            key,
        })
    }

    async fn call(
        &self,
        method: http::Method,
        url: url::Url,
        body: Option<&Value>,
    ) -> Result<Value, Error> {
        let user = self.connection.config.user.trim();
        let timestamp = unix_seconds();
        let mut req = self
            .connection
            .request(method, url)
            .header("X-cons-id", user)
            .header("X-Timestamp", &timestamp)
            .header("X-signature", signature(user, &self.key, &timestamp))
            .header("Content-Type", "application/json");
        if let Some(b) = body {
            req = req.body(b.to_string());
        }
        let (status, value) = answer(req).await?;
        let Some(mut value) = value else {
            return Err(if (200..300).contains(&status) {
                Error::Decode("answer is not JSON".into())
            } else {
                Error::Status { status }
            });
        };
        if (200..300).contains(&status) && plain(&value["status"]) == "200" {
            return Ok(value["data"].take());
        }
        // A referral that is not there or was answered already comes back
        // with an HTTP error and the reason in `detail`.
        match plain(&value["detail"]) {
            reason if !reason.is_empty() && status < 500 => Err(Error::Refused(reason)),
            _ if (200..300).contains(&status) => {
                Err(Error::Decode("answer without status 200".into()))
            }
            _ => Err(Error::Status { status }),
        }
    }

    /// A code list, narrowed by the words asked for.
    pub async fn reference(&self, list: Reference, words: &str) -> Result<Vec<Entry>, Error> {
        let query: &[(&str, &str)] = match list {
            Reference::Facility | Reference::Diagnosis => &[("query", words)],
            Reference::Criterion => &[("DIAGNOSA", words)],
            Reference::Service => &[("start", "0"), ("limit", "5000")],
            _ => &[],
        };
        let url = self.connection.url(list.path(), query)?;
        let data = self.call(http::Method::GET, url, None).await?;
        // Lists that take no words come whole and are narrowed here. Criteria
        // are asked for by the diagnosis, which they don't name.
        let narrowed = matches!(
            list,
            Reference::Facility | Reference::Diagnosis | Reference::Criterion
        );
        let needle = words.trim().to_lowercase();
        Ok(data
            .as_array()
            .into_iter()
            .flatten()
            .map(|e| Entry {
                code: first(e, &["KODE", "ID", "id", "kode"]),
                name: first(e, &["NAMA", "DESKRIPSI", "nama", "deskripsi"]),
            })
            .filter(|e| !e.code.is_empty())
            .filter(|e| {
                narrowed
                    || e.name.to_lowercase().contains(&needle)
                    || e.code.to_lowercase().contains(&needle)
            })
            .collect())
    }

    /// Referrals of a day (`YYYY-MM-DD`) that come to the facility.
    pub async fn incoming(&self, day: &str) -> Result<Vec<Value>, Error> {
        let url = self.connection.url(&["rujukan"], &[("tanggal", day)])?;
        match self.call(http::Method::GET, url, None).await? {
            Value::Array(list) => Ok(list),
            _ => Ok(Vec::new()),
        }
    }

    /// Sends a referral; its number there.
    pub async fn refer(&self, body: &Value) -> Result<String, Error> {
        let url = self.connection.url(&["rujukan"], &[])?;
        let data = self.call(http::Method::POST, url, Some(body)).await?;
        match plain(&data["RUJUKAN"]["NOMOR"]) {
            n if n.is_empty() => Err(Error::Decode("referral without a number".into())),
            n => Ok(n),
        }
    }

    pub async fn cancel(&self, number: &str, officer: &Value) -> Result<(), Error> {
        let url = self.connection.url(&["rujukan", "batal", number], &[])?;
        let body = json!({ "PETUGAS": officer });
        self.call(http::Method::PUT, url, Some(&body)).await?;
        Ok(())
    }

    /// Takes in a referred patient, or not.
    pub async fn respond(
        &self,
        number: &str,
        accepted: bool,
        note: &str,
        officer: &Value,
    ) -> Result<(), Error> {
        let url = self.connection.url(&["rujukan", "jawab", number], &[])?;
        let body = json!({
            "DITERIMA": i32::from(accepted), "KETERANGAN": note, "PETUGAS": officer
        });
        self.call(http::Method::PUT, url, Some(&body)).await?;
        Ok(())
    }
}

/// The key of Sisrute's signature: the MD5 of the password, in hex.
pub fn sisrute_key(password: &str) -> String {
    hex::encode(Md5::digest(password.as_bytes()))
}

fn first(v: &Value, keys: &[&str]) -> String {
    keys.iter()
        .map(|k| plain(&v[*k]))
        .find(|s| !s.is_empty())
        .unwrap_or_default()
}

/// Beds of a kind in a room, as SIRS Online keeps them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Beds {
    /// The entry's id there.
    pub id: String,
    pub kind: String,
    pub room: String,
}

/// How many beds a room has now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Counts {
    pub beds: i64,
    pub occupied: i64,
}

/// The beds of a hospital.
#[derive(Debug)]
pub struct SirsOnline {
    connection: Connection,
}

impl SirsOnline {
    pub fn new(config: Config) -> Result<Self, Error> {
        Ok(Self {
            connection: Connection::new(config)?,
        })
    }

    async fn call(
        &self,
        method: http::Method,
        path: &[&str],
        body: Option<&Value>,
    ) -> Result<Value, Error> {
        let url = self.connection.url(path, &[])?;
        let mut req = self
            .connection
            .request(method, url)
            .header("X-rs-id", self.connection.config.user.trim())
            .header("X-Timestamp", unix_seconds())
            .header("X-pass", &self.connection.config.password)
            .header("Content-Type", "application/json");
        if let Some(b) = body {
            req = req.body(b.to_string());
        }
        let (status, value) = answer(req).await?;
        if !(200..300).contains(&status) {
            return Err(Error::Status { status });
        }
        value.ok_or_else(|| Error::Decode("answer is not JSON".into()))
    }

    /// The kinds of bed the ministry counts.
    pub async fn kinds(&self) -> Result<Vec<Entry>, Error> {
        let v = self
            .call(http::Method::GET, &["Referensi", "tempat_tidur"], None)
            .await?;
        Ok(rows(&v)
            .iter()
            .map(|e| Entry {
                code: first(e, &["kode_tt", "id_tt", "kode", "id"]),
                name: first(e, &["nama_tt", "tt", "nama"]),
            })
            .filter(|e| !e.code.is_empty() && !e.name.is_empty())
            .collect())
    }

    /// What the facility reported so far.
    pub async fn beds(&self) -> Result<Vec<Beds>, Error> {
        let v = self.call(http::Method::GET, &["Fasyankes"], None).await?;
        Ok(rows(&v)
            .iter()
            .map(|e| Beds {
                id: plain(&e["id_t_tt"]),
                kind: plain(&e["id_tt"]),
                room: plain(&e["ruang"]),
            })
            .filter(|b| !b.id.is_empty())
            .collect())
    }

    fn body(room: &str, n: Counts) -> Value {
        json!({
            "ruang": room,
            "jumlah_ruang": "1",
            "jumlah": n.beds.to_string(),
            "terpakai": n.occupied.to_string(),
            "terpakai_suspek": "0",
            "terpakai_konfirmasi": "0",
            "antrian": "0",
            "prepare": "0",
            "prepare_plan": "0",
            "covid": 0
        })
    }

    pub async fn add(&self, kind: &str, room: &str, n: Counts) -> Result<(), Error> {
        let mut body = Self::body(room, n);
        body["id_tt"] = kind.into();
        done(
            &self
                .call(http::Method::POST, &["Fasyankes"], Some(&body))
                .await?,
        )
    }

    pub async fn change(&self, id: &str, room: &str, n: Counts) -> Result<(), Error> {
        let mut body = Self::body(room, n);
        body["id_t_tt"] = id.into();
        done(
            &self
                .call(http::Method::PUT, &["Fasyankes"], Some(&body))
                .await?,
        )
    }

    pub async fn remove(&self, id: &str) -> Result<(), Error> {
        let body = json!({ "id_t_tt": id });
        done(
            &self
                .call(http::Method::DELETE, &["Fasyankes"], Some(&body))
                .await?,
        )
    }
}

/// The rows of an answer: SIRS Online puts them under a name of their own.
fn rows(v: &Value) -> &[Value] {
    v.as_array()
        .or_else(|| v.as_object()?.values().find_map(Value::as_array))
        .map_or(&[], Vec::as_slice)
}

/// Whether a change went through. The document shows no answers, so
/// anything with a status that is not 200 counts as a refusal, whether it
/// stands at the top or in the one row of the answer.
fn done(v: &Value) -> Result<(), Error> {
    let said = if v["status"].is_null() {
        rows(v).first().unwrap_or(v)
    } else {
        v
    };
    let status = plain(&said["status"]);
    if status.is_empty() || status == "200" || status == "201" {
        return Ok(());
    }
    Err(Error::Refused(match plain(&said["message"]) {
        m if m.is_empty() => format!("status {status}"),
        m => m,
    }))
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    #[test]
    fn the_key_is_the_md5_of_the_password() {
        assert_eq!(sisrute_key("abc"), "900150983cd24fb0d6963f7d28e17f72");
    }

    #[test]
    fn numbers_stay_one_part_of_the_address() {
        let c = Connection::new(Config {
            base_url: "https://example.test/api/".into(),
            user: "1".into(),
            password: "x".into(),
        })
        .unwrap();
        let url = c.url(&["rujukan", "batal", "12/A"], &[]).unwrap();
        assert_eq!(
            url.as_str(),
            "https://example.test/api/rujukan/batal/12%2FA"
        );
        let url = c
            .url(&["referensi", "faskes"], &[("query", "rs a&b")])
            .unwrap();
        assert_eq!(url.query(), Some("query=rs+a%26b"));
    }

    #[test]
    fn a_refusal_is_found_at_the_top_or_in_the_row() {
        assert!(done(&json!({ "fasyankes": [{ "status": "200", "message": "ok" }] })).is_ok());
        assert!(done(&json!({ "status": 200 })).is_ok());
        let no = done(&json!({ "fasyankes": [{ "status": 500, "message": "Sudah ada" }] }));
        assert!(matches!(no, Err(Error::Refused(m)) if m == "Sudah ada"));
    }
}
