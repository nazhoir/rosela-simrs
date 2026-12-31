// SPDX-License-Identifier: AGPL-3.0-or-later
//! Test helpers. Tests need PostgreSQL (`DATABASE_URL`, used by
//! `#[sqlx::test]` to create a fresh database per test) and Redis
//! (`REDIS_URL`, default `redis://127.0.0.1:6379`; keys get a random prefix).
//! On a new PostgreSQL server, migrate `DATABASE_URL` once before the tests
//! (`just test` does): the migrations create cluster-wide roles, and the
//! tests' parallel migrations would race on them.
#![allow(dead_code, clippy::unwrap_used)]

pub mod bpjs_gateway;
pub mod satusehat_mock;

use axum::Router;
use axum::body::Body;
use http::{Request, Response, StatusCode, header};
use http_body_util::BodyExt;
use rosela_app::{App, Config};
use serde_json::{Value, json};
use sqlx::PgPool;
use tower::ServiceExt;

pub const SETUP_TOKEN: &str = "test-setup-token";
pub const ADMIN_PASSWORD: &str = "kuda-baterai-staples-benar";

/// Origin that the passkey tests' software authenticator reports.
pub const PASSKEY_ORIGIN: &str = "http://localhost:5173";

pub async fn app(pool: PgPool) -> (App, Router) {
    app_with(pool, |_| {}).await
}

pub async fn app_with(pool: PgPool, adjust: impl FnOnce(&mut Config)) -> (App, Router) {
    let mut config = Config::default();
    config.passkey.rp_id = Some("localhost".into());
    config.passkey.origin = Some(PASSKEY_ORIGIN.into());
    config.security.data_key = rosela_auth::crypto::DataCipher::generate_key();
    config.security.cookie_secure = false;
    config.security.setup_token = Some(SETUP_TOKEN.into());
    config.security.argon2_memory_kib = 1024;
    config.security.argon2_iterations = 1;
    config.redis.url =
        std::env::var("REDIS_URL").unwrap_or_else(|_| "redis://127.0.0.1:6379".into());
    config.redis.key_prefix = format!("test:{}:", uuid::Uuid::now_v7());
    adjust(&mut config);
    let client = redis::Client::open(config.redis.url.as_str()).unwrap();
    let redis = redis::aio::ConnectionManager::new(client)
        .await
        .expect("Redis must be running for API tests");
    let app = App::new(config, runtime_pool(&pool).await, redis).unwrap();
    let router = rosela_api::router(app.clone());
    (app, router)
}

/// The test database is created by a superuser, who bypasses row level
/// security. The app under test runs as `rosela_runtime` instead, exactly
/// like the runtime login role in production.
pub async fn runtime_pool(pool: &PgPool) -> PgPool {
    let options = (*pool.connect_options()).clone();
    sqlx::postgres::PgPoolOptions::new()
        .max_connections(5)
        .after_connect(|conn, _| {
            Box::pin(async move {
                sqlx::query("SET ROLE rosela_runtime").execute(conn).await?;
                Ok(())
            })
        })
        .connect_with(options)
        .await
        .unwrap()
}

/// A browser-like client with a cookie jar, or a native client with a
/// bearer token (`native`).
pub struct Client {
    pub router: Router,
    pub cookies: std::collections::BTreeMap<String, String>,
    pub csrf: Option<String>,
    pub native: bool,
    pub bearer: Option<String>,
    pub refresh: Option<String>,
    pub device: Option<String>,
    pub user_agent: &'static str,
}

pub struct Res {
    pub status: StatusCode,
    pub body: Value,
    pub headers: http::HeaderMap,
}

impl Client {
    pub fn new(router: Router) -> Self {
        Self {
            router,
            cookies: Default::default(),
            csrf: None,
            native: false,
            bearer: None,
            refresh: None,
            device: None,
            user_agent: "Mozilla/5.0 (test browser)",
        }
    }

