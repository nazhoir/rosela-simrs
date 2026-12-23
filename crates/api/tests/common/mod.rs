// SPDX-License-Identifier: AGPL-3.0-or-later
//! Test helpers. Tests need PostgreSQL (`DATABASE_URL`, used by
//! `#[sqlx::test]` to create a fresh database per test) and Redis
//! (`REDIS_URL`, default `redis://127.0.0.1:6379`; keys get a random prefix).
#![allow(dead_code, clippy::unwrap_used)]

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

pub async fn app(pool: PgPool) -> (App, Router) {
    let mut config = Config::default();
    config.security.data_key = rosela_auth::crypto::DataCipher::generate_key();
    config.security.cookie_secure = false;
    config.security.setup_token = Some(SETUP_TOKEN.into());
    config.security.argon2_memory_kib = 1024;
    config.security.argon2_iterations = 1;
    config.redis.url =
        std::env::var("REDIS_URL").unwrap_or_else(|_| "redis://127.0.0.1:6379".into());
    config.redis.key_prefix = format!("test:{}:", uuid::Uuid::now_v7());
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

pub struct Client {
    pub router: Router,
    pub cookie: Option<String>,
    pub csrf: Option<String>,
}

pub struct Res {
    pub status: StatusCode,
    pub body: Value,
    pub set_cookie: Option<String>,
}

impl Client {
    pub fn new(router: Router) -> Self {
        Self {
            router,
            cookie: None,
            csrf: None,
        }
    }

    pub async fn send(&mut self, method: &str, path: &str, body: Option<Value>, csrf: bool) -> Res {
        let mut req = Request::builder().method(method).uri(path);
        if let Some(c) = &self.cookie {
            req = req.header(header::COOKIE, c);
        }
        if csrf && let Some(t) = &self.csrf {
            req = req.header("x-csrf-token", t);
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
        let set_cookie = res
            .headers()
            .get(header::SET_COOKIE)
            .map(|v| v.to_str().unwrap().split(';').next().unwrap().to_owned());
        let bytes = res.into_body().collect().await.unwrap().to_bytes();
        let body = if bytes.is_empty() {
            Value::Null
        } else {
            serde_json::from_slice(&bytes).unwrap()
        };
        Res {
            status,
            body,
            set_cookie,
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
        if res.status == StatusCode::OK {
            self.cookie = res.set_cookie.clone();
            self.csrf = res.body["csrf_token"].as_str().map(str::to_owned);
        }
        res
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
