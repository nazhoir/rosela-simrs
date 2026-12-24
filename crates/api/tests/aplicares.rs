// SPDX-License-Identifier: AGPL-3.0-or-later
//! Bed availability against a mock BPJS Aplicares gateway: rooms are
//! created once, updated after each change of a bed, moved when their
//! class changes and deleted when taken out of use; counts for staff and
//! for the lobby display carry no patient data. All data here is made up.
#![allow(clippy::unwrap_used)]

mod common;

use axum::body::Bytes;
use axum::extract::State;
use axum::response::{IntoResponse, Response};
use axum::{Json, Router};
use common::*;
use http::{HeaderMap, StatusCode, Uri};
use rosela_integrations::bpjs;
use serde_json::{Value, json};
use sqlx::PgPool;
use std::sync::{Arc, Mutex};

const CONS_ID: &str = "12345";
const SECRET: &str = "rahasia-contoh";

type Calls = Arc<Mutex<Vec<(String, Value)>>>;

async fn handle(State(calls): State<Calls>, uri: Uri, headers: HeaderMap, body: Bytes) -> Response {
    let ts = headers["X-timestamp"].to_str().unwrap();
    if headers["X-cons-id"] != CONS_ID
        || headers["X-signature"] != bpjs::signature(CONS_ID, SECRET, ts).as_str()
        || headers["user_key"] != "kunci-pengguna"
    {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    let path = uri.path().trim_start_matches("/aplicaresws/").to_owned();
    let body: Value = serde_json::from_slice(&body).unwrap();
    calls.lock().unwrap().push((path.clone(), body.clone()));
    // A room created twice is refused, as the gateway does.
    let again = path.starts_with("rest/bed/create")
        && calls
            .lock()
            .unwrap()
            .iter()
            .filter(|(p, b)| {
                p == &path
                    && b["koderuang"] == body["koderuang"]
                    && b["kodekelas"] == body["kodekelas"]
            })
            .count()
            > 1;
    let (code, message) = if again {
        (2, "Data sudah ada")
    } else {
        (1, "OK")
    };
    Json(json!({ "metadata": { "code": code, "message": message } })).into_response()
}

async fn mock_aplicares() -> (String, Calls) {
    let calls: Calls = Arc::default();
    let app = Router::new()
        .fallback(axum::routing::post(handle))
        .with_state(calls.clone());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    (format!("http://{addr}/aplicaresws"), calls)
}

fn taken(calls: &Calls) -> Vec<(String, Value)> {
    std::mem::take(&mut *calls.lock().unwrap())
}

#[sqlx::test(migrator = "rosela_db::MIGRATOR")]
async fn bed_availability_follows_the_beds(pool: PgPool) {
    let (app, router) = app(pool.clone()).await;
    let mut admin = Client::new(router);
    let f = setup_and_login(&mut admin).await;
    let (_clinic, doctor, _) = clinic(&mut admin, &pool, &f, 10).await;
    let (url, calls) = mock_aplicares().await;
    let handlers = rosela_worker::outbox::Handlers::builtin();
    let api = |p: &str| format!("/api/v1/facilities/{f}/{p}");

    let res = admin
        .post(
            &api("units"),
            json!({ "code": "RI-MELATI", "name": "Bangsal Melati", "kind": "inpatient" }),
        )
        .await;
    let ward = res.body["id"].as_str().unwrap().to_owned();
    let res = admin
        .post(
            &api("inpatient/rooms"),
            json!({ "unit_id": ward, "code": "ML1", "name": "Melati 1", "care_class": "class_3",
                    "sex": "female", "beds": ["A", "B", "C"] }),
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.body);
    let room = res.body["id"].as_str().unwrap().to_owned();
    let bed_a = res.body["beds"][0]["id"].as_str().unwrap().to_owned();

    // Aplicares needs the VClaim settings first.
    let res = admin
        .send(
            "PUT",
            &api("bpjs/aplicares"),
            Some(json!({ "enabled": true, "aplicares_url": url })),
            true,
        )
        .await;
    assert_eq!(res.body["error"]["code"], "bpjs.not_configured");
    let res = admin
        .send(
            "PUT",
            &api("bpjs/settings"),
            Some(
                json!({ "enabled": true, "environment": "development", "vclaim_url": url,
                         "cons_id": CONS_ID, "ppk_code": "0301R001", "secret": SECRET,
                         "user_key": "kunci-pengguna" }),
            ),
            true,
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    let res = admin
        .send(
            "PUT",
            &api("bpjs/aplicares"),
            Some(json!({ "enabled": true })),
            true,
        )
        .await;
    assert_eq!(res.body["error"]["code"], "aplicares.settings_incomplete");
    let res = admin
        .send(
            "PUT",
            &api("bpjs/aplicares"),
            Some(json!({ "enabled": true, "aplicares_url": url,
                         "classes": [{ "care_class": "class_3", "code": "kl3" }] })),
            true,
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    let class3 = res.body["classes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["care_class"] == "class_3")
        .unwrap()
        .clone();
    assert_eq!(class3["code"], "KL3");
    assert_eq!(class3["default_code"], "KL3");

    // Turning it on registers every room once.
    rosela_worker::outbox::drain(&app, &handlers).await.unwrap();
    let sent = taken(&calls);
    assert_eq!(sent.len(), 1, "{sent:?}");
    assert_eq!(sent[0].0, "rest/bed/create/0301R001");
    assert_eq!(
        sent[0].1,
        json!({ "kodekelas": "KL3", "koderuang": "ML1", "namaruang": "Bangsal Melati Melati 1",
                "kapasitas": "3", "tersedia": "3", "tersediapria": "0", "tersediawanita": "3",
                "tersediapriawanita": "0" })
    );

    // An admission takes a bed: the room is updated.
    let res = admin
        .post(
            &api("patients"),
            patient_body("3301010101010007", "Lina Contoh"),
        )
        .await;
    let patient = res.body["id"].as_str().unwrap().to_owned();
    let res = admin
        .post(
            &api("inpatient/admissions"),
            json!({ "patient_id": patient, "bed_id": bed_a, "attending_id": doctor,
                    "origin": "direct", "admission_diagnosis": "Demam tifoid" }),
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.body);
    rosela_worker::outbox::drain(&app, &handlers).await.unwrap();
    let sent = taken(&calls);
    assert_eq!(sent.len(), 1, "{sent:?}");
    assert_eq!(sent[0].0, "rest/bed/update/0301R001");
    assert_eq!(sent[0].1["tersedia"], "2");

    let res = admin.get(&api("bpjs/aplicares/rooms")).await;
    let r = &res.body["items"][0];
    assert_eq!(r["status"], "sent", "{}", res.body);
    assert_eq!(r["sent_available"], 2);
    assert_eq!(r["available"], 2);

    // Counts per class for staff and for the lobby display.
    let res = admin.get(&api("inpatient/availability")).await;
    assert_eq!(
        res.body["items"],
        json!([{ "care_class": "class_3", "capacity": 3, "available": 2, "occupied": 1 }])
    );
    let display = paired_device(&mut admin, &f, "queue_display").await;
    let mut lobby = Client::new(admin.router.clone());
    let res = lobby
        .send_with(
            "GET",
            "/api/v1/devices/display/beds",
            None,
            false,
            &[("authorization", &display)],
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    assert_eq!(res.body["items"][0]["available"], 2);
    assert!(!res.body.to_string().contains("Lina"));
    let kiosk = paired_device(&mut admin, &f, "kiosk").await;
    let res = lobby
        .send_with(
            "GET",
            "/api/v1/devices/display/beds",
            None,
            false,
            &[("authorization", &kiosk)],
        )
        .await;
    assert_eq!(res.status, StatusCode::FORBIDDEN);

    // Several changes in a row: each is queued, each sends what is true
    // when it runs.
    let res = admin
        .post(
            &api(&format!("inpatient/rooms/{room}/beds")),
            json!({ "code": "D" }),
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.body);
    rosela_worker::outbox::drain(&app, &handlers).await.unwrap();
    let sent = taken(&calls);
    assert_eq!(sent.last().unwrap().1["kapasitas"], "4");

    // A room out of use is taken out at BPJS. The patient is moved first.
    let res = admin
        .send(
            "PUT",
            &api(&format!("inpatient/rooms/{room}")),
            Some(json!({ "name": "Melati 1", "care_class": "class_3", "sex": "female", "is_active": false })),
            true,
        )
        .await;
    assert_eq!(res.body["error"]["code"], "inpatient.room_occupied");
    let res = admin
        .post(
            &api("inpatient/rooms"),
            json!({ "unit_id": ward, "code": "ML2", "name": "Melati 2", "care_class": "class_2",
                    "beds": ["A"] }),
        )
        .await;
    let other_bed = res.body["beds"][0]["id"].as_str().unwrap().to_owned();
    let visit = sqlx::query_scalar::<_, uuid::Uuid>("SELECT visit_id FROM inpatient.admission")
        .fetch_one(&pool)
        .await
        .unwrap();
    let res = admin
        .post(
            &api(&format!("inpatient/admissions/{visit}/transfer")),
            json!({ "bed_id": other_bed, "reason": "Permintaan keluarga" }),
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    let res = admin
        .send(
            "PUT",
            &api(&format!("inpatient/rooms/{room}")),
            Some(json!({ "name": "Melati 1", "care_class": "class_3", "sex": "female", "is_active": false })),
            true,
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    taken(&calls);
    rosela_worker::outbox::drain(&app, &handlers).await.unwrap();
    let sent = taken(&calls);
    assert!(
        sent.iter()
            .any(|(p, b)| p == "rest/bed/delete/0301R001" && b["koderuang"] == "ML1"),
        "{sent:?}"
    );
    let res = admin.get(&api("bpjs/aplicares/rooms")).await;
    let ml1 = res.body["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["code"] == "ML1")
        .unwrap()
        .clone();
    assert_eq!(ml1["status"], "deleted");

    // Sending everything again finds rooms already registered.
    let res = admin.post(&api("bpjs/aplicares/send"), json!({})).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    rosela_worker::outbox::drain(&app, &handlers).await.unwrap();
    let sent = taken(&calls);
    assert!(
        sent.iter()
            .any(|(p, b)| p == "rest/bed/update/0301R001" && b["koderuang"] == "ML2")
    );
}
