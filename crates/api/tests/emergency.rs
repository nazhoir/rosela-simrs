// SPDX-License-Identifier: AGPL-3.0-or-later
//! The emergency department: arrivals (also of unidentified patients),
//! triage, the board, dispositions and the emergency Encounter sent to a
//! mock SATUSEHAT server. All patient data here is made up.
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
async fn an_emergency_visit_from_arrival_to_disposition(pool: PgPool) {
    let (app, router) = app(pool.clone()).await;
    let mut admin = Client::new(router);
    let f = setup_and_login(&mut admin).await;
    seed_codes(&pool).await;
    let (clinic_unit, doctor_employee, _) = clinic(&mut admin, &pool, &f, 10).await;
    let mut doctor = user_with_role(&mut admin, &f, "dokter", "doctor").await;
    let mut nurse = user_with_role(&mut admin, &f, "perawat", "nurse").await;
    let handlers = rosela_worker::outbox::Handlers::builtin();
    let (mock, bundles) = mock_satusehat().await;
    let res = admin
        .post(
            &format!("/api/v1/facilities/{f}/units"),
            json!({ "code": "IGD", "name": "Instalasi Gawat Darurat", "kind": "emergency", "queue_prefix": "IGD" }),
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.body);
    let igd = id(&res);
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
            &format!("/api/v1/facilities/{f}/satusehat/locations/{igd}"),
            Some(json!({ "location_id": "c017aa54-f1df-4ec2-9d84-8823815d7228" })),
            true,
        )
        .await;
    let res = admin
        .post(
            &format!("/api/v1/facilities/{f}/patients"),
            patient_body("3301010101010007", "Lina Contoh"),
        )
        .await;
    let known = id(&res);
    let arrivals = format!("/api/v1/facilities/{f}/emergency/arrivals");

    // Only an emergency unit takes arrivals; exactly one kind of patient.
    let res = nurse
        .post(
            &arrivals,
            json!({ "unit_id": clinic_unit, "patient_id": known, "arrival_mode": "walk_in",
                    "case_kind": "non_trauma", "chief_complaint": "Sesak napas" }),
        )
        .await;
    assert_eq!(res.body["error"]["code"], "emergency.unit_not_emergency");
    let res = nurse
        .post(
            &arrivals,
            json!({ "unit_id": igd, "arrival_mode": "walk_in", "case_kind": "trauma",
                    "chief_complaint": "Luka" }),
        )
        .await;
    assert_eq!(
        res.body["error"]["code"],
        "emergency.patient_or_unidentified"
    );

    // An unconscious patient without identity, brought by ambulance.
    let res = nurse
        .post(
            &arrivals,
            json!({ "unit_id": igd, "unidentified": { "sex": "male", "estimated_age": 40 },
                    "arrival_mode": "ambulance", "brought_by": "Petugas ambulans",
                    "case_kind": "trauma", "chief_complaint": "Tidak sadar setelah kecelakaan" }),
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.body);
    assert_eq!(res.body["unidentified"], true);
    assert_eq!(res.body["visit"]["queue_code"], "IGD-001");
    assert_eq!(
        res.body["visit"]["patient_name"],
        "Pasien tanpa identitas IGD-001"
    );
    assert!(res.body["triage_level"].is_null());
    let unknown = res.body["visit"]["id"].as_str().unwrap().to_owned();

    // A referred patient needs the referring facility.
    let body = |extra: Value| {
        let mut b = json!({ "unit_id": igd, "patient_id": known, "arrival_mode": "referral",
                            "case_kind": "non_trauma", "chief_complaint": "Sesak napas" });
        b.as_object_mut()
            .unwrap()
            .extend(extra.as_object().unwrap().clone());
        b
    };
    let res = nurse.post(&arrivals, body(json!({}))).await;
    assert_eq!(
        res.body["error"]["code"],
        "emergency.referred_from_required"
    );
    let res = nurse
        .post(
            &arrivals,
            body(json!({ "referred_from": "Puskesmas Contoh" })),
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.body);
    let referred = res.body["visit"]["id"].as_str().unwrap().to_owned();
    let res = nurse
        .post(
            &arrivals,
            body(json!({ "referred_from": "Puskesmas Contoh" })),
        )
        .await;
    assert_eq!(res.body["error"]["code"], "visit.already_registered");

    // Triage: the latest level counts, every entry stays.
    let ev = |visit: &str, p: &str| format!("/api/v1/facilities/{f}/emergency/visits/{visit}/{p}");
    let res = nurse
        .post(&ev(&unknown, "triage"), json!({ "level": 6 }))
        .await;
    assert_eq!(res.body["error"]["code"], "emergency.triage_level_invalid");
    let res = nurse
        .post(&ev(&referred, "triage"), json!({ "level": 4 }))
        .await;
    assert_eq!(res.body["visit"]["status"], "ready", "{}", res.body);
    assert_eq!(res.body["target_minutes"], 60);
    nurse
        .post(&ev(&unknown, "triage"), json!({ "level": 2 }))
        .await;
    let res = nurse
        .post(
            &ev(&unknown, "triage"),
            json!({ "level": 1, "note": "GCS 6, tekanan darah turun" }),
        )
        .await;
    assert_eq!(res.body["triage_level"], 1);
    assert_eq!(res.body["triages"].as_array().unwrap().len(), 2);
    assert_eq!(res.body["triages"][0]["level"], 1);
    assert_eq!(res.body["overdue"], true);

    // The board: most urgent first.
    let board = format!("/api/v1/facilities/{f}/emergency/board");
    let res = doctor.get(&board).await;
    let items = res.body["items"].as_array().unwrap();
    assert_eq!(items.len(), 2);
    assert_eq!(items[0]["visit"]["id"], unknown.as_str());
    assert_eq!(items[1]["visit"]["id"], referred.as_str());

    // The record is the usual one, but only a disposition ends the visit.
    let v = |visit: &str, p: &str| format!("/api/v1/facilities/{f}/visits/{visit}/{p}");
    doctor
        .post(
            &v(&referred, "diagnoses"),
            json!({ "code": "J06.9", "kind": "primary" }),
        )
        .await;
    doctor
        .send(
            "PUT",
            &v(&referred, "note"),
            Some(json!({ "subjective": "Sesak sejak pagi" })),
            true,
        )
        .await;
    let res = doctor
        .post(&v(&referred, "note/sign"), json!({ "finish": true }))
        .await;
    assert_eq!(res.body["error"]["code"], "emergency.disposition_required");

    // Disposition: by a doctor, with what each kind needs.
    let res = nurse
        .post(
            &ev(&referred, "disposition"),
            json!({ "disposition": "discharged" }),
        )
        .await;
    assert_eq!(res.status, StatusCode::FORBIDDEN);
    let res = doctor
        .post(
            &ev(&referred, "disposition"),
            json!({ "disposition": "referred", "destination": "RSUD Contoh" }),
        )
        .await;
    assert_eq!(res.body["error"]["code"], "emergency.reason_required");
    let res = doctor
        .post(
            &ev(&referred, "disposition"),
            json!({ "disposition": "referred", "destination": "RSUD Contoh",
                    "reason": "Perlu ICU, ruang penuh" }),
        )
        .await;
    assert_eq!(res.body["error"]["code"], "emergency.practitioner_required");
    let res = doctor
        .post(
            &ev(&referred, "disposition"),
            json!({ "disposition": "referred", "destination": "RSUD Contoh",
                    "reason": "Perlu ICU, ruang penuh", "practitioner_id": doctor_employee }),
        )
        .await;
    assert_eq!(res.body["disposition"], "referred", "{}", res.body);
    assert_eq!(res.body["visit"]["status"], "finished");
    assert!(!res.body["visit"]["exam_started_at"].is_null());
    let res = doctor
        .post(
            &ev(&referred, "disposition"),
            json!({ "disposition": "discharged" }),
        )
        .await;
    assert_eq!(res.body["error"]["code"], "emergency.disposition_recorded");

    let res = doctor
        .post(
            &ev(&unknown, "disposition"),
            json!({ "disposition": "died", "practitioner_id": doctor_employee }),
        )
        .await;
    assert_eq!(
        res.body["error"]["code"],
        "emergency.time_of_death_required"
    );
    let res = doctor
        .post(
            &ev(&unknown, "disposition"),
            json!({ "disposition": "died", "practitioner_id": doctor_employee,
                    "time_of_death": "2026-01-01T03:00:00Z" }),
        )
        .await;
    assert_eq!(res.body["error"]["code"], "emr.primary_diagnosis_required");
    doctor
        .post(
            &v(&unknown, "diagnoses"),
            json!({ "code": "J06.9", "kind": "primary" }),
        )
        .await;
    let res = doctor
        .post(
            &ev(&unknown, "disposition"),
            json!({ "disposition": "died", "practitioner_id": doctor_employee,
                    "time_of_death": "2026-01-01T03:00:00Z" }),
        )
        .await;
    assert_eq!(res.body["disposition"], "died", "{}", res.body);
    assert_eq!(res.body["time_of_death"], "2026-01-01T03:00:00Z");

    // SATUSEHAT gets an emergency Encounter with the discharge disposition.
    rosela_worker::outbox::drain(&app, &handlers).await.unwrap();
    let res = admin
        .get(&format!("/api/v1/facilities/{f}/satusehat/submissions"))
        .await;
    let problems: Vec<&Value> = res.body["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| &s["problem"])
        .collect();
    // The unidentified patient has no NIK yet, so is not sent.
    assert!(
        problems.contains(&&json!("patient_without_nik")),
        "{}",
        res.body
    );
    {
        let sent = bundles.lock().unwrap();
        let enc = sent
            .iter()
            .map(|b| &b["entry"][0]["resource"])
            .find(|r| r["identifier"][0]["value"] == referred.as_str())
            .expect("the referred visit was sent");
        assert_eq!(enc["class"]["code"], "EMER");
        assert_eq!(
            enc["hospitalization"]["dischargeDisposition"]["coding"][0]["code"],
            "other-hcf"
        );
    }

    // The board keeps those who left only on request.
    let res = doctor.get(&board).await;
    assert_eq!(res.body["items"].as_array().unwrap().len(), 0);
    let res = doctor.get(&format!("{board}?recent=true")).await;
    assert_eq!(res.body["items"].as_array().unwrap().len(), 2);
}

