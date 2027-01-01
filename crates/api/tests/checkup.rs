// SPDX-License-Identifier: AGPL-3.0-or-later
//! Check-ups that a company books for its people.
#![allow(clippy::unwrap_used)]

mod common;

use common::*;
use http::StatusCode;
use serde_json::json;
use sqlx::PgPool;

#[sqlx::test(migrator = "rosela_db::MIGRATOR")]
async fn a_company_books_its_people(pool: PgPool) {
    let (_app, router) = app(pool.clone()).await;
    let mut admin = Client::new(router);
    let f = setup_and_login(&mut admin).await;
    let (unit, _, _) = clinic(&mut admin, &pool, &f, 5).await;
    let mut desk = user_with_role(&mut admin, &f, "loket", "registration_officer").await;
    let mut store = user_with_role(&mut admin, &f, "gudang", "logistics_officer").await;
    let base = format!("/api/v1/facilities/{f}");
    let company = post_ok(
        &mut admin,
        &format!("{base}/guarantors"),
        json!({ "code": "PT-1", "name": "PT Contoh", "kind": "company", "payment_days": 30,
                "is_active": true }),
    )
    .await;
    let today: String =
        sqlx::query_scalar("SELECT ((now() AT TIME ZONE 'Asia/Jakarta')::date)::text")
            .fetch_one(&pool)
            .await
            .unwrap();
    // The desk picks the company.
    let companies = desk.get(&format!("{base}/guarantors")).await;
    assert_eq!(companies.status, StatusCode::OK, "{}", companies.body);

    let checkups = format!("{base}/checkups");
    let booking = json!({ "guarantor_id": company["id"], "unit_id": unit, "day": today,
        "note": "Paket dasar", "people": [
            { "full_name": "Pegawai Satu", "phone": "081200000001", "employee_no": "P-1" },
            { "full_name": "Pegawai Dua" }] });
    let refused = store.post(&checkups, booking.clone()).await;
    assert_eq!(refused.status, StatusCode::FORBIDDEN);
    let mut nobody = booking.clone();
    nobody["people"] = json!([]);
    let empty = desk.post(&checkups, nobody).await;
    assert_eq!(empty.body["error"]["code"], "visit.checkup_people");
    let made = desk.post(&checkups, booking).await;
    assert_eq!(made.status, StatusCode::CREATED, "{}", made.body);
    assert_eq!(made.body["checkup"]["people"], 2);
    let one = format!(
        "{checkups}/{}",
        made.body["checkup"]["id"].as_str().unwrap()
    );
    let more = desk
        .post(
            &format!("{one}/people"),
            json!({ "people": [{ "full_name": "Pegawai Tiga" }] }),
        )
        .await;
    assert_eq!(more.body["checkup"]["people"], 3, "{}", more.body);

    // Someone comes, as with any appointment, and gets results.
    let person = made.body["list"].as_array().unwrap();
    let person = person.iter().find(|x| x["employee_no"] == "P-1").unwrap();
    let id = person["id"].as_str().unwrap();
    let results = format!("{one}/people/{id}/results");
    let early = desk.post(&results, json!({ "ready": true })).await;
    assert_eq!(early.body["error"]["code"], "visit.checkup_not_arrived");
    let patient = post_ok(
        &mut desk,
        &format!("{base}/patients"),
        patient_body("3174010101900001", "Pegawai Satu"),
    )
    .await;
    let arrived = desk
        .post(
            &format!("{base}/appointments/{id}/arrive"),
            json!({ "patient_id": patient["id"] }),
        )
        .await;
    assert_eq!(arrived.status, StatusCode::CREATED, "{}", arrived.body);
    let ready = desk.post(&results, json!({ "ready": true })).await;
    assert_eq!(ready.body["checkup"]["ready"], 1, "{}", ready.body);
    assert_eq!(ready.body["checkup"]["arrived"], 1);
    let listed = desk
        .get(&format!("{checkups}?from={today}&to={today}"))
        .await;
    assert_eq!(listed.body["items"][0]["guarantor_name"], "PT Contoh");
}
