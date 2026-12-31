// SPDX-License-Identifier: Apache-2.0
//! Client of Mandiri Inhealth: members, guarantee letters (SJP) and the
//! lists they need. Every request is a POST whose body carries the token
//! and the facility's code; an answer says `ERRORCODE` `00` when it worked.

use serde_json::{Value, json};

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("Inhealth configuration: {0}")]
    Config(String),
    #[error("Inhealth unreachable: {0}")]
    Network(String),
    #[error("Inhealth answered HTTP {status}")]
    Status { status: u16 },
    /// Inhealth said no, in its own words.
    #[error("Inhealth refused ({code}): {message}")]
    Refused { code: String, message: String },
    #[error("Inhealth answer not understood: {0}")]
    Decode(String),
}

/// HTTPS, except a loopback address for tests and local mock servers.
pub fn check_url(value: &str) -> Result<url::Url, Error> {
    crate::https_url(value).map_err(Error::Config)
}

#[derive(Clone)]
pub struct Config {
    pub base_url: String,
    pub token: String,
    pub provider: String,
}

impl std::fmt::Debug for Config {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Config")
            .field("base_url", &self.base_url)
            .field("provider", &self.provider)
            .finish_non_exhaustive()
    }
}

/// An entry of a list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub code: String,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Member {
    pub card_number: String,
    pub name: String,
    pub birth_date: Option<String>,
    pub product: Option<String>,
    pub class_code: Option<String>,
    pub class_name: Option<String>,
    pub company: Option<String>,
    /// The primary care facility of the member.
    pub provider_code: Option<String>,
    pub provider_name: Option<String>,
    pub bpjs_card: Option<String>,
}

/// What a letter says; the same for a new one and a changed one.
#[derive(Debug, Clone)]
pub struct Letter<'a> {
    /// Kind of care, `1` to `4`.
    pub care: &'a str,
    pub served_on: &'a str,
    pub card_number: &'a str,
    pub medical_record: &'a str,
    pub referral_number: &'a str,
    pub referral_provider: &'a str,
    pub referred_on: &'a str,
    pub diagnosis: &'a str,
    pub second_diagnosis: &'a str,
    pub polyclinic: &'a str,
    pub note: &'a str,
    /// `0` none, `1` at work, `2` in traffic.
    pub accident: &'a str,
    pub class: &'a str,
    pub room_service: &'a str,
    pub user: &'a str,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Issued {
    pub number: String,
    pub member_name: Option<String>,
    pub plan: Option<String>,
    pub company: Option<String>,
}

fn text(v: &Value) -> Option<String> {
    match v {
        Value::String(s) if !s.trim().is_empty() => Some(s.trim().to_owned()),
        Value::Number(n) => Some(n.to_string()),
        _ => None,
    }
}

#[derive(Debug)]
pub struct Client {
    http: reqwest::Client,
    base: url::Url,
    config: Config,
}

