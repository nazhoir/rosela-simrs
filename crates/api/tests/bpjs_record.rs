// SPDX-License-Identifier: AGPL-3.0-or-later
//! The medical record of a claim, against a mock gateway: put together from
//! the visit, refused, corrected with SNOMED CT terms and sent again. All
//! patient and BPJS data is made up.
#![allow(clippy::unwrap_used)]

mod common;

use common::bpjs_gateway::{CONS_ID, SECRET, mock_bpjs};
use common::*;
use http::StatusCode;
use rosela_integrations::bpjs::unpack_record;
use serde_json::{Value, json};
use sqlx::PgPool;

async fn put(c: &mut Client, url: &str, body: Value) -> Value {
    let res = c.send("PUT", url, Some(body), true).await;
    assert!(res.status.is_success(), "{url}: {}", res.body);
    res.body
}

#[sqlx::test(migrator = "rosela_db::MIGRATOR")]
async fn a_record_goes_with_the_claim(pool: PgPool) {
    let (_app, router) = app(pool.clone()).await;
    let mut admin = Client::new(router);
    let f = setup_and_login(&mut admin).await;
    seed_codes(&pool).await;
    let (unit, employee, schedule) = clinic(&mut admin, &pool, &f, 10).await;
    let mut doctor = user_with_role(&mut admin, &f, "dokter", "doctor").await;
    let (gateway, mock) = mock_bpjs().await;
    let base = format!("/api/v1/facilities/{f}");
    put(
        &mut admin,
        &format!("{base}/bpjs/settings"),
        json!({ "enabled": true, "environment": "development",
                "vclaim_url": format!("{gateway}/vclaim"), "cons_id": CONS_ID,
                "ppk_code": "0301R001", "secret": SECRET, "user_key": "kunci-pengguna" }),
    )
    .await;
    put(
        &mut admin,
        &format!("{base}/bpjs/units/{unit}"),
        json!({ "code": "INT" }),
    )
    .await;
    put(
        &mut admin,
        &format!("{base}/bpjs/doctors/{employee}"),
        json!({ "code": "12345" }),
    )
    .await;
    let patient = post_ok(
        &mut admin,
        &format!("{base}/patients"),
        patient_body("3301010101010007", "Lina Contoh"),
    )
    .await["id"]
        .clone();
    let visit = post_ok(
        &mut admin,
        &format!("{base}/visits"),
        json!({ "patient_id": patient, "unit_id": unit, "schedule_id": schedule,
                "payer": "bpjs" }),
    )
    .await["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let v = |p: &str| format!("{base}/visits/{visit}/{p}");
    let referral = admin
        .get(&format!("{base}/bpjs/referrals?card=0001234567890"))
        .await
        .body["items"][0]
        .clone();
    post_ok(
        &mut admin,
        &v("sep"),
        json!({ "card_number": "0001234567890", "basis": "primary_referral",
                "referral_number": referral["number"], "referral_date": referral["date"],
                "referral_ppk": referral["from_code"], "diagnosis_code": "E11.9",
                "phone": "081200000001" }),
    )
    .await;

    // Nothing is written yet, so there is nothing to send.
    let records = format!("{base}/bpjs/records");
    let listed = admin.get(&records).await.body["items"][0].clone();
    assert_eq!(listed["finished"], false, "{listed}");
    assert!(listed["state"].is_null());
    let one = format!("{records}/{}", listed["sep_id"].as_str().unwrap());
    let res = admin.get(&one).await;
    let missing = res.body["missing"].to_string();
    assert!(missing.contains("bpjs.record_missing.note"), "{missing}");
    assert!(missing.contains("bpjs.record_missing.diagnosis"));
    let send = format!("{one}/send");
    let code = |r: &Res| {
        r.body["error"]["code"]
            .as_str()
            .unwrap_or_default()
            .to_owned()
    };
    let res = admin.post(&send, json!({})).await;
    assert_eq!(code(&res), "bpjs.record_visit_open");

    post_ok(
        &mut doctor,
        &v("diagnoses"),
        json!({ "code": "E11.9", "kind": "primary" }),
    )
    .await;
    put(
        &mut doctor,
        &v("note"),
        json!({ "subjective": "Sering haus", "objective": "Tampak baik",
                "assessment": "Gula darah belum terkontrol", "plan": "Kontrol sebulan lagi" }),
    )
    .await;
    // An unsigned note stays out.
    let res = admin.get(&one).await;
    assert!(!res.body["document"].to_string().contains("Sering haus"));
    post_ok(&mut doctor, &v("note/sign"), json!({ "finish": true })).await;
    let res = admin.get(&one).await;
    assert_eq!(res.body["record"]["finished"], true);
    let titles: Vec<&str> = res.body["sections"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["title"].as_str().unwrap())
        .collect();
    assert_eq!(
        titles,
        [
            "Chief complaint",
            "Physical findings",
            "Clinical course",
            "Discharge diagnosis",
            "Plan of care"
        ]
    );
    let res = admin.post(&send, json!({})).await;
    assert_eq!(code(&res), "bpjs.service_not_configured");
    let res = doctor.post(&send, json!({})).await;
    assert_eq!(res.status, StatusCode::FORBIDDEN);

    // BPJS refuses the first one and says why.
    put(
        &mut admin,
        &format!("{base}/bpjs/services/medical_record"),
        json!({ "enabled": true, "base_url": format!("{gateway}/record"),
                "user_key": "kunci-pengguna" }),
    )
    .await;
    let res = admin.post(&send, json!({})).await;
    assert_eq!(res.body["state"], "refused", "{}", res.body);
    assert!(res.body["message"].is_string());

    // With the SNOMED CT term it goes through.
    let terms = format!("{base}/bpjs/snomed-terms");
    let res = admin
        .get(&format!("{terms}?kind=diagnosis&without_term=true"))
        .await;
    assert_eq!(res.body["items"][0]["code"], "E11.9", "{}", res.body);
    let term = |code: Option<&str>| {
        json!({ "kind": "diagnosis", "code": "E11.9", "snomed_code": code,
                "snomed_name": "Type 2 diabetes mellitus" })
    };
    let res = admin
        .send("PUT", &terms, Some(term(Some("44"))), true)
        .await;
    assert_eq!(code(&res), "bpjs.snomed_invalid");
    put(&mut admin, &terms, term(Some("44054006"))).await;
    let res = admin.post(&send, json!({})).await;
    assert_eq!(res.body["state"], "sent", "{}", res.body);
    let body = mock.calls.lock().unwrap().last().unwrap().2["request"].clone();
    assert_eq!(body["jnsPelayanan"], "2");
    assert_eq!(body["noSep"], listed["sep_number"]);
    let text = unpack_record(
        CONS_ID,
        SECRET,
        "0301R001",
        body["dataMR"].as_str().unwrap(),
    )
    .unwrap();
    let document: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(document["type"], "document");
    let find = |kind: &str| {
        document["entry"]
            .as_array()
            .unwrap()
            .iter()
            .map(|e| &e["resource"])
            .find(|r| r["resourceType"] == kind)
            .unwrap()
            .clone()
    };
    let condition = find("Condition");
    assert_eq!(condition["code"]["coding"][0]["code"], "44054006");
    assert_eq!(condition["code"]["coding"][1]["code"], "E11.9");
    assert_eq!(find("Patient")["identifier"][1]["value"], "0001234567890");
    assert_eq!(
        find("Composition")["section"]["0"]["text"]["div"],
        "Sering haus"
    );
    let res = admin
        .get(&format!("{terms}?kind=diagnosis&without_term=true"))
        .await;
    assert_eq!(res.body["items"], json!([]));
    put(&mut admin, &terms, term(None)).await;
}
