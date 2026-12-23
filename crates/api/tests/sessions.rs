// SPDX-License-Identifier: AGPL-3.0-or-later
//! Native access and refresh tokens, the session list, new-device notices
//! and the progressive account lock.
#![allow(clippy::unwrap_used)]

mod common;

use common::*;
use http::StatusCode;
use serde_json::{Value, json};
use sqlx::PgPool;

async fn notifications(c: &mut Client) -> Vec<Value> {
    let res = c.get("/api/v1/auth/notifications").await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    res.body["items"].as_array().unwrap().clone()
}

fn kinds(items: &[Value]) -> Vec<&str> {
    items.iter().map(|n| n["kind"].as_str().unwrap()).collect()
}

#[sqlx::test(migrator = "rosela_db::MIGRATOR")]
async fn native_tokens_rotate_and_a_reused_refresh_token_ends_the_session(pool: PgPool) {
    let (_app, router) = app(pool).await;
    let mut web = Client::new(router.clone());
    setup_and_login(&mut web).await;

    let mut phone = Client::native(router.clone());
    let res = phone.login("admin", ADMIN_PASSWORD).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    assert_eq!(res.body["expires_in"], 900);
    assert!(
        res.headers.get("set-cookie").is_none(),
        "native clients get no cookie"
    );
    let device = phone
        .device
        .clone()
        .expect("a device ID for the app to keep");
    assert_eq!(phone.get("/api/v1/auth/me").await.status, StatusCode::OK);

    let first_access = phone.bearer.clone().unwrap();
    let first_refresh = phone.refresh.clone().unwrap();
    let res = phone
        .send(
            "POST",
            "/api/v1/auth/refresh",
            Some(json!({ "refresh_token": first_refresh })),
            false,
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    phone.take_tokens(&res);
    assert_ne!(phone.bearer.as_deref(), Some(first_access.as_str()));
    assert_eq!(phone.get("/api/v1/auth/me").await.status, StatusCode::OK);

    // The previous access token stopped working with the refresh.
    let mut old = Client::native(router.clone());
    old.bearer = Some(first_access);
    assert_eq!(
        old.get("/api/v1/auth/me").await.status,
        StatusCode::UNAUTHORIZED
    );

    // The response of a refresh can be lost: the same refresh token works
    // once more right after it was retired.
    let res = phone
        .send(
            "POST",
            "/api/v1/auth/refresh",
            Some(json!({ "refresh_token": first_refresh })),
            false,
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    phone.take_tokens(&res);
    assert_eq!(phone.get("/api/v1/auth/me").await.status, StatusCode::OK);

    // A copy of a refresh token from two rotations ago signs the device out.
    let res = old
        .send(
            "POST",
            "/api/v1/auth/refresh",
            Some(json!({ "refresh_token": first_refresh })),
            false,
        )
        .await;
    assert_eq!(res.status, StatusCode::UNAUTHORIZED);
    assert_eq!(
        phone.get("/api/v1/auth/me").await.status,
        StatusCode::UNAUTHORIZED
    );
    let res = phone
        .send(
            "POST",
            "/api/v1/auth/refresh",
            Some(json!({ "refresh_token": phone.refresh.clone().unwrap() })),
            false,
        )
        .await;
    assert_eq!(res.status, StatusCode::UNAUTHORIZED);
    assert!(kinds(&notifications(&mut web).await).contains(&"refresh_token_reused"));

    // The same app signing in again keeps its device ID.
    let res = phone.login("admin", ADMIN_PASSWORD).await;
    assert_eq!(res.status, StatusCode::OK);
    assert!(res.body["device_id"].is_null());
    assert_eq!(phone.device.as_deref(), Some(device.as_str()));
}

#[sqlx::test(migrator = "rosela_db::MIGRATOR")]
async fn sessions_can_be_listed_and_signed_out(pool: PgPool) {
    let (_app, router) = app(pool).await;
    let mut a = Client::new(router.clone());
    setup_and_login(&mut a).await;
    let mut b = Client::new(router.clone());
    b.user_agent = "Mozilla/5.0 (second browser)";
    b.login("admin", ADMIN_PASSWORD).await;
    let mut phone = Client::native(router.clone());
    phone.login("admin", ADMIN_PASSWORD).await;

    let res = a.get("/api/v1/auth/sessions").await;
    let items = res.body["items"].as_array().unwrap();
    assert_eq!(items.len(), 3, "{}", res.body);
    assert_eq!(items.iter().filter(|s| s["current"] == true).count(), 1);
    let b_session = items
        .iter()
        .find(|s| s["user_agent"] == "Mozilla/5.0 (second browser)")
        .unwrap()["id"]
        .as_str()
        .unwrap()
        .to_owned();
    assert!(items.iter().any(|s| s["kind"] == "native"));

    let res = a
        .send(
            "DELETE",
            &format!("/api/v1/auth/sessions/{b_session}"),
            None,
            true,
        )
        .await;
    assert_eq!(res.status, StatusCode::NO_CONTENT);
    assert_eq!(
        b.get("/api/v1/auth/me").await.status,
        StatusCode::UNAUTHORIZED
    );
    let res = a
        .send(
            "DELETE",
            &format!("/api/v1/auth/sessions/{b_session}"),
            None,
            true,
        )
        .await;
    assert_eq!(res.status, StatusCode::NOT_FOUND);

    let res = a
        .post("/api/v1/auth/sessions/revoke-others", json!({}))
        .await;
    assert_eq!(res.body["ended"], 1);
    assert_eq!(
        phone.get("/api/v1/auth/me").await.status,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(a.get("/api/v1/auth/me").await.status, StatusCode::OK);
    assert_eq!(
        a.get("/api/v1/auth/sessions").await.body["items"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
}

#[sqlx::test(migrator = "rosela_db::MIGRATOR")]
async fn a_new_device_gets_a_notice_and_a_known_one_does_not(pool: PgPool) {
    let (_app, router) = app(pool).await;
    let mut first = Client::new(router.clone());
    setup_and_login(&mut first).await;
    assert!(first.cookies.contains_key("rosela_device"));
    assert!(
        notifications(&mut first).await.is_empty(),
        "first device ever"
    );

    first.login("admin", ADMIN_PASSWORD).await;
    assert!(
        notifications(&mut first).await.is_empty(),
        "same device again"
    );

    let mut other = Client::new(router.clone());
    other.user_agent = "Mozilla/5.0 (unknown laptop)";
    other.login("admin", ADMIN_PASSWORD).await;
    let items = notifications(&mut first).await;
    assert_eq!(kinds(&items), vec!["new_device_login"]);
    assert_eq!(
        items[0]["details"]["user_agent"],
        "Mozilla/5.0 (unknown laptop)"
    );
    assert!(items[0]["read_at"].is_null());

    let id = items[0]["id"].as_str().unwrap();
    let res = first
        .post(&format!("/api/v1/auth/notifications/{id}/read"), json!({}))
        .await;
    assert_eq!(res.status, StatusCode::NO_CONTENT);
    assert!(!notifications(&mut first).await[0]["read_at"].is_null());
}

#[sqlx::test(migrator = "rosela_db::MIGRATOR")]
async fn repeated_wrong_passwords_lock_the_account_for_a_while(pool: PgPool) {
    let (app, router) = app(pool).await;
    let mut c = Client::new(router.clone());
    setup_and_login(&mut c).await;

    let mut attacker = Client::new(router.clone());
    for _ in 0..4 {
        let res = attacker.login("admin", "salah-salah-salah").await;
        assert_eq!(res.status, StatusCode::UNAUTHORIZED);
        assert_eq!(res.body["error"]["code"], "auth.invalid_credentials");
    }
    let res = attacker.login("admin", "salah-salah-salah").await;
    assert_eq!(res.status, StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(res.body["error"]["code"], "auth.locked");
    assert_eq!(res.body["error"]["params"]["minutes"], "1");
    assert_eq!(res.headers.get("retry-after").unwrap(), "60");

    // While locked, even the right password is refused.
    let mut owner = Client::new(router.clone());
    let res = owner.login("admin", ADMIN_PASSWORD).await;
    assert_eq!(res.status, StatusCode::TOO_MANY_REQUESTS);
    assert!(kinds(&notifications(&mut c).await).contains(&"account_locked"));

    // Names that do not exist lock the same way, so locks reveal nothing.
    for _ in 0..4 {
        attacker.login("tidak-ada", "salah-salah-salah").await;
    }
    let res = attacker.login("tidak-ada", "salah-salah-salah").await;
    assert_eq!(res.body["error"]["code"], "auth.locked");

    // After the lock ends, a successful sign-in clears the count.
    app.limiter
        .clear_failures("login:user:admin")
        .await
        .unwrap();
    assert_eq!(
        owner.login("admin", ADMIN_PASSWORD).await.status,
        StatusCode::OK
    );
    let res = attacker.login("admin", "salah-salah-salah").await;
    assert_eq!(res.body["error"]["code"], "auth.invalid_credentials");
}