impl Client {
    pub fn new(config: Config) -> Result<Self, Error> {
        if config.token.is_empty() || config.provider.trim().is_empty() {
            return Err(Error::Config("token and provider code are required".into()));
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

    async fn call(&self, action: &str, mut body: Value) -> Result<Value, Error> {
        let mut url = self.base.clone();
        url.path_segments_mut()
            .map_err(|()| Error::Config("URL cannot hold a path".into()))?
            .pop_if_empty()
            .extend(["api", action]);
        body["token"] = self.config.token.as_str().into();
        body["kodeprovider"] = self.config.provider.trim().into();
        let res = self
            .http
            .post(url)
            .header("Content-Type", "application/json")
            .body(body.to_string())
            .send()
            .await
            .map_err(|e| Error::Network(e.without_url().to_string()))?;
        let status = res.status().as_u16();
        if !(200..300).contains(&status) {
            return Err(Error::Status { status });
        }
        let v: Value = res
            .json()
            .await
            .map_err(|_| Error::Decode("answer is not JSON".into()))?;
        // Lists come bare, everything else with a code.
        match text(&v["ERRORCODE"]) {
            Some(code) if code != "00" => Err(Error::Refused {
                message: text(&v["ERRORDESC"]).unwrap_or_default(),
                code,
            }),
            _ => Ok(v),
        }
    }

    async fn list(
        &self,
        action: &str,
        words: &str,
        code: &str,
        name: &str,
    ) -> Result<Vec<Entry>, Error> {
        let v = self.call(action, json!({ "keyword": words })).await?;
        Ok(v.as_array()
            .into_iter()
            .flatten()
            // A polyclinic that is closed says so.
            .filter(|e| !text(&e["STATUS"]).is_some_and(|s| s.eq_ignore_ascii_case("false")))
            .filter_map(|e| {
                Some(Entry {
                    code: text(&e[code])?,
                    name: text(&e[name]).unwrap_or_default(),
                })
            })
            .collect())
    }

    pub async fn polyclinics(&self, words: &str) -> Result<Vec<Entry>, Error> {
        self.list("Poli", words, "KDPOLI", "NMPOLI").await
    }

    /// Facilities that can refer.
    pub async fn providers(&self, words: &str) -> Result<Vec<Entry>, Error> {
        self.list("ProviderRujukan", words, "KDPROVIDER", "NMPROVIDER")
            .await
    }

    pub async fn member(
        &self,
        card: &str,
        day: &str,
        care: &str,
        polyclinic: &str,
    ) -> Result<Member, Error> {
        let v = self
            .call(
                "EligibilitasPeserta",
                json!({ "nokainhealth": card, "tglpelayanan": day, "jenispelayanan": care,
                        "poli": polyclinic }),
            )
            .await?;
        Ok(Member {
            card_number: text(&v["NOKAPST"])
                .ok_or_else(|| Error::Decode("member without a card".into()))?,
            name: text(&v["NMPST"]).unwrap_or_default(),
            birth_date: text(&v["TGLLAHIR"]).map(|d| d.chars().take(10).collect()),
            product: text(&v["NAMAPRODUK"]),
            class_code: text(&v["KODEKELASRAWAT"]),
            class_name: text(&v["NAMAKELASRAWAT"]),
            company: text(&v["NAMABADANUSAHA"]),
            provider_code: text(&v["KODEPROVIDER"]),
            provider_name: text(&v["NAMAPROVIDER"]),
            bpjs_card: text(&v["NOKAPSTBPJS"]),
        })
    }

    fn body(l: &Letter<'_>) -> Value {
        json!({
            "nomormedicalreport": l.medical_record,
            "nomorasalrujukan": l.referral_number,
            "kodeproviderasalrujukan": l.referral_provider,
            "tanggalasalrujukan": l.referred_on,
            "kodediagnosautama": l.diagnosis,
            "kodediagnosatambahan": l.second_diagnosis,
            "poli": l.polyclinic,
            "username": l.user,
            "informasitambahan": l.note,
            "kecelakaankerja": l.accident,
        })
    }

    pub async fn issue(&self, l: &Letter<'_>) -> Result<Issued, Error> {
        let mut body = Self::body(l);
        body["tanggalpelayanan"] = l.served_on.into();
        body["jenispelayanan"] = l.care.into();
        body["nokainhealth"] = l.card_number.into();
        body["kelasrawat"] = l.class.into();
        body["kodejenpelruangrawat"] = l.room_service.into();
        let v = self.call("SimpanSJP", body).await?;
        Ok(Issued {
            number: text(&v["NOSJP"])
                .ok_or_else(|| Error::Decode("letter without a number".into()))?,
            member_name: text(&v["NAMAPESERTA"]),
            plan: text(&v["PLANDESC"]),
            company: text(&v["NMBU"]),
        })
    }

    /// Changes a letter; the member, the day and the class stay.
    pub async fn change(&self, number: &str, l: &Letter<'_>) -> Result<(), Error> {
        let mut body = Self::body(l);
        body["nosjp"] = number.into();
        self.call("UpdateSJP", body).await.map(|_| ())
    }

    pub async fn delete(&self, number: &str, reason: &str, user: &str) -> Result<(), Error> {
        self.call(
            "HapusSJP",
            json!({ "nosjp": number, "alasanhapus": reason, "username": user }),
        )
        .await
        .map(|_| ())
    }
}
