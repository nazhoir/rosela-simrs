// SPDX-License-Identifier: AGPL-3.0-or-later
//! Announcements and messages of the patient portal. All patient data here
//! is made up.
#![allow(clippy::unwrap_used)]

mod common;

use axum::Router;
use common::*;
use http::StatusCode;
use serde_json::{Value, json};
use sqlx::PgPool;

/// A patient signed in to the portal.
async fn portal_client(desk: &mut Client, router: &Router, f: &str, nik: &str) -> Client {
    let api = |p: &str| format!("/api/v1/facilities/{f}/{p}");
    let res = desk
        .post(&api("patients"), patient_body(nik, "Lina Contoh"))
        .await;
    let (who, mrn) = (id(&res), res.body["mrn"].clone());
    let res = desk
        .post(&api(&format!("patients/{who}/portal/invite")), json!({}))
        .await;
    let mut c = Client::new(router.clone());
    let body = json!({ "facility_id": f, "mrn": mrn, "birth_date": "1972-03-14",
                       "code": res.body["code"], "password": "kunjungan-sehat-teh-hangat" });
    let res = c
        .send("POST", "/api/v1/portal/activate", Some(body), false)
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    c.take_tokens(&res);
    c
}

#[sqlx::test(migrator = "rosela_db::MIGRATOR")]
async fn a_patient_writes_and_the_desk_answers(pool: PgPool) {
    let (_app, router) = app(pool.clone()).await;
    let mut admin = Client::new(router.clone());
    let f = setup_and_login(&mut admin).await;
    let mut desk = user_with_role(&mut admin, &f, "loket", "registration_officer").await;
    let mut nurse = user_with_role(&mut admin, &f, "perawat", "nurse").await;
    let mut lina = portal_client(&mut desk, &router, &f, "3301010101010007").await;
    let mut other = portal_client(&mut desk, &router, &f, "3301010101010008").await;
    let own = "/api/v1/portal/conversations";
    let staff = format!("/api/v1/facilities/{f}/portal/conversations");

    let write = json!({ "kind": "complaint", "subject": "Antrean lama",
                        "body": "Saya menunggu dua jam." });
    let res = lina.send("POST", own, Some(write.clone()), false).await;
    assert_eq!(res.status, StatusCode::FORBIDDEN, "no CSRF token");
    let res = lina.post(own, write).await;
    assert_eq!(res.status, StatusCode::NO_CONTENT, "{}", res.body);

    let res = nurse.get(&staff).await;
    assert_eq!(res.status, StatusCode::FORBIDDEN);
    let res = desk.get(&staff).await;
    let first = &res.body["items"][0];
    assert_eq!(first["unread"], 1, "{}", res.body);
    assert_eq!(first["waiting"], true);
    let one = format!("{staff}/{}", first["id"].as_str().unwrap());
    let res = desk.get(&one).await;
    assert_eq!(res.body["messages"][0]["author_name"], "Lina Contoh");
    let res = desk
        .post(
            &format!("{one}/messages"),
            json!({ "body": "Mohon maaf, kami periksa." }),
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.body);
    assert_eq!(res.body["waiting"], false);
    assert_eq!(res.body["unread"], 0);

    // Lina sees the answer; another patient sees and reaches nothing.
    let res = lina.get(own).await;
    let k = &res.body["items"][0];
    assert_eq!(k["unread"], 1);
    assert_eq!(k["messages"][1]["from_patient"], false);
    let reply = format!("{own}/{}/messages", k["id"].as_str().unwrap());
    let res = other.get(own).await;
    assert!(res.body["items"].as_array().unwrap().is_empty());
    let res = other.post(&reply, json!({ "body": "Halo" })).await;
    assert_eq!(res.status, StatusCode::NOT_FOUND);
    let res = lina.post(&reply, json!({ "body": "Terima kasih" })).await;
    assert_eq!(res.status, StatusCode::NO_CONTENT, "{}", res.body);

    // Once closed, nobody adds to it.
    let res = desk.post(&format!("{one}/close"), json!({})).await;
    assert_eq!(res.body["closed"], true, "{}", res.body);
    let res = lina.post(&reply, json!({ "body": "Satu lagi" })).await;
    assert_eq!(res.body["error"]["code"], "portal.conversation_closed");
    let res = desk.get(&staff).await;
    assert!(res.body["items"].as_array().unwrap().is_empty());
    let res = desk.get(&format!("{staff}?all=true")).await;
    assert_eq!(res.body["items"].as_array().unwrap().len(), 1);

    // What was said cannot be rewritten, and one patient cannot flood it.
    let changed = sqlx::query("UPDATE portal.message SET body = 'lain'")
        .execute(&pool)
        .await;
    assert!(changed.is_err());
    let write = json!({ "kind": "question", "subject": "Jadwal", "body": "Kapan buka?" });
    let mut last = StatusCode::NO_CONTENT;
    for _ in 0..20 {
        last = lina.post(own, write.clone()).await.status;
    }
    assert_eq!(last, StatusCode::TOO_MANY_REQUESTS);
}

#[sqlx::test(migrator = "rosela_db::MIGRATOR")]
async fn announcements_show_on_their_days(pool: PgPool) {
    let (_app, router) = app(pool.clone()).await;
    let mut admin = Client::new(router.clone());
    let f = setup_and_login(&mut admin).await;
    let mut desk = user_with_role(&mut admin, &f, "loket", "registration_officer").await;
    let mut lina = portal_client(&mut desk, &router, &f, "3301010101010007").await;
    let url = format!("/api/v1/facilities/{f}/portal/announcements");
    let text = |title: &str, from: &str, to: Value| json!({ "title": title, "body": "Isi pengumuman", "starts_on": from, "ends_on": to });
    let res = desk
        .post(&url, text("Terbalik", "2026-02-01", json!("2026-01-01")))
        .await;
    assert_eq!(res.body["error"]["code"], "stats.range_reversed");
    for (title, from, to) in [
        ("Lewat", "2020-01-01", json!("2020-01-31")),
        ("Nanti", "2999-01-01", Value::Null),
        ("Sekarang", "2020-01-01", Value::Null),
    ] {
        let res = desk.post(&url, text(title, from, to)).await;
        assert_eq!(res.status, StatusCode::CREATED, "{}", res.body);
    }
    let res = lina.get("/api/v1/portal/announcements").await;
    let shown = res.body["items"].as_array().unwrap();
    assert_eq!(shown.len(), 1, "{}", res.body);
    assert_eq!(shown[0]["title"], "Sekarang");
    let one = format!("{url}/{}", shown[0]["id"].as_str().unwrap());
    let res = desk
        .send(
            "PUT",
            &one,
            Some(text("Libur", "2020-01-01", Value::Null)),
            true,
        )
        .await;
    assert_eq!(res.body["title"], "Libur");
    let res = desk.post(&format!("{one}/remove"), json!({})).await;
    assert_eq!(res.status, StatusCode::NO_CONTENT);
    let res = lina.get("/api/v1/portal/announcements").await;
    assert!(res.body["items"].as_array().unwrap().is_empty());
}
