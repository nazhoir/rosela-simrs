// SPDX-License-Identifier: AGPL-3.0-or-later
//! Single sign-on against a small test identity provider, and kiosk device
//! pairing.
#![allow(clippy::unwrap_used)]

mod common;

use axum::Router;
use axum::extract::State;
use axum::routing::{get, post};
use common::*;
use http::StatusCode;
use openidconnect::core::{
    CoreIdToken, CoreIdTokenClaims, CoreJwsSigningAlgorithm, CoreRsaPrivateSigningKey,
};
use openidconnect::{
    Audience, EmptyAdditionalClaims, EndUserEmail, IssuerUrl, JsonWebKeyId, Nonce,
    PrivateSigningKey, StandardClaims, SubjectIdentifier,
};
use rsa::pkcs1::EncodeRsaPrivateKey;
use serde_json::{Value, json};
use sqlx::PgPool;
use std::sync::{Arc, Mutex};

const CLIENT_ID: &str = "rosela-test";

#[derive(Default)]
struct Next {
    nonce: String,
    subject: String,
    email: String,
}

#[derive(Clone)]
struct Provider {
    issuer: String,
    key: Arc<CoreRsaPrivateSigningKey>,
    next: Arc<Mutex<Next>>,
}

async fn discovery(State(p): State<Provider>) -> axum::Json<Value> {
    axum::Json(json!({
        "issuer": p.issuer,
        "authorization_endpoint": format!("{}/authorize", p.issuer),
        "token_endpoint": format!("{}/token", p.issuer),
        "jwks_uri": format!("{}/jwks", p.issuer),
        "response_types_supported": ["code"],
        "subject_types_supported": ["public"],
        "id_token_signing_alg_values_supported": ["RS256"]
    }))
}

async fn jwks(State(p): State<Provider>) -> axum::Json<Value> {
    axum::Json(json!({ "keys": [p.key.as_verification_key()] }))
}

async fn token(State(p): State<Provider>) -> axum::Json<Value> {
    let next = p.next.lock().unwrap();
    let now = chrono::Utc::now();
    let claims = CoreIdTokenClaims::new(
        IssuerUrl::new(p.issuer.clone()).unwrap(),
        vec![Audience::new(CLIENT_ID.into())],
        now + chrono::Duration::minutes(5),
        now,
        StandardClaims::new(SubjectIdentifier::new(next.subject.clone()))
            .set_email(Some(EndUserEmail::new(next.email.clone())))
            .set_email_verified(Some(true)),
        EmptyAdditionalClaims {},
    )
    .set_nonce(Some(Nonce::new(next.nonce.clone())));
    let id_token = CoreIdToken::new(
        claims,
        p.key.as_ref(),
        CoreJwsSigningAlgorithm::RsaSsaPkcs1V15Sha256,
        None,
        None,
    )
    .unwrap();
    axum::Json(
        json!({ "access_token": "test-access", "token_type": "Bearer", "id_token": id_token }),
    )
}

async fn provider() -> Provider {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let issuer = format!("http://{}", listener.local_addr().unwrap());
    let rsa = rsa::RsaPrivateKey::new(&mut rsa::rand_core::OsRng, 2048).unwrap();
    let pem = rsa.to_pkcs1_pem(rsa::pkcs1::LineEnding::LF).unwrap();
    let key =
        CoreRsaPrivateSigningKey::from_pem(&pem, Some(JsonWebKeyId::new("k1".into()))).unwrap();
    let p = Provider {
        issuer,
        key: Arc::new(key),
        next: Arc::default(),
    };
    let app = Router::new()
        .route("/.well-known/openid-configuration", get(discovery))
        .route("/jwks", get(jwks))
        .route("/token", post(token))
        .with_state(p.clone());
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    p
}

