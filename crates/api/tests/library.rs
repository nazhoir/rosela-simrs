// SPDX-License-Identifier: AGPL-3.0-or-later
//! The library: titles, copies, members, loans, what comes back late or
//! broken, and fines.
#![allow(clippy::unwrap_used)]

mod common;

use axum::body::Body;
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use common::*;
use http::StatusCode;
use serde_json::{Value, json};
use sqlx::PgPool;
use tower::ServiceExt;

fn num(v: &Value) -> f64 {
    v.as_str().unwrap().parse().unwrap()
}

#[sqlx::test(migrator = "rosela_db::MIGRATOR")]
async fn books_are_lent_returned_and_fined(pool: PgPool) {
    let (_app, router) = app(pool.clone()).await;
    let mut admin = Client::new(router);
    let f = setup_and_login(&mut admin).await;
    let mut nurse = user_with_role(&mut admin, &f, "perawat", "nurse").await;
    let base = format!("/api/v1/facilities/{f}/library");

    let rules = admin
        .send(
            "PUT",
            &format!("{base}/settings"),
            Some(json!({ "loan_days": 7, "max_loans": 1, "daily_fine": "500" })),
            true,
        )
        .await;
    assert_eq!(rules.status, StatusCode::OK, "{}", rules.body);

    // The collection.
    let book = post_ok(
        &mut admin,
        &format!("{base}/titles"),
        json!({ "code": "BK-1", "kind": "book", "name": "Dasar keperawatan",
                "author": "Penulis Contoh", "category": "Keperawatan", "is_active": true }),
    )
    .await;
    let copies = format!("{base}/titles/{}/copies", book["id"].as_str().unwrap());
    for number in ["INV-1", "INV-2"] {
        let copy = json!({ "number": number, "source": "purchase", "price": "90000",
                           "condition": "good", "room": "Lantai 2", "shelf": "A" });
        post_ok(&mut admin, &copies, copy).await;
    }
    let again = admin
        .post(
            &copies,
            json!({ "number": "INV-1", "source": "grant", "condition": "good" }),
        )
        .await;
    assert_eq!(again.status, StatusCode::CONFLICT);
    let ebook = post_ok(
        &mut admin,
        &format!("{base}/titles"),
        json!({ "code": "EB-1", "kind": "ebook", "name": "Panduan contoh", "is_active": true }),
    )
    .await;
    let file = format!("{base}/titles/{}/file", ebook["id"].as_str().unwrap());
    assert_eq!(nurse.get(&file).await.status, StatusCode::NOT_FOUND);
    let content = json!({ "content": STANDARD.encode(b"%PDF-1.4 contoh") });
    let sent = admin.send("PUT", &file, Some(content.clone()), true).await;
    assert_eq!(sent.body["has_file"], true, "{}", sent.body);
    let open = nurse
        .request("GET", &file, false)
        .body(Body::empty())
        .unwrap();
    let read = nurse.router.clone().oneshot(open).await.unwrap();
    assert_eq!(read.status(), StatusCode::OK);
    assert_eq!(read.headers()["content-type"], "application/pdf");
    let refused = nurse.send("PUT", &file, Some(content), true).await;
    assert_eq!(refused.status, StatusCode::FORBIDDEN);

    // Anyone searches; only the library sees who borrows.
    let found = nurse.get(&format!("{base}/titles?q=keperawatan")).await;
    assert_eq!(found.body["items"][0]["available"], 2, "{}", found.body);
    let refused = nurse.get(&format!("{base}/loans")).await;
    assert_eq!(refused.status, StatusCode::FORBIDDEN);

    let member = post_ok(
        &mut admin,
        &format!("{base}/members"),
        json!({ "code": "p-1", "kind": "employee", "name": "Pegawai Contoh",
                "joined_on": "2020-01-01" }),
    )
    .await;
    let gone = post_ok(
        &mut admin,
        &format!("{base}/members"),
        json!({ "code": "p-2", "kind": "public", "name": "Tamu Contoh",
                "joined_on": "2020-01-01", "valid_until": "2020-12-31" }),
    )
    .await;
    let loans = format!("{base}/loans");
    let lend = |m: &Value, copy: &str| json!({ "member_id": m["id"], "copy_number": copy });
    let expired = admin.post(&loans, lend(&gone, "INV-1")).await;
    assert_eq!(expired.body["error"]["code"], "library.member_expired");
    let loan = admin.post(&loans, lend(&member, "inv-1")).await;
    assert_eq!(loan.status, StatusCode::CREATED, "{}", loan.body);
    let second = admin.post(&loans, lend(&member, "INV-2")).await;
    assert_eq!(second.body["error"]["code"], "library.too_many_loans");
    let seen = nurse.get(&copies).await;
    assert_eq!(seen.body["items"][0]["lent_to"], Value::Null);
    assert!(seen.body["items"][0]["due_on"].is_string());

    // Three days late and lost.
    let id = loan.body["id"].as_str().unwrap();
    sqlx::query(
        "UPDATE library.loan SET lent_on = lent_on - 10, due_on = due_on - 10 WHERE id = $1::uuid",
    )
    .bind(id)
    .execute(&pool)
    .await
    .unwrap();
    let later = admin
        .post(
            &format!("{loans}/{id}/extend"),
            json!({ "due_on": "2099-01-01" }),
        )
        .await;
    assert_eq!(later.body["error"]["code"], "library.late_not_extended");
    let give = format!("{loans}/{id}/return");
    let odd = admin
        .post(&give, json!({ "condition": "good", "fine": "1000" }))
        .await;
    assert_eq!(odd.body["error"]["code"], "library.fine_without_harm");
    let back = admin
        .post(&give, json!({ "condition": "lost", "fine": "90000" }))
        .await;
    assert_eq!(back.status, StatusCode::OK, "{}", back.body);
    assert_eq!(back.body["loan"]["days_late"], 3);
    let twice = admin.post(&give, json!({ "condition": "good" })).await;
    assert_eq!(twice.body["error"]["code"], "library.returned_already");
    let lost = admin.post(&loans, lend(&member, "INV-1")).await;
    assert_eq!(lost.body["error"]["code"], "library.copy_lost");

    // One fine is paid, the other let off.
    let fines = admin.get(&format!("{base}/fines?due=true")).await;
    let of = |reason: &str| {
        let items = fines.body["items"].as_array().unwrap();
        items
            .iter()
            .find(|x| x["reason"] == reason)
            .unwrap()
            .clone()
    };
    let (late, gone) = (of("late"), of("lost"));
    assert_eq!(
        (num(&late["amount"]), num(&gone["amount"])),
        (1500.0, 90000.0)
    );
    let pay = |x: &Value| format!("{base}/fines/{}/pay", x["id"].as_str().unwrap());
    let paid = admin.post(&pay(&late), json!({ "method": "cash" })).await;
    assert_eq!(paid.body["method"], "cash", "{}", paid.body);
    let waive = format!("{base}/fines/{}/waive", gone["id"].as_str().unwrap());
    let off = admin
        .post(&waive, json!({ "reason": "Sudah diganti buku baru" }))
        .await;
    assert!(off.body["waived_at"].is_string(), "{}", off.body);
    let settled = admin.post(&pay(&gone), json!({ "method": "cash" })).await;
    assert_eq!(settled.body["error"]["code"], "library.fine_settled");
    let people = admin.get(&format!("{base}/members?q=p-1")).await;
    assert_eq!(num(&people.body["items"][0]["fines_due"]), 0.0);
    let cash: (String,) = sqlx::query_as(
        "SELECT sum(amount)::text FROM billing.cash_event WHERE source = 'library_fine'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(cash.0, "1500.00");
}