    pub fn native(router: Router) -> Self {
        Self {
            native: true,
            user_agent: "Rosela mobile (test)",
            ..Self::new(router)
        }
    }

    pub async fn send(&mut self, method: &str, path: &str, body: Option<Value>, csrf: bool) -> Res {
        self.send_with(method, path, body, csrf, &[]).await
    }

    /// The request headers this client would send (cookies, bearer, CSRF).
    pub fn request(&self, method: &str, path: &str, csrf: bool) -> http::request::Builder {
        let mut req = Request::builder()
            .method(method)
            .uri(path)
            .header(header::USER_AGENT, self.user_agent);
        if !self.cookies.is_empty() {
            let jar: Vec<String> = self
                .cookies
                .iter()
                .map(|(k, v)| format!("{k}={v}"))
                .collect();
            req = req.header(header::COOKIE, jar.join("; "));
        }
        if self.native {
            req = req.header("x-rosela-client", "native");
            if let Some(d) = &self.device {
                req = req.header("x-rosela-device", d);
            }
            if let Some(t) = &self.bearer {
                req = req.header(header::AUTHORIZATION, format!("Bearer {t}"));
            }
        }
        if csrf && let Some(t) = &self.csrf {
            req = req.header("x-csrf-token", t);
        }
        req
    }

    pub async fn send_with(
        &mut self,
        method: &str,
        path: &str,
        body: Option<Value>,
        csrf: bool,
        headers: &[(&str, &str)],
    ) -> Res {
        let mut req = self.request(method, path, csrf);
        for (k, v) in headers {
            req = req.header(*k, *v);
        }
        let req = match body {
            Some(b) => req
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(b.to_string())),
            None => req.body(Body::empty()),
        }
        .unwrap();
        let res: Response<Body> = self.router.clone().oneshot(req).await.unwrap();
        let status = res.status();
        let headers = res.headers().clone();
        for v in headers.get_all(header::SET_COOKIE) {
            let v = v.to_str().unwrap();
            let (name, value) = v.split(';').next().unwrap().split_once('=').unwrap();
            if v.contains("Max-Age=0") || value.is_empty() {
                self.cookies.remove(name);
            } else {
                self.cookies.insert(name.to_owned(), value.to_owned());
            }
        }
        let bytes = res.into_body().collect().await.unwrap().to_bytes();
        let body = if bytes.is_empty() {
            Value::Null
        } else {
            serde_json::from_slice(&bytes).unwrap()
        };
        Res {
            status,
            body,
            headers,
        }
    }

    pub async fn get(&mut self, path: &str) -> Res {
        self.send("GET", path, None, false).await
    }

    pub async fn post(&mut self, path: &str, body: Value) -> Res {
        self.send("POST", path, Some(body), true).await
    }

    pub async fn login(&mut self, username: &str, password: &str) -> Res {
        let res = self
            .send(
                "POST",
                "/api/v1/auth/login",
                Some(json!({ "username": username, "password": password })),
                false,
            )
            .await;
        self.take_tokens(&res);
        res
    }

    /// Keeps what a login, second factor or refresh response handed out.
    pub fn take_tokens(&mut self, res: &Res) {
        if res.status != StatusCode::OK {
            return;
        }
        self.csrf = res.body["csrf_token"].as_str().map(str::to_owned);
        if let Some(t) = res.body["access_token"].as_str() {
            self.bearer = Some(t.to_owned());
        }
        if let Some(t) = res.body["refresh_token"].as_str() {
            self.refresh = Some(t.to_owned());
        }
        if let Some(d) = res.body["device_id"].as_str() {
            self.device = Some(d.to_owned());
        }
    }
}

pub fn setup_body(token: &str) -> Value {
    json!({
        "setup_token": token,
        "facility": { "code": "KLINIK-1", "name": "Klinik Contoh", "kind": "clinic",
                      "regency": "Kabupaten Contoh", "province": "Jawa Tengah" },
        "admin": { "username": "Admin", "display_name": "Admin Klinik", "password": ADMIN_PASSWORD },
        "telemetry": { "update_check": false, "register_facility": false,
                       "public_listing": false, "basic_stats": false }
    })
}

