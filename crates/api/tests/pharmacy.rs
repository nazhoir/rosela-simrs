// SPDX-License-Identifier: AGPL-3.0-or-later
//! The outpatient pharmacy: the work list, the review (telaah resep) and
//! the handover. All patient data here is made up.
#![allow(clippy::unwrap_used)]

mod common;

use common::*;
use http::StatusCode;
use serde_json::{Value, json};
use sqlx::PgPool;

async fn drug(c: &mut Client, f: &str, code: &str, name: &str, price: &str) -> String {
    let res = c
        .post(
            &format!("/api/v1/facilities/{f}/drugs"),
            json!({ "code": code, "name": name, "form": "tablet", "strength": "500 mg",
                    "unit": "tablet", "price": price }),
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.body);
    res.body["id"].as_str().unwrap().to_owned()
}

#[sqlx::test(migrator = "rosela_db::MIGRATOR")]
async fn a_pharmacist_reviews_and_hands_over(pool: PgPool) {
    let (app, router) = app(pool.clone()).await;
    let mut admin = Client::new(router);
    let f = setup_and_login(&mut admin).await;
    seed_codes(&pool).await;
    let (unit, _doctor, schedule) = clinic(&mut admin, &pool, &f, 10).await;
    let res = admin
        .post(
            &format!("/api/v1/facilities/{f}/patients"),
            patient_body("3301010101010002", "Wulan Contoh"),
        )
        .await;
    let patient = res.body["id"].as_str().unwrap().to_owned();
    let res = admin
        .post(
            &format!("/api/v1/facilities/{f}/visits"),
            json!({ "patient_id": patient, "unit_id": unit, "schedule_id": schedule }),
        )
        .await;
    let visit = res.body["id"].as_str().unwrap().to_owned();
    let mut doctor = user_with_role(&mut admin, &f, "dokter", "doctor").await;
    let mut pharmacist = user_with_role(&mut admin, &f, "apoteker", "pharmacist").await;
    let para = drug(&mut admin, &f, "PARA-500", "Paracetamol", "350.00").await;
    let amox = drug(&mut admin, &f, "AMOX-500", "Amoxicillin", "1500.00").await;
    let mut events = app
        .events
        .subscribe_facility(f.parse().unwrap(), rosela_app::events::Topic::Pharmacy)
        .await
        .unwrap();

    // The doctor examines, prescribes and finishes.
    let v = |path: &str| format!("/api/v1/facilities/{f}/visits/{visit}/{path}");
    doctor
        .post(
            &format!("/api/v1/facilities/{f}/patients/{patient}/allergies"),
            json!({ "substance": "Ibuprofen" }),
        )
        .await;
    doctor
        .post(
            &v("diagnoses"),
            json!({ "code": "J06.9", "kind": "primary" }),
        )
        .await;
    let item = |id: &str, q: &str| json!({ "drug_id": id, "dose": "1 tablet", "frequency": "3 x 1", "route": "oral", "quantity": q });
    doctor
        .send(
            "PUT",
            &v("prescription"),
            Some(json!({ "items": [item(&para, "10"), item(&amox, "15")] })),
            true,
        )
        .await;
    doctor
        .send(
            "PUT",
            &v("note"),
            Some(json!({ "subjective": "Demam" })),
            true,
        )
        .await;
    let res = doctor
        .post(&v("note/sign"), json!({ "finish": true }))
        .await;
    assert_eq!(res.body["status"], "finished", "{}", res.body);
    let event = tokio::time::timeout(std::time::Duration::from_secs(5), events.next())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(event.name, "pharmacy.changed");
    assert_eq!(event.data["status"], "submitted");

    // The work list.
    let base = format!("/api/v1/facilities/{f}/pharmacy/prescriptions");
    let res = pharmacist.get(&base).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    let entry = &res.body["items"][0];
    assert_eq!(entry["status"], "submitted");
    assert_eq!(entry["patient_name"], "Wulan Contoh");
    assert_eq!(entry["item_count"], 2);
    let rx = entry["prescription_id"].as_str().unwrap().to_owned();
    let one = format!("{base}/{rx}");
    let res = pharmacist.get(&one).await;
    assert_eq!(res.body["allergies"][0]["substance"], "Ibuprofen");
    assert_eq!(res.body["diagnoses"][0]["code"], "J06.9");
    assert_eq!(
        res.body["prescription"]["items"].as_array().unwrap().len(),
        2
    );
    let items: Vec<String> = res.body["prescription"]["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| i["id"].as_str().unwrap().to_owned())
        .collect();
    let n: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM audit.event WHERE action = 'pharmacy.prescription.read'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(n, 1);

    // A doctor may look, not dispense.
    assert_eq!(doctor.get(&one).await.status, StatusCode::OK);
    let res = doctor
        .post(
            &format!("{one}/review"),
            json!({ "administrative": true, "pharmaceutical": true, "clinical": true }),
        )
        .await;
    assert_eq!(res.status, StatusCode::FORBIDDEN);

    // Handover needs the review first.
    let handover = |items: Value| {
        json!({ "items": items, "received_by": "Wulan Contoh", "receiver_relation": "patient",
                "counselled": true })
    };
    let all = |a: &str, b: &str| {
        json!([{ "prescription_item_id": items[0], "quantity": a },
               { "prescription_item_id": items[1], "quantity": b, "short_reason": "Stok tinggal 10" }])
    };
    let res = pharmacist
        .post(&format!("{one}/dispense"), handover(all("10", "15")))
        .await;
    assert_eq!(res.body["error"]["code"], "pharmacy.not_reviewed");

    // Every check must pass.
    let res = pharmacist
        .post(
            &format!("{one}/review"),
            json!({ "administrative": true, "pharmaceutical": true, "clinical": false }),
        )
        .await;
    assert_eq!(res.body["error"]["code"], "pharmacy.review_incomplete");
    assert_eq!(res.body["error"]["params"]["field"], "clinical");
    let res = pharmacist
        .post(
            &format!("{one}/review"),
            json!({ "administrative": true, "pharmaceutical": true, "clinical": true,
                    "note": "Alergi ibuprofen, paracetamol aman" }),
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    assert_eq!(res.body["entry"]["status"], "reviewed");
    assert_eq!(res.body["review"]["reviewer_name"], "apoteker");
    let res = pharmacist
        .post(
            &format!("{one}/review"),
            json!({ "administrative": true, "pharmaceutical": true, "clinical": true }),
        )
        .await;
    assert_eq!(res.body["error"]["code"], "pharmacy.status_changed");

    // What is handed over is checked against the prescription.
    let res = pharmacist
        .post(
            &format!("{one}/dispense"),
            handover(json!([{ "prescription_item_id": items[0], "quantity": "10" }])),
        )
        .await;
    assert_eq!(res.body["error"]["code"], "pharmacy.items_mismatch");
    let res = pharmacist
        .post(&format!("{one}/dispense"), handover(all("11", "15")))
        .await;
    assert_eq!(res.body["error"]["code"], "pharmacy.quantity_invalid");
    let res = pharmacist
        .post(
            &format!("{one}/dispense"),
            handover(
                json!([{ "prescription_item_id": items[0], "quantity": "10" },
                            { "prescription_item_id": items[1], "quantity": "10" }]),
            ),
        )
        .await;
    assert_eq!(res.body["error"]["code"], "pharmacy.short_reason_required");
    let mut body = handover(all("10", "10"));
    body["counselled"] = json!(false);
    let res = pharmacist.post(&format!("{one}/dispense"), body).await;
    assert_eq!(res.body["error"]["code"], "pharmacy.counselling_required");

    let res = pharmacist
        .post(&format!("{one}/dispense"), handover(all("10", "10")))
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    assert_eq!(res.body["entry"]["status"], "dispensed");
    let d = &res.body["dispense"];
    assert_eq!(d["received_by"], "Wulan Contoh");
    assert_eq!(d["items"][0]["quantity"], "10.00");
    assert_eq!(d["items"][0]["unit_price"], "350.00");
    assert_eq!(d["items"][0]["short_reason"], Value::Null);
    assert_eq!(d["items"][1]["quantity"], "10.00");
    assert_eq!(d["items"][1]["short_reason"], "Stok tinggal 10");

    // A later price change leaves what was handed over as it was.
    admin
        .send(
            "PUT",
            &format!("/api/v1/facilities/{f}/drugs/{para}"),
            Some(
                json!({ "code": "PARA-500", "name": "Paracetamol", "form": "tablet",
                         "unit": "tablet", "price": "500.00" }),
            ),
            true,
        )
        .await;
    let res = pharmacist.get(&one).await;
    assert_eq!(res.body["dispense"]["items"][0]["unit_price"], "350.00");
    let res = pharmacist
        .post(&format!("{one}/dispense"), handover(all("10", "10")))
        .await;
    assert_eq!(res.body["error"]["code"], "pharmacy.status_changed");

    let res = pharmacist.get(&format!("{base}?status=dispensed")).await;
    assert_eq!(res.body["items"].as_array().unwrap().len(), 1);
    let res = pharmacist.get(&format!("{base}?status=submitted")).await;
    assert!(res.body["items"].as_array().unwrap().is_empty());
}
