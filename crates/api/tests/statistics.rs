// SPDX-License-Identifier: AGPL-3.0-or-later
//! Basic statistics of a facility. All patient data here is made up.
#![allow(clippy::unwrap_used)]

mod common;

use common::*;
use http::StatusCode;
use serde_json::json;
use sqlx::PgPool;

#[sqlx::test(migrator = "rosela_db::MIGRATOR")]
async fn statistics_count_visits_patients_and_diagnoses(pool: PgPool) {
    let (_app, router) = app(pool.clone()).await;
    let mut admin = Client::new(router);
    let f = setup_and_login(&mut admin).await;
    seed_codes(&pool).await;
    let (unit, _, schedule) = clinic(&mut admin, &pool, &f, 10).await;
    let mut doctor = user_with_role(&mut admin, &f, "dokter", "doctor").await;
    let mut visits = Vec::new();
    for (nik, name) in [
        ("3301010101010011", "Ani Contoh"),
        ("3301010101010012", "Bayu Contoh"),
        ("3301010101010013", "Citra Contoh"),
    ] {
        let res = admin
            .post(
                &format!("/api/v1/facilities/{f}/patients"),
                patient_body(nik, name),
            )
            .await;
        let patient = res.body["id"].as_str().unwrap().to_owned();
        let res = admin
            .post(
                &format!("/api/v1/facilities/{f}/visits"),
                json!({ "patient_id": patient, "unit_id": unit, "schedule_id": schedule }),
            )
            .await;
        assert_eq!(res.status, StatusCode::CREATED, "{}", res.body);
        visits.push(res.body["id"].as_str().unwrap().to_owned());
    }
    let res = admin
        .post(
            &format!("/api/v1/facilities/{f}/visits/{}/cancel", visits[2]),
            json!({ "reason": "Pasien pulang" }),
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    for v in &visits[..2] {
        let res = doctor
            .post(
                &format!("/api/v1/facilities/{f}/visits/{v}/diagnoses"),
                json!({ "code": "I10", "kind": "primary" }),
            )
            .await;
        assert_eq!(res.status, StatusCode::CREATED, "{}", res.body);
    }

    let stats = format!("/api/v1/facilities/{f}/statistics");
    let res = doctor.get(&stats).await;
    assert_eq!(res.status, StatusCode::FORBIDDEN);

    let res = admin.get(&stats).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    let s = &res.body;
    assert_eq!(s["visits"], 2, "{s}");
    assert_eq!(s["cancelled_visits"], 1);
    assert_eq!(s["patients"], 2);
    assert_eq!(s["new_patients"], 2);
    assert_eq!(s["per_day"].as_array().unwrap().len(), 1);
    assert_eq!(s["per_unit"][0]["label"], "Poli Penyakit Dalam");
    assert_eq!(s["per_unit"][0]["count"], 2);
    assert_eq!(s["per_payer"][0]["key"], "self_pay");
    assert_eq!(s["top_diagnoses"][0]["key"], "I10");
    assert_eq!(s["top_diagnoses"][0]["count"], 2);
    assert_eq!(s["paid_invoices"], 0);
    assert_eq!(s["receipts"], "0");
    let day = s["to"].as_str().unwrap().to_owned();

    // A range that ends before today has nothing.
    let res = admin
        .get(&format!("{stats}?from=2020-01-01&to=2020-01-31"))
        .await;
    assert_eq!(res.body["visits"], 0);
    let res = admin
        .get(&format!("{stats}?from={day}&to=2020-01-01"))
        .await;
    assert_eq!(res.body["error"]["code"], "stats.range_reversed");
    let res = admin
        .get(&format!("{stats}?from=2020-01-01&to={day}"))
        .await;
    assert_eq!(res.body["error"]["code"], "stats.range_too_long");
}