#[sqlx::test(migrator = "rosela_db::MIGRATOR")]
async fn a_patient_who_left_unseen(pool: PgPool) {
    let (_app, router) = app(pool.clone()).await;
    let mut admin = Client::new(router);
    let f = setup_and_login(&mut admin).await;
    let mut doctor = user_with_role(&mut admin, &f, "dokter", "doctor").await;
    let res = admin
        .post(
            &format!("/api/v1/facilities/{f}/units"),
            json!({ "code": "IGD", "name": "Instalasi Gawat Darurat", "kind": "emergency" }),
        )
        .await;
    let igd = id(&res);
    let res = admin
        .post(
            &format!("/api/v1/facilities/{f}/patients"),
            patient_body("3301010101010006", "Budi Contoh"),
        )
        .await;
    let patient = id(&res);
    let res = admin
        .post(
            &format!("/api/v1/facilities/{f}/emergency/arrivals"),
            json!({ "unit_id": igd, "patient_id": patient, "arrival_mode": "walk_in",
                    "case_kind": "non_trauma", "chief_complaint": "Demam" }),
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.body);
    assert_eq!(res.body["visit"]["queue_code"], "IGD-001");
    let visit = res.body["visit"]["id"].as_str().unwrap().to_owned();
    let res = doctor
        .post(
            &format!("/api/v1/facilities/{f}/emergency/visits/{visit}/disposition"),
            json!({ "disposition": "left_unseen", "note": "Tidak ada saat dipanggil" }),
        )
        .await;
    assert_eq!(res.body["disposition"], "left_unseen", "{}", res.body);
    assert_eq!(res.body["visit"]["status"], "finished");
    assert!(res.body["visit"]["exam_started_at"].is_null());
}