/// Plays the provider's part of the browser trip: remembers the nonce of
/// the authorization URL and returns the callback path.
fn approve(p: &Provider, authorization_url: &str, subject: &str, email: &str) -> String {
    let url = url::Url::parse(authorization_url).unwrap();
    let q: std::collections::HashMap<_, _> = url.query_pairs().into_owned().collect();
    assert_eq!(q["client_id"], CLIENT_ID);
    assert_eq!(q["code_challenge_method"], "S256");
    *p.next.lock().unwrap() = Next {
        nonce: q["nonce"].clone(),
        subject: subject.into(),
        email: email.into(),
    };
    format!(
        "/api/v1/auth/oidc/callback?code=test-code&state={}",
        q["state"]
    )
}

fn location(res: &Res) -> String {
    assert_eq!(res.status, StatusCode::SEE_OTHER, "{}", res.body);
    res.headers["location"].to_str().unwrap().to_owned()
}

#[sqlx::test(migrator = "rosela_db::MIGRATOR")]
async fn single_sign_on_works_only_for_a_linked_account(pool: PgPool) {
    let p = provider().await;
    let issuer = p.issuer.clone();
    let (_app, router) = app_with(pool, |c| {
        c.oidc.issuer = Some(issuer);
        c.oidc.client_id = Some(CLIENT_ID.into());
        c.oidc.client_secret = Some("secret".into());
        c.oidc.redirect_url = Some("http://localhost:5173/api/v1/auth/oidc/callback".into());
        c.oidc.label = "Google Workspace".into();
    })
    .await;
    let mut admin = Client::new(router.clone());
    let facility = setup_and_login(&mut admin).await;
    let status = admin.get("/api/v1/auth/oidc").await;
    assert_eq!(
        status.body,
        json!({ "enabled": true, "label": "Google Workspace" })
    );

    // Not linked yet: the provider sign-in is refused, nothing is created.
    let mut browser = Client::new(router.clone());
    let to = location(&browser.get("/api/v1/auth/oidc/start").await);
    let callback = approve(&p, &to, "sub-123", "admin@rs.example");
    let res = browser.get(&callback).await;
    assert_eq!(location(&res), "/login?sso_error=auth.sso_not_linked");
    assert_eq!(
        browser.get("/api/v1/auth/me").await.status,
        StatusCode::UNAUTHORIZED
    );

    // The admin links the provider account while signed in.
    let res = admin.post("/api/v1/auth/oidc/link", json!({})).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    let callback = approve(
        &p,
        res.body["authorization_url"].as_str().unwrap(),
        "sub-123",
        "admin@rs.example",
    );
    assert_eq!(
        location(&admin.get(&callback).await),
        "/settings/security?sso=linked"
    );
    let ids = admin.get("/api/v1/auth/oidc/identities").await;
    assert_eq!(ids.body["items"][0]["email"], "admin@rs.example");

    // Now the provider sign-in opens a session in a fresh browser.
    let mut browser = Client::new(router.clone());
    let to = location(&browser.get("/api/v1/auth/oidc/start").await);
    let callback = approve(&p, &to, "sub-123", "admin@rs.example");
    assert_eq!(location(&browser.get(&callback).await), "/");
    let me = browser.get("/api/v1/auth/me").await;
    assert_eq!(me.status, StatusCode::OK);
    assert_eq!(me.body["username"], "admin");

    // A replayed callback, a wrong state or a missing browser cookie fail.
    assert_eq!(
        location(&browser.get(&callback).await),
        "/login?sso_error=auth.sso_failed"
    );
    let mut other = Client::new(router.clone());
    let to = location(&other.get("/api/v1/auth/oidc/start").await);
    approve(&p, &to, "sub-123", "admin@rs.example");
    let res = other
        .get("/api/v1/auth/oidc/callback?code=test-code&state=forged")
        .await;
    assert_eq!(location(&res), "/login?sso_error=auth.sso_failed");
    let mut stranger = Client::new(router.clone());
    let res = stranger.get(&callback).await;
    assert_eq!(location(&res), "/login?sso_error=auth.sso_failed");

    // The same provider account cannot be linked to a second account.
    let staff = admin
        .get(&format!("/api/v1/facilities/{facility}/roles"))
        .await
        .body["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["code"] == "staff")
        .unwrap()["id"]
        .clone();
    admin
        .post(
            &format!("/api/v1/facilities/{facility}/users"),
            json!({ "username": "sari", "display_name": "Sari", "temporary_password": "sementara-kopi-hangat-77", "role_ids": [staff] }),
        )
        .await;
    let mut sari = Client::new(router.clone());
    sari.login("sari", "sementara-kopi-hangat-77").await;
    // Not before the temporary password is replaced.
    let res = sari.post("/api/v1/auth/oidc/link", json!({})).await;
    assert_eq!(res.body["error"]["code"], "auth.password_change_required");
    let res = sari
        .post(
            "/api/v1/auth/password",
            json!({ "current_password": "sementara-kopi-hangat-77", "new_password": "teh-manis-hangat-pagi-9" }),
        )
        .await;
    assert_eq!(res.status, StatusCode::NO_CONTENT, "{}", res.body);
    let res = sari.post("/api/v1/auth/oidc/link", json!({})).await;
    let callback = approve(
        &p,
        res.body["authorization_url"].as_str().unwrap(),
        "sub-123",
        "admin@rs.example",
    );
    assert_eq!(
        location(&sari.get(&callback).await),
        "/login?sso_error=auth.sso_taken"
    );

    // Unlinking stops provider sign-in.
    assert_eq!(
        admin
            .send("DELETE", "/api/v1/auth/oidc/identities", None, true)
            .await
            .status,
        StatusCode::NO_CONTENT
    );
    let mut browser = Client::new(router.clone());
    let to = location(&browser.get("/api/v1/auth/oidc/start").await);
    let callback = approve(&p, &to, "sub-123", "admin@rs.example");
    assert_eq!(
        location(&browser.get(&callback).await),
        "/login?sso_error=auth.sso_not_linked"
    );
}

#[sqlx::test(migrator = "rosela_db::MIGRATOR")]
async fn single_sign_on_still_asks_for_the_account_s_own_second_factor(pool: PgPool) {
    let p = provider().await;
    let issuer = p.issuer.clone();
    let (_app, router) = app_with(pool, |c| {
        c.oidc.issuer = Some(issuer);
        c.oidc.client_id = Some(CLIENT_ID.into());
        c.oidc.redirect_url = Some("http://localhost:5173/api/v1/auth/oidc/callback".into());
    })
    .await;
    let mut admin = Client::new(router.clone());
    setup_and_login(&mut admin).await;
    // Turn on TOTP, then link the provider account.
    let res = admin.post("/api/v1/auth/mfa/totp/setup", json!({})).await;
    let secret = totp_rs_secret(res.body["secret_base32"].as_str().unwrap());
    let code = || {
        let now = time::OffsetDateTime::now_utc().unix_timestamp() as u64;
        rosela_auth::totp::current_code(&secret, "admin", now).unwrap()
    };
    let res = admin
        .post("/api/v1/auth/mfa/totp/confirm", json!({ "code": code() }))
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    let res = admin.post("/api/v1/auth/oidc/link", json!({})).await;
    let callback = approve(
        &p,
        res.body["authorization_url"].as_str().unwrap(),
        "sub-9",
        "a@rs.example",
    );
    assert_eq!(
        location(&admin.get(&callback).await),
        "/settings/security?sso=linked"
    );

    // The provider sign-in leaves a session waiting for the second factor.
    let mut browser = Client::new(router.clone());
    let to = location(&browser.get("/api/v1/auth/oidc/start").await);
    let callback = approve(&p, &to, "sub-9", "a@rs.example");
    assert_eq!(location(&browser.get(&callback).await), "/login?sso=mfa");
    assert_eq!(
        browser.get("/api/v1/auth/me").await.status,
        StatusCode::UNAUTHORIZED
    );
    let pending = browser.get("/api/v1/auth/mfa/methods").await;
    assert_eq!(pending.status, StatusCode::OK, "{}", pending.body);
    assert!(
        pending.body["mfa_methods"]
            .as_array()
            .unwrap()
            .contains(&json!("totp"))
    );
    // The page keeps this CSRF token for the second-factor request.
    browser.csrf = pending.body["csrf_token"].as_str().map(str::to_owned);
    let res = browser
        .post("/api/v1/auth/mfa/verify", json!({ "code": code() }))
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    browser.take_tokens(&res);
    assert_eq!(
        browser.get("/api/v1/auth/me").await.body["username"],
        "admin"
    );
}

#[sqlx::test(migrator = "rosela_db::MIGRATOR")]
async fn a_kiosk_pairs_once_and_stops_working_when_revoked(pool: PgPool) {
    let (_app, router) = app(pool).await;
    let mut admin = Client::new(router.clone());
    let facility = setup_and_login(&mut admin).await;
    assert_eq!(
        admin.get("/api/v1/auth/oidc").await.body,
        json!({ "enabled": false, "label": null })
    );
    let devices = format!("/api/v1/facilities/{facility}/devices");
    let res = admin
        .post(
            &devices,
            json!({ "name": "APM lobi utama", "kind": "kiosk" }),
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.body);
    assert_eq!(res.body["device"]["status"], "waiting");
    let code = res.body["pairing_code"].as_str().unwrap().to_owned();
    // Times are RFC 3339 text, which the pages can read.
    for time in [&res.body["expires_at"], &res.body["device"]["created_at"]] {
        assert!(time.as_str().is_some_and(|t| t.contains('T')), "{time}");
    }
    let device_id = res.body["device"]["id"].as_str().unwrap().to_owned();

    // The kiosk types the code (any case, with a dash) and gets its token.
    let mut kiosk = Client::new(router.clone());
    let typed = format!("{}-{}", code[..4].to_lowercase(), &code[4..]);
    let res = kiosk
        .send(
            "POST",
            "/api/v1/devices/pair",
            Some(json!({ "pairing_code": typed })),
            false,
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    assert_eq!(res.body["device"]["facility_name"], "Klinik Contoh");
    let token = res.body["device_token"].as_str().unwrap().to_owned();
    let auth = format!("Device {token}");
    let me = kiosk
        .send_with(
            "GET",
            "/api/v1/devices/me",
            None,
            false,
            &[("authorization", &auth)],
        )
        .await;
    assert_eq!(me.status, StatusCode::OK);
    assert_eq!(me.body["name"], "APM lobi utama");

    // The code works once, and a device token is not a person's session.
    let res = kiosk
        .send(
            "POST",
            "/api/v1/devices/pair",
            Some(json!({ "pairing_code": code })),
            false,
        )
        .await;
    assert_eq!(res.body["error"]["code"], "device.pairing_code_invalid");
    let res = kiosk
        .send_with("GET", &devices, None, false, &[("authorization", &auth)])
        .await;
    assert_eq!(res.status, StatusCode::UNAUTHORIZED);
    let list = admin.get(&devices).await;
    assert_eq!(list.body["items"][0]["status"], "paired");

    // Revoked: the token stops working at once.
    let res = admin
        .send("DELETE", &format!("{devices}/{device_id}"), None, true)
        .await;
    assert_eq!(res.status, StatusCode::NO_CONTENT);
    let me = kiosk
        .send_with(
            "GET",
            "/api/v1/devices/me",
            None,
            false,
            &[("authorization", &auth)],
        )
        .await;
    assert_eq!(me.status, StatusCode::UNAUTHORIZED);
    assert_eq!(me.body["error"]["code"], "device.invalid");
}
