// SPDX-License-Identifier: AGPL-3.0-or-later
//! Radiology: examinations, orders and accession numbers, the worklist,
//! performing, reports and addenda, the PACS viewer link, the cashier and
//! the SATUSEHAT report, against a mock SATUSEHAT server. All patient data
//! here is made up.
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
async fn a_radiology_order_from_order_to_report(pool: PgPool) {
    let (app, router) = app(pool.clone()).await;
    let mut admin = Client::new(router);
    let f = setup_and_login(&mut admin).await;
    seed_codes(&pool).await;
    let (unit, doctor_employee, schedule) = clinic(&mut admin, &pool, &f, 10).await;
    let mut doctor = user_with_role(&mut admin, &f, "dokter", "doctor").await;
    let mut radiographer = user_with_role(&mut admin, &f, "radiografer", "radiographer").await;
    let mut radiologist = user_with_role(&mut admin, &f, "radiolog", "radiologist").await;
    let mut cashier = user_with_role(&mut admin, &f, "kasir", "cashier").await;
    let handlers = rosela_worker::outbox::Handlers::builtin();
    let (mock, bundles) = mock_satusehat().await;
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
    admin
        .send(
            "PUT",
            &format!("/api/v1/facilities/{f}/satusehat/settings"),
            Some(json!({ "enabled": true, "environment": "development",
                "auth_url": format!("{mock}/oauth2/v1"), "base_url": format!("{mock}/fhir-r4/v1"),
                "organization_id": "10000004", "client_id": "client-1", "client_secret": "rahasia" })),
            true,
        )
        .await;
    admin
        .send(
            "PUT",
            &format!("/api/v1/facilities/{f}/satusehat/locations/{unit}"),
            Some(json!({ "location_id": "b017aa54-f1df-4ec2-9d84-8823815d7228" })),
            true,
        )
        .await;

    // Examinations and the PACS viewer.
    let res = admin
        .post(
            &format!("/api/v1/facilities/{f}/tariffs"),
            json!({ "code": "RAD-THX", "name": "Foto toraks PA", "amount": "150000.00" }),
        )
        .await;
    let tariff = id(&res);
    let exams = format!("/api/v1/facilities/{f}/radiology/exams");
    let res = radiographer
        .post(
            &exams,
            json!({ "code": "THX-PA", "name": "Foto toraks PA", "modality": "DX", "body_part": "Toraks",
                    "loinc_code": "36643-5", "tariff_id": tariff }),
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.body);
    let thorax = id(&res);
    let res = radiographer
        .post(
            &exams,
            json!({ "code": "USG-ABD", "name": "USG abdomen", "modality": "US", "body_part": "Abdomen" }),
        )
        .await;
    let usg = id(&res);
    let settings = format!("/api/v1/facilities/{f}/radiology/settings");
    let res = radiographer
        .send(
            "PUT",
            &settings,
            Some(json!({ "viewer_url": "https://pacs.example/" })),
            true,
        )
        .await;
    assert_eq!(res.body["error"]["code"], "radiology.viewer_url_invalid");
    let res = radiographer
        .send(
            "PUT",
            &settings,
            Some(json!({ "viewer_url": "http://pacs.rs.local/viewer?accession={accession}" })),
            true,
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);

    // The doctor orders two examinations: two orders, two accession numbers.
    let res = admin
        .post(
            &format!("/api/v1/facilities/{f}/patients"),
            patient_body("3301010101010007", "Lina Contoh"),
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
    let res = radiographer
        .post(
            &v("radiology-orders"),
            json!({ "exam_ids": [thorax], "priority": "routine" }),
        )
        .await;
    assert_eq!(res.status, StatusCode::FORBIDDEN);
    let res = doctor
        .post(
            &v("radiology-orders"),
            json!({ "exam_ids": [thorax, usg], "priority": "routine", "clinical_note": "Batuk 3 minggu" }),
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.body);
    let made = res.body["items"].as_array().unwrap().clone();
    assert_eq!(made.len(), 2);
    assert_ne!(made[0]["number"], made[1]["number"]);
    assert!(made[0]["number"].as_str().unwrap().starts_with("RAD-"));
    let order = made[0]["id"].as_str().unwrap().to_owned();
    let accession = made[0]["number"].as_str().unwrap().to_owned();
    let other = made[1]["id"].as_str().unwrap().to_owned();
    assert!(made[0]["viewer_link"].is_null());

    // The visit finishes and reaches SATUSEHAT; the cashier charges the X-ray.
    doctor
        .post(
            &v("diagnoses"),
            json!({ "code": "J06.9", "kind": "primary" }),
        )
        .await;
    doctor
        .send(
            "PUT",
            &v("note"),
            Some(json!({ "subjective": "Batuk" })),
            true,
        )
        .await;
    let res = doctor
        .post(&v("note/sign"), json!({ "finish": true }))
        .await;
    assert_eq!(res.body["status"], "finished", "{}", res.body);
    rosela_worker::outbox::drain(&app, &handlers).await.unwrap();
    assert_eq!(bundles.lock().unwrap().len(), 1);
    let res = cashier.post(&v("invoice"), json!({})).await;
    let rad: Vec<&Value> = res.body["lines"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|l| l["kind"] == "radiology")
        .collect();
    assert_eq!(rad.len(), 1);
    assert_eq!(rad[0]["amount"], "150000.00");

    // The worklist of the DX modality.
    let base = format!("/api/v1/facilities/{f}/radiology/orders");
    let res = radiographer
        .get(&format!("{base}?status=ordered&modality=DX"))
        .await;
    let list = res.body["items"].as_array().unwrap();
    assert_eq!(list.len(), 1);
    assert_eq!(list[0]["number"], accession);
    assert_eq!(list[0]["birth_date"], "1972-03-14");

    // No report before the images; the radiographer performs.
    let one = format!("{base}/{order}");
    let report = |extra: Value| {
        let mut b = json!({ "findings": "Cor tidak membesar. Pulmo: infiltrat di lapang atas kanan.",
                            "impression": "Suspek TB paru" });
        b.as_object_mut()
            .unwrap()
            .extend(extra.as_object().unwrap().clone());
        b
    };
    let res = radiologist
        .post(&format!("{one}/report"), report(json!({})))
        .await;
    assert_eq!(res.body["error"]["code"], "radiology.not_performed");
    let res = radiographer
        .post(
            &format!("{one}/perform"),
            json!({ "study_instance_uid": "1.2.x" }),
        )
        .await;
    assert_eq!(res.body["error"]["code"], "radiology.uid_invalid");
    let res = radiographer
        .post(
            &format!("{one}/perform"),
            json!({ "study_instance_uid": "1.2.840.113619.2.55.3", "note": "Inspirasi cukup" }),
        )
        .await;
    assert_eq!(res.body["status"], "performed", "{}", res.body);
    assert_eq!(
        res.body["viewer_link"],
        format!("http://pacs.rs.local/viewer?accession={accession}")
    );

    // A radiographer does not report; the radiologist does.
    let res = radiographer
        .post(&format!("{one}/report"), report(json!({})))
        .await;
    assert_eq!(res.status, StatusCode::FORBIDDEN);
    let res = radiologist
        .post(&format!("{one}/report"), report(json!({})))
        .await;
    assert_eq!(res.body["status"], "reported", "{}", res.body);
    assert_eq!(res.body["report"]["impression"], "Suspek TB paru");
    rosela_worker::outbox::drain(&app, &handlers).await.unwrap();
    {
        let sent = bundles.lock().unwrap();
        assert_eq!(sent.len(), 2);
        let entries = sent[1]["entry"].as_array().unwrap();
        let kinds: Vec<&str> = entries
            .iter()
            .map(|e| e["resource"]["resourceType"].as_str().unwrap())
            .collect();
        assert_eq!(kinds, ["ServiceRequest", "Observation", "DiagnosticReport"]);
        assert_eq!(entries[0]["resource"]["identifier"][0]["value"], accession);
        assert_eq!(entries[2]["resource"]["conclusion"], "Suspek TB paru");
        assert_eq!(
            entries[2]["resource"]["category"][0]["coding"][0]["code"],
            "RAD"
        );
    }

    // An addendum needs a reason and is sent again as corrected.
    let res = radiologist
        .post(
            &format!("{one}/report"),
            report(json!({ "impression": "TB paru aktif" })),
        )
        .await;
    assert_eq!(
        res.body["error"]["code"],
        "radiology.addendum_reason_required"
    );
    let res = radiologist
        .post(
            &format!("{one}/report"),
            report(json!({ "impression": "TB paru aktif", "addendum_reason": "Dibandingkan foto lama" })),
        )
        .await;
    assert_eq!(res.body["report"]["impression"], "TB paru aktif");
    assert_eq!(
        res.body["earlier_reports"][0]["impression"],
        "Suspek TB paru"
    );
    rosela_worker::outbox::drain(&app, &handlers).await.unwrap();
    assert_eq!(
        bundles.lock().unwrap()[2]["entry"][2]["resource"]["status"],
        "corrected"
    );

    // A reported order stays; the other one is cancelled and no longer charged.
    let res = doctor
        .post(&format!("{one}/cancel"), json!({ "reason": "Salah" }))
        .await;
    assert_eq!(res.body["error"]["code"], "radiology.already_reported");
    let res = doctor
        .post(
            &format!("{base}/{other}/cancel"),
            json!({ "reason": "Pasien menolak" }),
        )
        .await;
    assert_eq!(res.body["status"], "cancelled", "{}", res.body);
    let rt = runtime_pool(&pool).await;
    assert!(
        sqlx::query("UPDATE radiology.report SET impression = 'x'")
            .execute(&rt)
            .await
            .is_err()
    );
}
