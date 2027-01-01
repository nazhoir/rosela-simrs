// SPDX-License-Identifier: AGPL-3.0-or-later
//! Guarantee letters of Mandiri Inhealth against a mock server, and the
//! bill in its codes. All data here is made up.
#![allow(clippy::unwrap_used)]

mod common;

use axum::extract::{Path, State};
use axum::routing::post;
use axum::{Json, Router};
use common::*;
use http::StatusCode;
use serde_json::{Value, json};
use sqlx::PgPool;
use std::sync::{Arc, Mutex};

const TOKEN: &str = "token-contoh";
const CARD: &str = "1001-0000001";

type Calls = Arc<Mutex<Vec<(String, Value)>>>;

async fn answer(
    State(calls): State<Calls>,
    Path(action): Path<String>,
    Json(body): Json<Value>,
) -> Json<Value> {
    if body["token"] != TOKEN || body["kodeprovider"] != "0301R001" {
        return Json(json!({ "ERRORCODE": "01", "ERRORDESC": "Token tidak dikenal" }));
    }
    calls.lock().unwrap().push((action.clone(), body.clone()));
    Json(match action.as_str() {
        "Poli" => json!([{ "KDPOLI": "INT", "NMPOLI": "Penyakit dalam", "STATUS": "True" },
                         { "KDPOLI": "OLD", "NMPOLI": "Lama", "STATUS": "False" }]),
        "EligibilitasPeserta" if body["nokainhealth"] == CARD => json!({
            "ERRORCODE": "00", "NOKAPST": CARD, "NMPST": "LINA CONTOH",
            "TGLLAHIR": "1972-03-14T00:00:00", "NAMAPRODUK": "Silver", "KODEKELASRAWAT": "100",
            "NAMABADANUSAHA": "PT Contoh", "KODEPROVIDER": "0301B001"
        }),
        "EligibilitasPeserta" => {
            json!({ "ERRORCODE": "02", "ERRORDESC": "Peserta tidak ditemukan" })
        }
        "SimpanSJP" => json!({ "ERRORCODE": "00", "NOSJP": "SJP0001",
                               "NAMAPESERTA": "LINA CONTOH", "PLANDESC": "Silver",
                               "NMBU": "PT Contoh" }),
        _ => json!({ "ERRORCODE": "00" }),
    })
}

