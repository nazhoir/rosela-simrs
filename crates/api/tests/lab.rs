// SPDX-License-Identifier: AGPL-3.0-or-later
//! The laboratory: tests, ordering, collection, results, validation,
//! corrections, the cashier and the SATUSEHAT report, against a mock
//! SATUSEHAT server. All patient data here is made up.
#![allow(clippy::unwrap_used)]

mod common;

use axum::response::IntoResponse;
use axum::routing::{get, post};
use axum::{Json, Router};
use common::*;
use http::StatusCode;
use serde_json::{Value, json};
use sqlx::PgPool;
use std::sync::{Arc, Mutex};

async fn mock_satusehat() -> (String, Arc<Mutex<Vec<Value>>>) {
    let bundles = Arc::new(Mutex::new(Vec::new()));
    let b = bundles.clone();
    let app = Router::new()
        .route(
            "/oauth2/v1/accesstoken",
            post(|| async { Json(json!({ "access_token": "tok", "expires_in": "3599" })) }),
        )
        .route(
            "/fhir-r4/v1/Patient",
            get(|| async { Json(json!({ "entry": [{ "resource": { "id": "P02478375538" } }] })) }),
        )
        .route(
            "/fhir-r4/v1/Practitioner",
            get(|| async { Json(json!({ "entry": [{ "resource": { "id": "N10000001" } }] })) }),
        )
        .route(
            "/fhir-r4/v1",
            post(move |Json(bundle): Json<Value>| {
                let b = b.clone();
                async move {
                    let entry: Vec<Value> = bundle["entry"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .enumerate()
                        .map(|(i, e)| {
                            json!({ "response": { "status": "201 Created",
                                "resourceType": e["resource"]["resourceType"],
                                "resourceID": format!("id-{i}") } })
                        })
                        .collect();
                    b.lock().unwrap().push(bundle);
                    Json(json!({ "resourceType": "Bundle", "type": "transaction-response", "entry": entry }))
                        .into_response()
                }
            }),
        );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    (format!("http://{addr}"), bundles)
}

fn id(res: &Res) -> String {
    res.body["id"].as_str().unwrap().to_owned()
}

#[sqlx::test(migrator = "rosela_db::MIGRATOR")]
async fn a_lab_order_from_order_to_report(pool: PgPool) {
    let (app, router) = app(pool.clone()).await;
    let mut admin = Client::new(router);
    let f = setup_and_login(&mut admin).await;
    seed_codes(&pool).await;
    let (unit, doctor_employee, schedule) = clinic(&mut admin, &pool, &f, 10).await;
    let mut doctor = user_with_role(&mut admin, &f, "dokter", "doctor").await;
    let mut analyst = user_with_role(&mut admin, &f, "analis", "lab_analyst").await;
    let mut cashier = user_with_role(&mut admin, &f, "kasir", "cashier").await;
    let handlers = rosela_worker::outbox::Handlers::builtin();
    let (mock, bundles) = mock_satusehat().await;

    // SATUSEHAT on, with the polyclinic's Location and the doctor's NIK.
    admin
        .send(
            "PUT",
            &format!("/api/v1/facilities/{f}/employees/{doctor_employee}"),
            Some(
                json!({ "full_name": "dr. Contoh Dokter, Sp.PD", "profession": "Dokter",
                         "practitioner_kind": "specialist", "nik": "3301010101800009",
                         "is_active": true }),
            ),
            true,
        )
        .await;
    let res = admin
        .send(
            "PUT",
            &format!("/api/v1/facilities/{f}/satusehat/settings"),
            Some(json!({ "enabled": true, "environment": "development",
                "auth_url": format!("{mock}/oauth2/v1"), "base_url": format!("{mock}/fhir-r4/v1"),
                "organization_id": "10000004", "client_id": "client-1", "client_secret": "rahasia" })),
            true,
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    admin
        .send(
            "PUT",
            &format!("/api/v1/facilities/{f}/satusehat/locations/{unit}"),
            Some(json!({ "location_id": "b017aa54-f1df-4ec2-9d84-8823815d7228" })),
            true,
        )
        .await;

    // The test list, with a tariff for haemoglobin.
    let res = admin
        .post(
            &format!("/api/v1/facilities/{f}/tariffs"),
            json!({ "code": "LAB-HB", "name": "Pemeriksaan hemoglobin", "amount": "30000.00" }),
        )
        .await;
    let tariff = id(&res);
    let tests = format!("/api/v1/facilities/{f}/lab/tests");
    let res = analyst
        .post(
            &tests,
            json!({ "code": "HB", "name": "Hemoglobin", "section": "Hematologi", "specimen": "whole_blood",
                    "value_type": "numeric", "unit": "g/dL", "reference_low": "12", "reference_high": "16",
                    "critical_low": "13", "loinc_code": "718-7", "tariff_id": tariff }),
        )
        .await;
    assert_eq!(res.body["error"]["code"], "lab.range_invalid");
    let res = analyst
        .post(
            &tests,
            json!({ "code": "HB", "name": "Hemoglobin", "section": "Hematologi", "specimen": "whole_blood",
                    "value_type": "numeric", "unit": "g/dL", "reference_low": "12", "reference_high": "16",
                    "critical_low": "7", "critical_high": "20", "loinc_code": "718-7", "tariff_id": tariff }),
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.body);
    let hb = id(&res);
    let res = analyst
        .post(
            &tests,
            json!({ "code": "PROT-U", "name": "Protein urin", "section": "Urinalisis", "specimen": "urine",
                    "value_type": "text", "reference_text": "Negatif" }),
        )
        .await;
    let protein = id(&res);

    // A patient sees the doctor, who orders both tests.
    let res = admin
        .post(
            &format!("/api/v1/facilities/{f}/patients"),
            patient_body("3301010101010005", "Ratna Contoh"),
        )
        .await;
    let patient = id(&res);
    let res = admin
        .post(
            &format!("/api/v1/facilities/{f}/visits"),
            json!({ "patient_id": patient, "unit_id": unit, "schedule_id": schedule }),
        )
        .await;
    let visit = id(&res);
    let v = |p: &str| format!("/api/v1/facilities/{f}/visits/{visit}/{p}");
    let res = analyst
        .post(
            &v("lab-orders"),
            json!({ "test_ids": [hb], "priority": "routine" }),
        )
        .await;
    assert_eq!(res.status, StatusCode::FORBIDDEN);
    let res = doctor
        .post(
            &v("lab-orders"),
            json!({ "test_ids": [hb, hb], "priority": "routine" }),
        )
        .await;
    assert_eq!(res.body["error"]["code"], "lab.duplicate_test");
    let res = doctor
        .post(
            &v("lab-orders"),
            json!({ "test_ids": [hb, protein], "priority": "urgent", "clinical_note": "Suspek anemia" }),
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.body);
    assert!(
        res.body["entry"]["number"]
            .as_str()
            .unwrap()
            .starts_with("LAB-")
    );
    let order = res.body["entry"]["id"].as_str().unwrap().to_owned();
    let items: Vec<String> = res.body["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| i["id"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(res.body["items"][0]["reference"], "12 - 16");

    // The doctor finishes; the visit reaches SATUSEHAT.
    doctor
        .post(&v("diagnoses"), json!({ "code": "I10", "kind": "primary" }))
        .await;
    doctor
        .send(
            "PUT",
            &v("note"),
            Some(json!({ "subjective": "Lemas" })),
            true,
        )
        .await;
    let res = doctor
        .post(&v("note/sign"), json!({ "finish": true }))
        .await;
    assert_eq!(res.body["status"], "finished", "{}", res.body);
    rosela_worker::outbox::drain(&app, &handlers).await.unwrap();
    assert_eq!(bundles.lock().unwrap().len(), 1);

    // The cashier charges the test with a tariff.
    let res = cashier.post(&v("invoice"), json!({})).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    let lab_line = res.body["lines"]
        .as_array()
        .unwrap()
        .iter()
        .find(|l| l["kind"] == "laboratory")
        .cloned()
        .unwrap();
    assert_eq!(lab_line["amount"], "30000.00");

    // The laboratory: no results before the specimen.
    let base = format!("/api/v1/facilities/{f}/lab/orders");
    let res = analyst.get(&base).await;
    assert_eq!(res.body["items"][0]["status"], "ordered");
    assert_eq!(res.body["items"][0]["priority"], "urgent");
    let one = format!("{base}/{order}");
    let results = |values: Value| json!({ "items": values });
    let res = analyst
        .send(
            "PUT",
            &format!("{one}/results"),
            Some(results(
                json!([{ "order_item_id": items[0], "value": "13" }]),
            )),
            true,
        )
        .await;
    assert_eq!(res.body["error"]["code"], "lab.not_collected");
    let res = analyst.post(&format!("{one}/collect"), json!({})).await;
    assert_eq!(res.body["entry"]["status"], "collected", "{}", res.body);
    let res = analyst
        .send(
            "PUT",
            &format!("{one}/results"),
            Some(results(
                json!([{ "order_item_id": items[0], "value": "6,5" }]),
            )),
            true,
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    assert_eq!(res.body["entry"]["status"], "collected");
    assert_eq!(res.body["items"][0]["result"]["flag"], "critical_low");
    assert_eq!(res.body["items"][0]["result"]["value_numeric"], "6.5");
    let res = analyst
        .send(
            "PUT",
            &format!("{one}/results"),
            Some(results(
                json!([{ "order_item_id": items[0], "value": "abc" }]),
            )),
            true,
        )
        .await;
    assert_eq!(res.body["error"]["code"], "lab.value_not_numeric");

    // The doctor sees no unvalidated value.
    let res = doctor.get(&v("lab-orders")).await;
    assert!(res.body["items"][0]["items"][0]["result"].is_null());

    let res = analyst
        .send(
            "PUT",
            &format!("{one}/results"),
            Some(results(
                json!([{ "order_item_id": items[1], "value": "Positif 1", "abnormal": true }]),
            )),
            true,
        )
        .await;
    assert_eq!(res.body["entry"]["status"], "resulted");
    assert_eq!(res.body["items"][1]["result"]["flag"], "abnormal");

    // An analyst cannot release; the doctor does.
    let res = analyst.post(&format!("{one}/validate"), json!({})).await;
    assert_eq!(res.status, StatusCode::FORBIDDEN);
    let res = doctor
        .post(
            &format!("{one}/validate"),
            json!({ "conclusion": "Anemia berat, segera tindak lanjut" }),
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    assert_eq!(res.body["entry"]["status"], "validated");
    assert_eq!(res.body["has_critical"], true);
    let res = doctor.get(&v("lab-orders")).await;
    assert_eq!(
        res.body["items"][0]["items"][0]["result"]["value_numeric"],
        "6.5"
    );

    // The report goes to SATUSEHAT against the visit's Encounter.
    rosela_worker::outbox::drain(&app, &handlers).await.unwrap();
    {
        let sent = bundles.lock().unwrap();
        assert_eq!(sent.len(), 2);
        let entries = sent[1]["entry"].as_array().unwrap();
        let kinds: Vec<&str> = entries
            .iter()
            .map(|e| e["resource"]["resourceType"].as_str().unwrap())
            .collect();
        assert_eq!(
            kinds,
            [
                "ServiceRequest",
                "Specimen",
                "Observation",
                "Observation",
                "DiagnosticReport"
            ]
        );
        assert_eq!(
            entries[2]["resource"]["interpretation"][0]["coding"][0]["code"],
            "LL"
        );
        assert_eq!(entries[3]["resource"]["valueString"], "Positif 1");
        assert!(
            entries[4]["resource"]["encounter"]["reference"]
                .as_str()
                .unwrap()
                .starts_with("Encounter/")
        );
        assert_eq!(entries[4]["resource"]["status"], "final");
    }

    // A released value changes only as a correction, kept beside the old one.
    let fix = json!([{ "order_item_id": items[0], "value": "9.5" }]);
    let res = analyst
        .send(
            "PUT",
            &format!("{one}/results"),
            Some(results(fix.clone())),
            true,
        )
        .await;
    assert_eq!(res.body["error"]["code"], "lab.correction_reason_required");
    let res = analyst
        .send(
            "PUT",
            &format!("{one}/results"),
            Some(json!({ "items": fix, "correction_reason": "Sampel lisis, diulang" })),
            true,
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    assert_eq!(res.body["items"][0]["result"]["flag"], "low");
    assert_eq!(
        res.body["items"][0]["replaced"].as_array().unwrap().len(),
        1
    );
    rosela_worker::outbox::drain(&app, &handlers).await.unwrap();
    assert_eq!(
        bundles.lock().unwrap()[2]["entry"][4]["resource"]["status"],
        "corrected"
    );

    // A released order cannot be cancelled, and results are never changed in place.
    let res = doctor
        .post(
            &format!("{one}/cancel"),
            json!({ "reason": "Salah pasien" }),
        )
        .await;
    assert_eq!(res.body["error"]["code"], "lab.already_validated");
    let rt = runtime_pool(&pool).await;
    assert!(
        sqlx::query("UPDATE lab.result SET flag = 'normal'")
            .execute(&rt)
            .await
            .is_err()
    );
}

#[sqlx::test(migrator = "rosela_db::MIGRATOR")]
async fn a_cancelled_order_is_not_charged(pool: PgPool) {
    let (_app, router) = app(pool.clone()).await;
    let mut admin = Client::new(router);
    let f = setup_and_login(&mut admin).await;
    let (unit, _d, schedule) = clinic(&mut admin, &pool, &f, 10).await;
    let mut doctor = user_with_role(&mut admin, &f, "dokter", "doctor").await;
    let res = admin
        .post(
            &format!("/api/v1/facilities/{f}/lab/tests"),
            json!({ "code": "GDS", "name": "Gula darah sewaktu", "section": "Kimia klinik",
                    "specimen": "serum", "value_type": "numeric", "unit": "mg/dL", "reference_high": "200" }),
        )
        .await;
    let test = id(&res);
    let res = admin
        .post(
            &format!("/api/v1/facilities/{f}/patients"),
            patient_body("3301010101010006", "Tono Contoh"),
        )
        .await;
    let patient = id(&res);
    let res = admin
        .post(
            &format!("/api/v1/facilities/{f}/visits"),
            json!({ "patient_id": patient, "unit_id": unit, "schedule_id": schedule }),
        )
        .await;
    let visit = id(&res);
    let res = doctor
        .post(
            &format!("/api/v1/facilities/{f}/visits/{visit}/lab-orders"),
            json!({ "test_ids": [test], "priority": "routine" }),
        )
        .await;
    let order = res.body["entry"]["id"].as_str().unwrap().to_owned();
    let res = doctor
        .post(
            &format!("/api/v1/facilities/{f}/lab/orders/{order}/cancel"),
            json!({ "reason": "Pasien menolak" }),
        )
        .await;
    assert_eq!(res.body["entry"]["status"], "cancelled", "{}", res.body);
    assert_eq!(res.body["cancelled_reason"], "Pasien menolak");
    let n: i64 =
        sqlx::query_scalar("SELECT count(*) FROM audit.event WHERE action = 'lab.order.cancel'")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(n, 1);
}