/// Runs setup and signs in as the admin. Returns the first facility ID.
pub async fn setup_and_login(client: &mut Client) -> String {
    let res = client
        .send(
            "POST",
            "/api/v1/setup",
            Some(setup_body(SETUP_TOKEN)),
            false,
        )
        .await;
    assert_eq!(res.status, StatusCode::NO_CONTENT, "{}", res.body);
    let res = client.login("admin", ADMIN_PASSWORD).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    let me = client.get("/api/v1/auth/me").await;
    me.body["facilities"][0]["facility"]["id"]
        .as_str()
        .unwrap()
        .to_owned()
}

/// Decodes the base32 TOTP secret shown during set-up.
pub fn totp_rs_secret(b32: &str) -> Vec<u8> {
    // RFC 4648 base32 without padding.
    const ALPHABET: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";
    let mut bits = 0u64;
    let mut n = 0;
    let mut out = Vec::new();
    for ch in b32.bytes().filter(|b| *b != b'=') {
        let v = ALPHABET.iter().position(|a| *a == ch).unwrap() as u64;
        bits = (bits << 5) | v;
        n += 5;
        if n >= 8 {
            n -= 8;
            out.push((bits >> n) as u8);
            bits &= (1 << n) - 1;
        }
    }
    out
}

/// Creates an account holding one system role in the facility, signs it in
/// and replaces the temporary password, so it can work right away.
pub async fn user_with_role(
    admin: &mut Client,
    facility: &str,
    username: &str,
    role_code: &str,
) -> Client {
    const TEMP: &str = "sementara-kopi-hangat-77";
    const NEW: &str = "baru-teh-manis-hangat-99";
    let res = admin
        .get(&format!("/api/v1/facilities/{facility}/roles"))
        .await;
    let role = res.body["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["code"] == role_code)
        .unwrap_or_else(|| panic!("role {role_code} missing"))["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let res = admin
        .post(
            &format!("/api/v1/facilities/{facility}/users"),
            json!({ "username": username, "display_name": username,
                    "temporary_password": TEMP, "role_ids": [role] }),
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.body);
    let mut c = Client::new(admin.router.clone());
    assert_eq!(c.login(username, TEMP).await.status, StatusCode::OK);
    let res = c
        .post(
            "/api/v1/auth/password",
            json!({ "current_password": TEMP, "new_password": NEW }),
        )
        .await;
    assert_eq!(res.status, StatusCode::NO_CONTENT, "{}", res.body);
    c
}

// ----- outpatient fixtures (all data made up) ---------------------------------

/// Today's ISO weekday in the facility's time zone (Asia/Jakarta).
pub async fn weekday(pool: &PgPool) -> i16 {
    sqlx::query_scalar::<_, i16>(
        "SELECT extract(isodow FROM now() AT TIME ZONE 'Asia/Jakarta')::smallint",
    )
    .fetch_one(pool)
    .await
    .unwrap()
}

/// An outpatient unit, a doctor and today's schedule with a quota.
pub async fn clinic(
    c: &mut Client,
    pool: &PgPool,
    f: &str,
    quota: i32,
) -> (String, String, String) {
    let res = c
        .post(
            &format!("/api/v1/facilities/{f}/units"),
            json!({ "code": "POLI-PD", "name": "Poli Penyakit Dalam", "kind": "outpatient", "queue_prefix": "pd" }),
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.body);
    assert_eq!(res.body["queue_prefix"], "PD");
    let unit = res.body["id"].as_str().unwrap().to_owned();
    let res = c
        .post(
            &format!("/api/v1/facilities/{f}/employees"),
            json!({ "employee_number": "D-001", "full_name": "dr. Contoh Dokter, Sp.PD",
                    "profession": "Dokter spesialis penyakit dalam", "practitioner_kind": "specialist" }),
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.body);
    let doctor = res.body["id"].as_str().unwrap().to_owned();
    let res = c
        .post(
            &format!("/api/v1/facilities/{f}/schedules"),
            json!({ "unit_id": unit, "employee_id": doctor, "weekday": weekday(pool).await,
                    "starts_at": "08:00", "ends_at": "12:00", "quota": quota }),
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.body);
    (unit, doctor, res.body["id"].as_str().unwrap().to_owned())
}

pub fn patient_body(nik: &str, name: &str) -> Value {
    json!({
        "nik": nik, "full_name": name, "birth_place": "Kota Contoh", "birth_date": "1972-03-14",
        "sex": "female", "religion": "islam", "occupation": "Wiraswasta", "education": "senior_high",
        "marital_status": "married", "phone": "0812-0000-0001", "address": "Jl. Contoh No. 1",
        "regency": "Kabupaten Contoh", "province": "Jawa Tengah"
    })
}

/// Pairs a new device of a kind and returns its `Authorization` header value.
pub async fn paired_device(admin: &mut Client, facility: &str, kind: &str) -> String {
    paired_device_with(
        admin,
        facility,
        json!({ "name": format!("Perangkat {kind}"), "kind": kind }),
    )
    .await
}

/// Pairs a new device made from `body` (name, kind, mode, unit_ids).
pub async fn paired_device_with(admin: &mut Client, facility: &str, body: Value) -> String {
    let res = admin
        .post(&format!("/api/v1/facilities/{facility}/devices"), body)
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.body);
    let code = res.body["pairing_code"].as_str().unwrap().to_owned();
    let mut d = Client::new(admin.router.clone());
    let res = d
        .send(
            "POST",
            "/api/v1/devices/pair",
            Some(json!({ "pairing_code": code })),
            false,
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    format!("Device {}", res.body["device_token"].as_str().unwrap())
}

/// A few ICD-10 and ICD-9-CM codes as the active versions (the real code
/// sets are imported by each installation).
pub async fn seed_codes(pool: &PgPool) {
    for (system, table, rows) in [
        (
            "icd10",
            "terminology.icd10",
            vec![
                ("I10", "Essential (primary) hypertension"),
                ("E11.9", "Type 2 diabetes mellitus without complications"),
                ("J06.9", "Acute upper respiratory infection, unspecified"),
            ],
        ),
        (
            "icd9cm",
            "terminology.icd9cm",
            vec![
                ("89.0", "Diagnostic interview, consultation and evaluation"),
                ("96.04", "Insertion of endotracheal tube"),
            ],
        ),
    ] {
        for (code, display) in rows {
            sqlx::query(&format!(
                "INSERT INTO {table} (version, code, display) VALUES ('test', $1, $2)"
            ))
            .bind(code)
            .bind(display)
            .execute(pool)
            .await
            .unwrap();
        }
        sqlx::query("INSERT INTO terminology.active_version (system, version) VALUES ($1, 'test')")
            .bind(system)
            .execute(pool)
            .await
            .unwrap();
    }
}

/// The `id` of a created resource.
pub fn id(res: &Res) -> String {
    res.body["id"].as_str().unwrap().to_owned()
}

/// Posts, expects success and returns the answer.
pub async fn post_ok(c: &mut Client, url: &str, body: Value) -> Value {
    let res = c.post(url, body).await;
    assert!(res.status.is_success(), "{url}: {}", res.body);
    res.body
}

/// Creates a tariff and returns its id.
pub async fn tariff(c: &mut Client, f: &str, code: &str, name: &str, amount: &str) -> String {
    let res = c
        .post(
            &format!("/api/v1/facilities/{f}/tariffs"),
            json!({ "code": code, "name": name, "amount": amount }),
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.body);
    id(&res)
}

/// Serves a mock of another system on a free local port; returns its URL.
pub async fn serve(router: Router) -> String {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    format!("http://{addr}")
}
