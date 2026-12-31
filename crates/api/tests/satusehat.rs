// SPDX-License-Identifier: AGPL-3.0-or-later
//! SATUSEHAT for outpatients, against a mock SATUSEHAT server: settings,
//! queueing on finish, resolving ids by NIK, the bundle, problems a person
//! must fix, and retries. All patient data here is made up.
#![allow(clippy::unwrap_used)]

mod common;

use axum::routing::{get, post};
use axum::{Json, Router};
use common::*;
use http::StatusCode;
use serde_json::{Value, json};
use sqlx::PgPool;
use std::sync::{Arc, Mutex};

#[derive(Default)]
struct Mock {
    /// Access tokens given out.
    tokens: usize,
    bundles: Vec<Value>,
    down: bool,
}

async fn mock_satusehat() -> (String, Arc<Mutex<Mock>>) {
    let state = Arc::new(Mutex::new(Mock::default()));
    let b = state.clone();
    let t = state.clone();
    let app = Router::new()
        .route(
            "/oauth2/v1/accesstoken",
            post(move || async move {
                t.lock().unwrap().tokens += 1;
                Json(json!({ "access_token": "tok", "expires_in": "3599" }))
            }),
        )
        .route(
            "/fhir-r4/v1/Patient",
            get(|q: axum::extract::RawQuery| async move {
                let q = q.0.unwrap_or_default();
                if q.contains("3301010101010004") {
                    Json(json!({ "entry": [{ "resource": { "id": "P02478375538" } }] }))
                } else {
                    Json(json!({ "total": 0, "entry": [] }))
                }
            }),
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
                    let mut m = b.lock().unwrap();
                    if m.down {
                        return (StatusCode::SERVICE_UNAVAILABLE, Json(json!({}))).into_response();
                    }
                    let entry: Vec<Value> = bundle["entry"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .enumerate()
                        .map(|(i, e)| {
                            json!({ "response": {
                                "status": "201 Created",
                                "resourceType": e["resource"]["resourceType"],
                                "resourceID": format!("id-{i}")
                            } })
                        })
                        .collect();
                    m.bundles.push(bundle);
                    Json(json!({ "resourceType": "Bundle", "type": "transaction-response", "entry": entry }))
                        .into_response()
                }
            }),
        );
    let addr = serve(app).await;
    (addr, state)
}

use axum::response::IntoResponse;

