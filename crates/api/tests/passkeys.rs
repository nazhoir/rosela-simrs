// SPDX-License-Identifier: AGPL-3.0-or-later
//! Passkeys as the second factor, with a software authenticator standing in
//! for the browser and the security key.
#![allow(clippy::unwrap_used)]

mod common;

use common::*;
use http::StatusCode;
use serde_json::{Value, json};
use sqlx::PgPool;
use webauthn_authenticator_rs::WebauthnAuthenticator;
use webauthn_authenticator_rs::softpasskey::SoftPasskey;

fn origin() -> url::Url {
    url::Url::parse(PASSKEY_ORIGIN).unwrap()
}

/// Asks the authenticator to create a credential for the server's options.
fn create(authenticator: &mut WebauthnAuthenticator<SoftPasskey>, options: &Value) -> Value {
    let options = serde_json::from_value(options.clone()).unwrap();
    serde_json::to_value(authenticator.do_registration(origin(), options).unwrap()).unwrap()
}

/// Asks the authenticator to sign the server's challenge.
fn sign(authenticator: &mut WebauthnAuthenticator<SoftPasskey>, options: &Value) -> Value {
    let options = serde_json::from_value(options.clone()).unwrap();
    serde_json::to_value(authenticator.do_authentication(origin(), options).unwrap()).unwrap()
}

#[sqlx::test(migrator = "rosela_db::MIGRATOR")]
async fn a_passkey_turns_mfa_on_and_signs_in(pool: PgPool) {
    let (_app, router) = app(pool).await;
    let mut web = Client::new(router.clone());
    setup_and_login(&mut web).await;
    let mut other = Client::new(router.clone());
    other.login("admin", ADMIN_PASSWORD).await;
    let me = web.get("/api/v1/auth/me").await;
    assert_eq!(me.body["passkeys_available"], true);
    assert_eq!(me.body["mfa_enabled"], false);

    let mut key = WebauthnAuthenticator::new(SoftPasskey::new(true));
    let res = web
        .post("/api/v1/auth/passkeys/register/start", json!({}))
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    assert_eq!(res.body["options"]["publicKey"]["rp"]["id"], "localhost");
    let credential = create(&mut key, &res.body["options"]);
    let res = web
        .post(
            "/api/v1/auth/passkeys/register/finish",
            json!({ "name": "Laptop poli", "credential": credential }),
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.body);
    assert_eq!(res.body["passkey"]["name"], "Laptop poli");
    assert_eq!(res.body["recovery_codes"].as_array().unwrap().len(), 10);
    // The session that added the passkey stays; every other one ends.
    let me = web.get("/api/v1/auth/me").await;
    assert_eq!(me.body["mfa_enabled"], true);
    assert_eq!(me.body["totp_enabled"], false);
    assert_eq!(
        other.get("/api/v1/auth/me").await.status,
        StatusCode::UNAUTHORIZED
    );
    // A finished ceremony cannot be finished twice.
    let res = web
        .post(
            "/api/v1/auth/passkeys/register/finish",
            json!({ "name": "Lagi", "credential": credential }),
        )
        .await;
    assert_eq!(res.body["error"]["code"], "auth.passkey_ceremony_expired");

    let mut c = Client::new(router.clone());
    let res = c.login("admin", ADMIN_PASSWORD).await;
    assert_eq!(res.body["status"], "mfa_required");
    assert_eq!(res.body["mfa_methods"], json!(["passkey", "recovery_code"]));
    let res = c.post("/api/v1/auth/mfa/passkey/start", json!({})).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    let assertion = sign(&mut key, &res.body["options"]);
    let res = c
        .post(
            "/api/v1/auth/mfa/passkey/finish",
            json!({ "credential": assertion }),
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    c.take_tokens(&res);
    assert_eq!(c.get("/api/v1/auth/me").await.status, StatusCode::OK);

    // Replaying the same signature in a new sign-in is refused.
    let mut replay = Client::new(router.clone());
    replay.login("admin", ADMIN_PASSWORD).await;
    replay
        .post("/api/v1/auth/mfa/passkey/start", json!({}))
        .await;
    let res = replay
        .post(
            "/api/v1/auth/mfa/passkey/finish",
            json!({ "credential": assertion }),
        )
        .await;
    assert_eq!(res.status, StatusCode::UNAUTHORIZED);
    assert_eq!(res.body["error"]["code"], "auth.mfa_invalid");

    let list = web.get("/api/v1/auth/passkeys").await;
    let items = list.body["items"].as_array().unwrap();
    assert_eq!(items.len(), 1);
    assert!(!items[0]["last_used_at"].is_null());
    // The only second factor cannot be removed.
    let id = items[0]["id"].as_str().unwrap();
    let res = web
        .send("DELETE", &format!("/api/v1/auth/passkeys/{id}"), None, true)
        .await;
    assert_eq!(res.status, StatusCode::CONFLICT);
    assert_eq!(res.body["error"]["code"], "auth.passkey_last_factor");
}

#[sqlx::test(migrator = "rosela_db::MIGRATOR")]
async fn an_unconfirmed_totp_secret_is_not_a_second_factor(pool: PgPool) {
    let (_app, router) = app(pool).await;
    let mut web = Client::new(router.clone());
    setup_and_login(&mut web).await;
    let mut key = WebauthnAuthenticator::new(SoftPasskey::new(true));
    let res = web
        .post("/api/v1/auth/passkeys/register/start", json!({}))
        .await;
    let credential = create(&mut key, &res.body["options"]);
    web.post(
        "/api/v1/auth/passkeys/register/finish",
        json!({ "name": "Kunci", "credential": credential }),
    )
    .await;

    // Start TOTP set-up but never confirm it.
    let res = web.post("/api/v1/auth/mfa/totp/setup", json!({})).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    let secret = totp_rs_secret(res.body["secret_base32"].as_str().unwrap());
    let now = time::OffsetDateTime::now_utc().unix_timestamp() as u64;
    let code = rosela_auth::totp::current_code(&secret, "admin", now).unwrap();

    let mut c = Client::new(router);
    c.login("admin", ADMIN_PASSWORD).await;
    let res = c
        .post("/api/v1/auth/mfa/verify", json!({ "code": code }))
        .await;
    assert_eq!(res.status, StatusCode::UNAUTHORIZED);

    // Once confirmed, TOTP works as the fallback and the saved recovery
    // codes stay as they were.
    let res = web
        .post("/api/v1/auth/mfa/totp/confirm", json!({ "code": code }))
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    assert_eq!(res.body["codes"], json!([]));
    assert_eq!(web.get("/api/v1/auth/me").await.body["totp_enabled"], true);
}

#[sqlx::test(migrator = "rosela_db::MIGRATOR")]
async fn passkeys_are_off_until_configured(pool: PgPool) {
    let (_app, router) = app_with(pool, |c| {
        c.passkey.rp_id = None;
        c.passkey.origin = None;
    })
    .await;
    let mut web = Client::new(router);
    setup_and_login(&mut web).await;
    assert_eq!(
        web.get("/api/v1/auth/me").await.body["passkeys_available"],
        false
    );
    let res = web
        .post("/api/v1/auth/passkeys/register/start", json!({}))
        .await;
    assert_eq!(res.status, StatusCode::CONFLICT);
    assert_eq!(res.body["error"]["code"], "auth.passkey_unavailable");
}
