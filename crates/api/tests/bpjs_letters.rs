// SPDX-License-Identifier: AGPL-3.0-or-later
//! Questions to BPJS and the letters it issues besides the SEP, against a
//! mock gateway: order letters for admission, referrals, the back-referral
//! programme, the care history. All patient and BPJS data is made up.
#![allow(clippy::unwrap_used)]

mod common;

use common::bpjs_gateway::{CONS_ID, Mock, SECRET, mock_bpjs};
use common::*;
use http::StatusCode;
use serde_json::{Value, json};
use sqlx::PgPool;

async fn put(c: &mut Client, url: &str, body: Value) -> Value {
    let res = c.send("PUT", url, Some(body), true).await;
    assert!(res.status.is_success(), "{url}: {}", res.body);
    res.body
}

/// The body of the last call to this path.
fn sent(mock: &Mock, path: &str) -> Value {
    let calls = mock.calls.lock().unwrap();
    calls.iter().rev().find(|c| c.1 == path).unwrap().2.clone()
}

#[sqlx::test(migrator = "rosela_db::MIGRATOR")]
async fn letters_and_questions(pool: PgPool) {
    let (_app, router) = app(pool.clone()).await;
    let mut admin = Client::new(router);
    let f = setup_and_login(&mut admin).await;
    seed_codes(&pool).await;
    let (unit, employee, schedule) = clinic(&mut admin, &pool, &f, 10).await;
    let mut desk = user_with_role(&mut admin, &f, "loket", "registration_officer").await;
    let mut doctor = user_with_role(&mut admin, &f, "dokter", "doctor").await;
    let mut cashier = user_with_role(&mut admin, &f, "kasir", "cashier").await;
    let mut pharmacist = user_with_role(&mut admin, &f, "apoteker", "pharmacist").await;
    let (gateway, mock) = mock_bpjs().await;
    let api = |p: &str| format!("/api/v1/facilities/{f}/{p}");

    // Nothing is asked before the connection is set.
    let facilities = api("bpjs/lookups/facilities?keyword=contoh&level=2");
    let res = desk.get(&facilities).await;
    assert_eq!(res.body["error"]["code"], "bpjs.not_configured");
    put(
        &mut admin,
        &api("bpjs/settings"),
        json!({ "enabled": true, "environment": "development",
                "vclaim_url": format!("{gateway}/vclaim"), "cons_id": CONS_ID,
                "ppk_code": "0301R001", "secret": SECRET, "user_key": "kunci-pengguna" }),
    )
    .await;
    put(
        &mut admin,
        &api("bpjs/antrean"),
        json!({ "enabled": false, "antrean_url": format!("{gateway}/antrean"),
                "user_key": "kunci-pengguna" }),
    )
    .await;
    put(
        &mut admin,
        &api(&format!("bpjs/units/{unit}")),
        json!({ "code": "INT" }),
    )
    .await;
    put(
        &mut admin,
        &api(&format!("bpjs/doctors/{employee}")),
        json!({ "code": "12345" }),
    )
    .await;

    // Questions.
    let known = desk.get(&api("bpjs/lookups")).await.body;
    assert!(known["items"].as_array().unwrap().len() > 30);
    assert_eq!(
        pharmacist.get(&facilities).await.status,
        StatusCode::FORBIDDEN
    );
    let table = desk.get(&facilities).await.body;
    assert_eq!(table["columns"], json!(["kode", "nama"]));
    assert_eq!(table["rows"][0], json!(["0302R002", "RS CONTOH LAIN"]));
    let polyclinics = desk.get(&api("bpjs/lookups/queue_polyclinics")).await.body;
    assert_eq!(polyclinics["rows"][0][0], "INT", "{polyclinics}");
    for (query, code) in [
        ("facilities?keyword=ab&level=2", "bpjs.keyword_short"),
        ("facilities?keyword=abc&level=9", "bpjs.choice_invalid"),
        ("claims?service=1&claim_status=1", "common.required"),
        ("service_history?card=12", "bpjs.card_invalid"),
    ] {
        let res = desk.get(&api(&format!("bpjs/lookups/{query}"))).await;
        assert_eq!(res.body["error"]["code"], code, "{query}");
    }
    let claims = api("bpjs/lookups/claims?date=2026-12-01&service=1&claim_status=3");
    assert_eq!(desk.get(&claims).await.body["rows"], json!([]));
    let logged: i64 =
        sqlx::query_scalar("SELECT count(*) FROM audit.event WHERE action = 'bpjs.lookup'")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(logged, 1);

    // A BPJS visit with its SEP.
    let patient = post_ok(
        &mut admin,
        &api("patients"),
        patient_body("3301010101010007", "Lina Contoh"),
    )
    .await["id"]
        .clone();
    let visit = post_ok(
        &mut desk,
        &api("visits"),
        json!({ "patient_id": patient, "unit_id": unit, "schedule_id": schedule,
                "payer": "bpjs" }),
    )
    .await;
    let today = visit["visit_date"].as_str().unwrap().to_owned();
    let visit = visit["id"].as_str().unwrap().to_owned();
    let v = |p: &str| api(&format!("visits/{visit}/{p}"));
    let order = json!({ "planned_date": today, "unit_id": unit, "practitioner_id": employee });
    let refer = json!({ "to_code": "0302R002", "to_name": "RS CONTOH LAIN", "extent": "partial",
                        "planned_date": today, "diagnosis_code": "I10" });
    let res = doctor.post(&v("bpjs/referrals"), refer.clone()).await;
    assert_eq!(res.body["error"]["code"], "bpjs.sep_not_found");
    let referral = desk
        .get(&api("bpjs/referrals?card=0001234567890"))
        .await
        .body["items"][0]
        .clone();
    post_ok(
        &mut desk,
        &v("sep"),
        json!({ "card_number": "0001234567890", "basis": "primary_referral",
                "referral_number": referral["number"], "referral_date": referral["date"],
                "referral_ppk": referral["from_code"], "diagnosis_code": "I10",
                "phone": "081200000001" }),
    )
    .await;

    // The order letter takes the card of the SEP, and is on offer later.
    let spri = post_ok(&mut doctor, &v("bpjs/admission-orders"), order).await;
    assert_eq!(spri["kind"], "admission_order");
    assert_eq!(spri["content"]["poli_code"], "INT");
    let body = sent(&mock, "RencanaKontrol/InsertSPRI");
    assert_eq!(body["request"]["noKartu"], "0001234567890");
    let seen = doctor.get(&v("bpjs")).await.body;
    assert_eq!(seen["open_admission_orders"][0]["number"], spri["number"]);

    let mut wrong = refer.clone();
    wrong["diagnosis_code"] = json!("X99");
    let res = doctor.post(&v("bpjs/referrals"), wrong).await;
    assert_eq!(res.body["error"]["code"], "emr.code_unknown");
    let out = post_ok(&mut doctor, &v("bpjs/referrals"), refer).await;
    assert_eq!(out["content"]["to_name"], "RS CONTOH LAIN");
    let body = sent(&mock, "Rujukan/2.0/insert");
    assert_eq!(body["request"]["t_rujukan"]["tipeRujukan"], "1");
    assert_eq!(body["request"]["t_rujukan"]["jnsPelayanan"], "2");

    post_ok(
        &mut doctor,
        &v("bpjs/special-referrals"),
        json!({ "diagnoses": ["E11.9", "I10"], "procedures": ["39.95"] }),
    )
    .await;
    let body = sent(&mock, "Rujukan/Khusus/insert");
    assert_eq!(body["noRujukan"], referral["number"]);
    assert_eq!(
        body["diagnosa"],
        json!([{ "kode": "P;E11.9" }, { "kode": "S;I10" }])
    );

    let programme = |times: i32| {
        json!({ "programme_code": "01", "programme_name": "Diabetes Mellitus",
                "drugs": [{ "code": "00012", "name": "Metformin 500 mg", "times": times,
                            "each": 1, "quantity": 90 }], "advice": "Kontrol gula darah" })
    };
    let res = doctor.post(&v("bpjs/back-referrals"), programme(0)).await;
    assert_eq!(res.body["error"]["code"], "bpjs.dose_invalid");
    let prb = post_ok(&mut doctor, &v("bpjs/back-referrals"), programme(3)).await;
    let body = sent(&mock, "PRB/insert");
    assert_eq!(body["request"]["t_prb"]["obat"][0]["signa1"], "3");
    assert_eq!(body["request"]["t_prb"]["kodeDPJP"], "12345");

    // Deleted at BPJS and here.
    let gone = api(&format!(
        "bpjs/letters/{}/delete",
        prb["id"].as_str().unwrap()
    ));
    let reason = json!({ "reason": "Salah program" });
    let res = desk.post(&gone, json!({ "reason": " " })).await;
    assert!(!res.status.is_success());
    assert_eq!(
        doctor.post(&gone, reason.clone()).await.status,
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        sent(&mock, "PRB/Delete")["request"]["t_prb"]["noSrb"],
        prb["number"]
    );
    let res = doctor.post(&gone, reason).await;
    assert_eq!(res.body["error"]["code"], "bpjs.letter_not_found");
    let left = doctor.get(&v("bpjs")).await.body;
    assert_eq!(left["letters"].as_array().unwrap().len(), 3);

    // The care history opens at BPJS once i-Care is set.
    let res = doctor.post(&v("bpjs/care-history"), json!({})).await;
    assert_eq!(res.body["error"]["code"], "bpjs.service_not_configured");
    let icare = api("bpjs/services/icare");
    let res = admin
        .send(
            "PUT",
            &icare,
            Some(json!({ "enabled": true, "base_url": format!("{gateway}/icare") })),
            true,
        )
        .await;
    assert_eq!(res.body["error"]["code"], "common.required");
    let saved = put(
        &mut admin,
        &icare,
        json!({ "enabled": true, "base_url": format!("{gateway}/icare"),
                "user_key": "kunci-pengguna" }),
    )
    .await;
    assert_eq!(saved["items"][0]["service"], "icare");
    assert_eq!(saved["items"][0]["has_user_key"], true);
    assert!(!saved.to_string().contains("kunci-pengguna"));
    let link = post_ok(&mut doctor, &v("bpjs/care-history"), json!({})).await;
    assert_eq!(link["url"], "https://icare.example/history?token=contoh");
    assert_eq!(sent(&mock, "api/rs/validate")["kodedokter"], 12345);
    assert_eq!(
        cashier
            .post(&v("bpjs/care-history"), json!({}))
            .await
            .status,
        StatusCode::FORBIDDEN
    );
}