#[sqlx::test(migrator = "rosela_db::MIGRATOR")]
async fn finished_visits_reach_satusehat(pool: PgPool) {
    let (app, router) = app(pool.clone()).await;
    let mut admin = Client::new(router);
    let f = setup_and_login(&mut admin).await;
    seed_codes(&pool).await;
    let (unit, doctor_employee, schedule) = clinic(&mut admin, &pool, &f, 10).await;
    let mut doctor = user_with_role(&mut admin, &f, "dokter", "doctor").await;
    let (mock, state) = mock_satusehat().await;
    let handlers = rosela_worker::outbox::Handlers::builtin();

    // The doctor's NIK, so SATUSEHAT can find the practitioner.
    let res = admin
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
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);

    let settings = format!("/api/v1/facilities/{f}/satusehat/settings");
    let body = |url: &str| {
        json!({ "enabled": true, "environment": "development",
                "auth_url": format!("{url}/oauth2/v1"), "base_url": format!("{url}/fhir-r4/v1"),
                "organization_id": "10000004", "client_id": "client-1",
                "client_secret": "rahasia-sekali" })
    };
    let res = admin
        .send(
            "PUT",
            &settings,
            Some(body("http://satusehat.example")),
            true,
        )
        .await;
    assert_eq!(res.body["error"]["code"], "satusehat.url_invalid");
    let res = admin.send("PUT", &settings, Some(body(&mock)), true).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    assert_eq!(res.body["has_secret"], true);
    assert!(!res.body.to_string().contains("rahasia-sekali"));
    let stored: Vec<u8> =
        sqlx::query_scalar("SELECT client_secret FROM integration.satusehat_setting")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert!(!String::from_utf8_lossy(&stored).contains("rahasia"));
    // Saving without a secret keeps the stored one.
    let mut keep = body(&mock);
    keep["client_secret"] = Value::Null;
    let res = admin.send("PUT", &settings, Some(keep), true).await;
    assert_eq!(res.body["has_secret"], true);
    let res = admin
        .post(
            &format!("/api/v1/facilities/{f}/satusehat/check"),
            json!({}),
        )
        .await;
    assert_eq!(res.body["ok"], true, "{}", res.body);

    // A doctor can see nothing of it.
    assert_eq!(doctor.get(&settings).await.status, StatusCode::FORBIDDEN);

    async fn visit_for(
        admin: &mut Client,
        doctor: &mut Client,
        f: &str,
        unit: &str,
        schedule: &str,
        patient: Value,
    ) -> String {
        let res = admin
            .post(&format!("/api/v1/facilities/{f}/patients"), patient)
            .await;
        assert_eq!(res.status, StatusCode::CREATED, "{}", res.body);
        let patient = res.body["id"].as_str().unwrap().to_owned();
        let res = admin
            .post(
                &format!("/api/v1/facilities/{f}/visits"),
                json!({ "patient_id": patient, "unit_id": unit, "schedule_id": schedule }),
            )
            .await;
        let visit = res.body["id"].as_str().unwrap().to_owned();
        let v = |p: &str| format!("/api/v1/facilities/{f}/visits/{visit}/{p}");
        doctor
            .post(
                &v("vitals"),
                json!({ "systolic": 130, "diastolic": 85, "pulse": 88, "temperature": "36.8" }),
            )
            .await;
        doctor
            .post(&v("diagnoses"), json!({ "code": "I10", "kind": "primary" }))
            .await;
        doctor
            .send(
                "PUT",
                &v("note"),
                Some(json!({ "subjective": "Pusing" })),
                true,
            )
            .await;
        let res = doctor
            .post(&v("note/sign"), json!({ "finish": true }))
            .await;
        assert_eq!(res.body["status"], "finished", "{}", res.body);
        visit
    }

    let visit = visit_for(
        &mut admin,
        &mut doctor,
        &f,
        &unit,
        &schedule,
        patient_body("3301010101010004", "Dewi Contoh"),
    )
    .await;
    let list = format!("/api/v1/facilities/{f}/satusehat/submissions");
    let res = admin.get(&list).await;
    assert_eq!(res.body["items"][0]["status"], "queued", "{}", res.body);

    // No Location for the polyclinic yet: a person has to fix it.
    rosela_worker::outbox::drain(&app, &handlers).await.unwrap();
    let res = admin.get(&list).await;
    assert_eq!(res.body["items"][0]["status"], "failed");
    assert_eq!(res.body["items"][0]["problem"], "location_missing");
    assert!(state.lock().unwrap().bundles.is_empty());

    let res = admin
        .send(
            "PUT",
            &format!("/api/v1/facilities/{f}/satusehat/locations/{unit}"),
            Some(json!({ "location_id": "b017aa54-f1df-4ec2-9d84-8823815d7228" })),
            true,
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    let resend = format!("{list}/{visit}/resend");
    assert_eq!(
        admin.post(&resend, json!({})).await.status,
        StatusCode::ACCEPTED
    );
    rosela_worker::outbox::drain(&app, &handlers).await.unwrap();
    let res = admin.get(&list).await;
    assert_eq!(res.body["items"][0]["status"], "sent", "{}", res.body);
    assert_eq!(res.body["items"][0]["encounter_id"], "id-0");

    // The bundle, and the SATUSEHAT ids kept for next time.
    let bundle = state.lock().unwrap().bundles[0].clone();
    let entries = bundle["entry"].as_array().unwrap();
    let enc = &entries[0]["resource"];
    assert_eq!(bundle["type"], "transaction");
    assert_eq!(enc["resourceType"], "Encounter");
    assert_eq!(enc["subject"]["reference"], "Patient/P02478375538");
    assert_eq!(
        enc["participant"][0]["individual"]["reference"],
        "Practitioner/N10000001"
    );
    assert_eq!(enc["serviceProvider"]["reference"], "Organization/10000004");
    assert_eq!(enc["identifier"][0]["value"], visit.as_str());
    assert_eq!(entries[1]["resource"]["code"]["coding"][0]["code"], "I10");
    let observations = entries
        .iter()
        .filter(|e| e["resource"]["resourceType"] == "Observation")
        .count();
    assert_eq!(observations, 4);
    let ihs: Option<String> =
        sqlx::query_scalar("SELECT ihs_number FROM patient.patient WHERE nik = '3301010101010004'")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(ihs.as_deref(), Some("P02478375538"));
    let res = admin.post(&resend, json!({})).await;
    assert_eq!(res.body["error"]["code"], "satusehat.already_sent");

    // A patient SATUSEHAT does not know; and one without NIK is skipped.
    let unknown = visit_for(
        &mut admin,
        &mut doctor,
        &f,
        &unit,
        &schedule,
        patient_body("3301010101010005", "Sari Contoh"),
    )
    .await;
    let mut no_nik = patient_body("3301010101010006", "Bayi Contoh");
    no_nik["nik"] = Value::Null;
    no_nik["nik_absent_reason"] = json!("newborn");
    let newborn = visit_for(&mut admin, &mut doctor, &f, &unit, &schedule, no_nik).await;
    rosela_worker::outbox::drain(&app, &handlers).await.unwrap();
    let res = admin.get(&list).await;
    let by_visit = |id: &str| {
        res.body["items"]
            .as_array()
            .unwrap()
            .iter()
            .find(|i| i["visit_id"] == id)
            .unwrap()
            .clone()
    };
    assert_eq!(by_visit(&unknown)["problem"], "patient_not_found");
    assert_eq!(by_visit(&newborn)["status"], "skipped");
    assert_eq!(by_visit(&newborn)["problem"], "patient_without_nik");

    // SATUSEHAT down: recorded, and the outbox tries again later.
    sqlx::query(
        "UPDATE patient.patient SET ihs_number = 'P0000005' WHERE nik = '3301010101010005'",
    )
    .execute(&pool)
    .await
    .unwrap();
    state.lock().unwrap().down = true;
    admin
        .post(&format!("{list}/{unknown}/resend"), json!({}))
        .await;
    rosela_worker::outbox::drain(&app, &handlers).await.unwrap();
    let res = admin.get(&list).await;
    let item = res.body["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|i| i["visit_id"] == unknown.as_str())
        .unwrap()
        .clone();
    assert_eq!(item["problem"], "unreachable");
    let pending: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM integration.outbox
         WHERE kind = 'satusehat.encounter' AND status = 'pending' AND last_error IS NOT NULL",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(pending, 1);

    // Turned off: finished visits are not queued.
    let mut off = body(&mock);
    off["enabled"] = json!(false);
    admin.send("PUT", &settings, Some(off), true).await;
    let before: i64 = sqlx::query_scalar("SELECT count(*) FROM integration.satusehat_submission")
        .fetch_one(&pool)
        .await
        .unwrap();
    visit_for(
        &mut admin,
        &mut doctor,
        &f,
        &unit,
        &schedule,
        patient_body("3301010101010007", "Tari Contoh"),
    )
    .await;
    let after: i64 = sqlx::query_scalar("SELECT count(*) FROM integration.satusehat_submission")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(before, after);

    // One token for the check of the settings and one for every message.
    assert_eq!(state.lock().unwrap().tokens, 2);
}
