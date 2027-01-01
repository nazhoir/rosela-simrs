// SPDX-License-Identifier: AGPL-3.0-or-later
//! Apotek Online, against a mock gateway: medicines handed over are claimed
//! beyond the first week, sent again once they have a code, and deleted.
//! All patient and BPJS data is made up.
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

/// The bodies of the calls to this path, oldest first.
fn sent(mock: &Mock, path: &str) -> Vec<Value> {
    let calls = mock.calls.lock().unwrap();
    calls
        .iter()
        .filter(|c| c.1 == path)
        .map(|c| c.2.clone())
        .collect()
}

#[sqlx::test(migrator = "rosela_db::MIGRATOR")]
async fn chronic_medicine_is_claimed(pool: PgPool) {
    let (_app, router) = app(pool.clone()).await;
    let mut admin = Client::new(router);
    let f = setup_and_login(&mut admin).await;
    seed_codes(&pool).await;
    let (unit, employee, schedule) = clinic(&mut admin, &pool, &f, 10).await;
    let mut doctor = user_with_role(&mut admin, &f, "dokter", "doctor").await;
    let mut pharmacist = user_with_role(&mut admin, &f, "apoteker", "pharmacist").await;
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
    let mut drugs = Vec::new();
    for (code, name) in [("METF-500", "Metformin"), ("AMLO-5", "Amlodipin")] {
        drugs.push(
            post_ok(
                &mut admin,
                &format!("{base}/drugs"),
                json!({ "code": code, "name": name, "form": "tablet", "strength": "5 mg",
                        "unit": "tablet", "price": "500.00" }),
            )
            .await["id"]
                .as_str()
                .unwrap()
                .to_owned(),
        );
    }
    let codes = |drug: &str| format!("{base}/bpjs/codes/pharmacy/drug/{drug}");
    put(
        &mut admin,
        &codes(&drugs[0]),
        json!({ "code": "00012", "name": "METFORMIN 500 MG" }),
    )
    .await;

    // A visit with its SEP and two medicines handed over.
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
    .await;
    let today = visit["visit_date"].as_str().unwrap().to_owned();
    let visit = visit["id"].as_str().unwrap().to_owned();
    let v = |p: &str| format!("{base}/visits/{visit}/{p}");
    let referral = admin
        .get(&format!("{base}/bpjs/referrals?card=0001234567890"))
        .await
        .body["items"][0]
        .clone();
    let sep = post_ok(
        &mut admin,
        &v("sep"),
        json!({ "card_number": "0001234567890", "basis": "primary_referral",
                "referral_number": referral["number"], "referral_date": referral["date"],
                "referral_ppk": referral["from_code"], "diagnosis_code": "E11.9",
                "phone": "081200000001" }),
    )
    .await;
    post_ok(
        &mut doctor,
        &v("diagnoses"),
        json!({ "code": "E11.9", "kind": "primary" }),
    )
    .await;
    put(
        &mut doctor,
        &v("prescription"),
        json!({ "items": [
            { "drug_id": drugs[0], "dose": "1 tablet", "frequency": "2 x sehari",
              "route": "oral", "quantity": "60" },
            { "drug_id": drugs[1], "dose": "1 tablet", "frequency": "1 x 1",
              "route": "oral", "quantity": "30" }] }),
    )
    .await;
    put(&mut doctor, &v("note"), json!({ "subjective": "Kontrol" })).await;
    post_ok(&mut doctor, &v("note/sign"), json!({ "finish": true })).await;
    let work = format!("{base}/pharmacy/prescriptions");
    let rx = pharmacist.get(&work).await.body["items"][0]["prescription_id"].clone();
    let one = format!("{work}/{}", rx.as_str().unwrap());
    let claim = format!("{one}/bpjs-claim");
    let items = pharmacist.get(&one).await.body["prescription"]["items"].clone();
    post_ok(
        &mut pharmacist,
        &format!("{one}/review"),
        json!({ "administrative": true, "pharmaceutical": true, "clinical": true }),
    )
    .await;
    assert_eq!(pharmacist.get(&claim).await.body["available"], false);
    post_ok(
        &mut pharmacist,
        &format!("{one}/dispense"),
        json!({ "items": [
                    { "prescription_item_id": items[0]["id"], "quantity": "60" },
                    { "prescription_item_id": items[1]["id"], "quantity": "30" }],
                "received_by": "Lina Contoh", "receiver_relation": "patient",
                "counselled": true }),
    )
    .await;
    // Apotek Online is not set yet.
    assert_eq!(pharmacist.get(&claim).await.body["available"], false);
    put(
        &mut admin,
        &format!("{base}/bpjs/services/pharmacy"),
        json!({ "enabled": true, "base_url": format!("{gateway}/apotek"),
                "user_key": "kunci-pengguna", "ppk_code": "0301A001" }),
    )
    .await;
    let state = pharmacist.get(&claim).await.body;
    assert_eq!(state["available"], true);
    let medicines = state["medicines"].clone();
    assert_eq!(medicines[0]["chronic_quantity"], 46);
    assert_eq!(medicines[1]["chronic_quantity"], 23);

    let input = |first: i32| {
        json!({ "kind": "chronic", "repeatable": true,
                "items": [{ "id": medicines[0]["id"], "quantity": first },
                          { "id": medicines[1]["id"], "quantity": 23 }] })
    };
    assert_eq!(
        doctor.post(&claim, input(46)).await.status,
        StatusCode::FORBIDDEN
    );
    let res = pharmacist.post(&claim, input(61)).await;
    assert_eq!(res.body["error"]["code"], "bpjs.claim_quantity_invalid");
    let res = pharmacist.post(&claim, input(46)).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    let made = res.body["claim"].clone();
    assert_eq!(made["receipt_number"], "00001");
    // By name: Amlodipin has no code yet.
    assert_eq!(made["items"][0]["state"], "unmapped");
    assert_eq!(made["items"][1]["state"], "sent");
    assert_eq!(made["items"][1]["days"], 23);
    let header = sent(&mock, "sjpresep/v3/insert");
    assert_eq!(header[0]["REFASALSJP"], sep["number"]);
    assert_eq!(header[0]["KDJNSOBAT"], "2");
    assert_eq!(header[0]["iterasi"], "1");
    assert_eq!(header[0]["POLIRSP"], "INT");
    let medicine = &sent(&mock, "obatnonracikan/v3/insert")[0];
    assert_eq!(medicine["NOSJP"], made["claim_number"]);
    assert_eq!(medicine["KDOBT"], "00012");
    assert_eq!(medicine["SIGNA1OBT"], "2");
    assert_eq!(medicine["JMLOBT"], "46");

    // Once it has a code it is sent, and nothing goes twice.
    put(&mut admin, &codes(&drugs[1]), json!({ "code": "00034" })).await;
    let state = pharmacist.post(&claim, input(46)).await.body;
    assert_eq!(state["claim"]["items"][0]["state"], "sent");
    assert_eq!(sent(&mock, "sjpresep/v3/insert").len(), 1);
    assert_eq!(sent(&mock, "obatnonracikan/v3/insert").len(), 2);

    let list = pharmacist
        .get(&format!("{base}/bpjs/drug-claims?from={today}&to={today}"))
        .await
        .body;
    let entry = &list["items"][0];
    assert_eq!(entry["claim_number"], made["claim_number"]);
    assert_eq!(entry["amount"], "34500.00");
    assert_eq!(entry["repeated"], false);
    assert_eq!(entry["unsent"], 0);
    assert!(entry["runs_out_on"].as_str().unwrap() > today.as_str());

    // The one question asked with a body.
    let table = admin
        .get(&format!(
            "{base}/bpjs/lookups/pharmacy_prescriptions?drug_kind=2&from={today}&to={today}"
        ))
        .await
        .body;
    assert_eq!(table["columns"], json!(["NAMA", "NORESEP"]));
    assert_eq!(sent(&mock, "daftarresep")[0]["kdppk"], "0301A001");

    let gone = pharmacist
        .post(
            &format!("{claim}/delete"),
            json!({ "reason": "Salah jenis obat" }),
        )
        .await;
    assert_eq!(gone.status, StatusCode::OK, "{}", gone.body);
    assert!(gone.body["claim"].is_null());
    assert_eq!(sent(&mock, "hapusresep")[0]["noresep"], "00001");
    let res = pharmacist
        .post(&format!("{claim}/delete"), json!({ "reason": "Salah" }))
        .await;
    assert_eq!(res.body["error"]["code"], "bpjs.drug_claim_not_found");
}