#[sqlx::test(migrator = "rosela_db::MIGRATOR")]
async fn a_letter_is_issued_and_billed(pool: PgPool) {
    let (_app, router) = app(pool.clone()).await;
    let mut admin = Client::new(router);
    let f = setup_and_login(&mut admin).await;
    let (unit, doctor, _) = clinic(&mut admin, &pool, &f, 10).await;
    let api = |p: &str| format!("/api/v1/facilities/{f}/{p}");
    let calls: Calls = Arc::default();
    let url = serve(
        Router::new()
            .route("/api/{action}", post(answer))
            .with_state(calls.clone()),
    )
    .await;
    let mut desk = user_with_role(&mut admin, &f, "loket", "registration_officer").await;
    let patient = post_ok(
        &mut admin,
        &api("patients"),
        patient_body("3301010101010007", "Lina Contoh"),
    )
    .await;
    let visit = post_ok(
        &mut desk,
        &api("visits"),
        json!({ "patient_id": patient["id"], "unit_id": unit, "practitioner_id": doctor,
                "payer": "self_pay" }),
    )
    .await;
    let side = api(&format!(
        "visits/{}/inhealth",
        visit["id"].as_str().unwrap()
    ));
    assert_eq!(desk.get(&side).await.body["enabled"], false);

    let settings = api("inhealth/settings");
    let connect = json!({ "enabled": true, "base_url": url, "provider_code": "0301R001",
                          "token": TOKEN });
    let refused = desk
        .send("PUT", &settings, Some(connect.clone()), true)
        .await;
    assert_eq!(refused.status, StatusCode::FORBIDDEN);
    let res = admin.send("PUT", &settings, Some(connect), true).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    assert!(!res.body.to_string().contains(TOKEN));

    // Codes: the polyclinic, and a tariff with a price of its own.
    let found = admin
        .get(&api("inhealth/lookup?list=polyclinic&q=dalam"))
        .await;
    assert_eq!(
        found.body["items"],
        json!([{ "code": "INT", "name": "Penyakit dalam" }])
    );
    let fee = tariff(&mut admin, &f, "ADM", "Pendaftaran", "25000").await;
    let code = |id: &str| api(&format!("inhealth/codes/{id}"));
    let poly = json!({ "kind": "polyclinic", "code": "INT", "name": "Penyakit dalam" });
    let res = admin.send("PUT", &code(&unit), Some(poly), true).await;
    assert_eq!(res.status, StatusCode::NO_CONTENT, "{}", res.body);
    let wrong = json!({ "kind": "polyclinic", "code": "X" });
    let res = admin.send("PUT", &code(&fee), Some(wrong), true).await;
    assert_eq!(res.body["error"]["code"], "inhealth.code_target_not_found");
    let priced = json!({ "kind": "tariff", "code": "RJ01", "price": "20000" });
    admin.send("PUT", &code(&fee), Some(priced), true).await;
    let res = admin.get(&api("inhealth/codes?kind=tariff&q=RJ01")).await;
    assert_eq!(res.body["items"][0]["price"], "20000.00", "{}", res.body);
    let res = admin
        .send(
            "PUT",
            &api(&format!("billing/unit-tariffs/{unit}")),
            Some(json!({ "registration_tariff_id": fee })),
            true,
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);

    // The member, then the letter.
    let member = api("inhealth/members");
    let ask = |card: &str| {
        json!({ "card_number": card, "care": "referred_outpatient",
                                   "polyclinic_code": "INT" })
    };
    let res = desk.post(&member, ask("9")).await;
    assert!(res.body.to_string().contains("Peserta tidak ditemukan"));
    let res = desk.post(&member, ask(CARD)).await;
    assert_eq!(res.body["birth_date"], "1972-03-14", "{}", res.body);
    let letters = format!("{side}/letters");
    let mut letter = json!({
        "card_number": CARD, "care": "referred_outpatient", "polyclinic_code": "INT",
        "referral_number": "R-1", "referral_provider": "0301B001", "referred_on": "2026-12-01",
        "diagnosis_code": "I10", "class_code": "0", "accident": "none"
    });
    let res = desk.post(&letters, letter.clone()).await;
    assert_eq!(res.body["error"]["code"], "inhealth.class_invalid");
    letter["class_code"] = "000".into();
    let made = desk.post(&letters, letter.clone()).await;
    assert_eq!(made.status, StatusCode::CREATED, "{}", made.body);
    assert_eq!(made.body["number"], "SJP0001");
    assert_eq!(made.body["member_name"], "LINA CONTOH");
    let twice = desk.post(&letters, letter.clone()).await;
    assert_eq!(twice.body["error"]["code"], "inhealth.letter_exists");
    let sent = calls.lock().unwrap().last().unwrap().clone();
    assert_eq!(sent.0, "SimpanSJP");
    assert_eq!(sent.1["jenispelayanan"], "3");
    assert_eq!(sent.1["nomormedicalreport"], patient["mrn"]);

    // Changed, billed, deleted.
    let one = api(&format!(
        "inhealth/letters/{}",
        made.body["id"].as_str().unwrap()
    ));
    letter["diagnosis_code"] = "E11".into();
    let res = desk.send("PUT", &one, Some(letter.clone()), true).await;
    assert_eq!(res.body["diagnosis_code"], "E11", "{}", res.body);
    letter["class_code"] = "101".into();
    let res = desk.send("PUT", &one, Some(letter), true).await;
    assert_eq!(res.body["error"]["code"], "inhealth.letter_fixed");
    let bill = desk.get(&format!("{one}/bill")).await;
    let line = &bill.body["lines"][0];
    assert_eq!(
        (&line["code"], &line["price"]),
        (&json!("RJ01"), &json!("20000.00"))
    );
    assert_eq!(bill.body["total"], line["amount"], "{}", bill.body);
    let days = "from=2026-01-01&to=2099-12-31";
    let list = desk.get(&api(&format!("inhealth/letters?{days}"))).await;
    assert_eq!(list.body["items"].as_array().unwrap().len(), 1);
    let gone = desk
        .post(&format!("{one}/delete"), json!({ "reason": "Salah kartu" }))
        .await;
    assert_eq!(gone.status, StatusCode::NO_CONTENT, "{}", gone.body);
    assert_eq!(desk.get(&side).await.body["letter"], Value::Null);
}
