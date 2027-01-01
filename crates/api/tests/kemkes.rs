// SPDX-License-Identifier: AGPL-3.0-or-later
//! Referrals through Sisrute and beds at SIRS Online, against mock
//! servers that check the headers. All data here is made up.
#![allow(clippy::unwrap_used)]

mod common;

use axum::body::Bytes;
use axum::extract::State;
use axum::response::{IntoResponse, Response};
use axum::{Json, Router};
use common::*;
use http::{HeaderMap, Method, StatusCode, Uri};
use rosela_integrations::bpjs::signature;
use rosela_integrations::kemkes::sisrute_key;
use serde_json::{Value, json};
use sqlx::PgPool;
use std::sync::{Arc, Mutex};

const CODE: &str = "3301000";
const PASSWORD: &str = "sandi-contoh";
const NIK: &str = "3301010101010007";
const OFFICER: &str = "3301010101010009";

type Calls = Arc<Mutex<Vec<(String, String, Value)>>>;

fn taken(calls: &Calls) -> Vec<(String, String, Value)> {
    std::mem::take(&mut *calls.lock().unwrap())
}

async fn sisrute(
    State(calls): State<Calls>,
    method: Method,
    uri: Uri,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let ts = headers["X-Timestamp"].to_str().unwrap();
    if headers["X-cons-id"] != CODE
        || headers["X-signature"] != signature(CODE, &sisrute_key(PASSWORD), ts).as_str()
    {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    let body = serde_json::from_slice(&body).unwrap_or(Value::Null);
    let path = uri.path_and_query().unwrap().to_string();
    calls.lock().unwrap().push((method.to_string(), path, body));
    let data = match (method.as_str(), uri.path()) {
        ("GET", "/api/referensi/faskes") => {
            json!([{ "KODE": "3302000", "NAMA": "RS Contoh Kedua" }])
        }
        ("GET", "/api/referensi/alasanrujukan") => {
            json!([{ "KODE": "1", "NAMA": "Fasilitas tidak tersedia" },
                   { "KODE": "2", "NAMA": "Tempat tidur penuh" }])
        }
        ("GET", "/api/rujukan") => json!([{
            "PASIEN": { "NAMA": "LINA CONTOH", "NIK": NIK, "JENIS_KELAMIN": { "NAMA": "Perempuan" },
                        "TANGGAL_LAHIR": "1972-03-14" },
            "RUJUKAN": { "NOMOR": "330200012", "STATUS": { "NAMA": "Belum direspon" },
                         "FASKES_ASAL": { "KODE": "3302000", "NAMA": "RS Contoh Kedua" },
                         "DIAGNOSA": "I10", "ALASAN": "Tempat tidur penuh" },
            "KONDISI_UMUM": { "KESADARAN": { "NAMA": "Sadar" }, "TEKANAN_DARAH": "150/90" },
            "PENUNJANG": {}
        }]),
        ("POST", "/api/rujukan") => json!({ "RUJUKAN": { "NOMOR": "330100077" } }),
        ("PUT", "/api/rujukan/batal/330100077") => json!({}),
        ("PUT", "/api/rujukan/jawab/330200012") => json!({}),
        _ => {
            return (
                StatusCode::UNPROCESSABLE_ENTITY,
                Json(json!({ "status": 422, "detail": "Rujukan sudah direspon" })),
            )
                .into_response();
        }
    };
    Json(json!({ "status": 200, "detail": "OK", "data": data })).into_response()
}

#[sqlx::test(migrator = "rosela_db::MIGRATOR")]
async fn referrals_go_through_sisrute(pool: PgPool) {
    let (_app, router) = app(pool.clone()).await;
    let mut admin = Client::new(router);
    let f = setup_and_login(&mut admin).await;
    let (unit, doctor, _) = clinic(&mut admin, &pool, &f, 10).await;
    let api = |p: &str| format!("/api/v1/facilities/{f}/{p}");
    let calls: Calls = Arc::default();
    let url = serve(Router::new().fallback(sisrute).with_state(calls.clone())).await;

    let patient = post_ok(
        &mut admin,
        &api("patients"),
        patient_body(NIK, "Lina Contoh"),
    )
    .await;
    let visit = post_ok(
        &mut admin,
        &api("visits"),
        json!({ "patient_id": patient["id"], "unit_id": unit, "practitioner_id": doctor,
                "payer": "self_pay" }),
    )
    .await;
    let v = visit["id"].as_str().unwrap();
    let referral = post_ok(
        &mut admin,
        &api(&format!("visits/{v}/referrals")),
        json!({ "direction": "out", "other_facility": "RS Contoh Kedua", "kind": "non_surgical",
                "diagnosis": "Hipertensi", "reason": "Tempat tidur penuh" }),
    )
    .await;
    let sisrute = api(&format!(
        "referrals/{}/sisrute",
        referral["id"].as_str().unwrap()
    ));

    // Not connected yet.
    let lists = api("sisrute/lists");
    let res = admin.get(&format!("{lists}?list=reason")).await;
    assert_eq!(res.body["error"]["code"], "kemkes.not_configured");
    let mut nurse = user_with_role(&mut admin, &f, "perawat", "nurse").await;
    let settings = api("kemkes/services/sisrute");
    let connect = json!({ "enabled": true, "base_url": format!("{url}/api"), "user_code": CODE,
                          "password": PASSWORD });
    let res = nurse
        .send("PUT", &settings, Some(connect.clone()), true)
        .await;
    assert_eq!(res.status, StatusCode::FORBIDDEN);
    let res = admin.send("PUT", &settings, Some(connect), true).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    assert!(!res.body.to_string().contains(PASSWORD));

    // Code lists.
    let res = nurse.get(&format!("{lists}?list=facility&q=rs")).await;
    assert_eq!(res.body["error"]["code"], "kemkes.words_invalid");
    let res = nurse.get(&format!("{lists}?list=facility&q=contoh")).await;
    assert_eq!(res.body["items"][0]["code"], "3302000", "{}", res.body);
    let res = nurse.get(&format!("{lists}?list=reason&q=tempat")).await;
    assert_eq!(
        res.body["items"],
        json!([{ "code": "2", "name": "Tempat tidur penuh" }])
    );
    taken(&calls);

    // The form starts with what is known, then goes out.
    let draft = nurse.get(&sisrute).await;
    assert_eq!(draft.body["patient_name"], "Lina Contoh", "{}", draft.body);
    assert_eq!(draft.body["doctor_name"], "dr. Contoh Dokter, Sp.PD");
    let mut form = json!({
        "kind": "emergency", "facility": { "code": "3302000", "name": "RS Contoh Kedua" },
        "reason": { "code": "2", "name": "Tempat tidur penuh" },
        "diagnosis": { "code": "I10", "name": "Hipertensi" },
        "criteria": { "care_class": "3" },
        "doctor_name": "dr. Contoh Dokter, Sp.PD", "doctor_nik": "123",
        "officer_name": "Perawat Contoh", "officer_nik": OFFICER,
        "findings": "Nyeri kepala", "conscious": true, "blood_pressure": "160/100",
        "pulse": "88", "temperature": "36.8", "respiration": "20",
        "general_condition": "Sedang", "pain": 1
    });
    let res = nurse.post(&sisrute, form.clone()).await;
    assert_eq!(res.body["error"]["code"], "kemkes.nik_invalid");
    form["doctor_nik"] = OFFICER.into();
    let res = nurse.post(&sisrute, form.clone()).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    assert_eq!(res.body["number"], "330100077");
    let sent = taken(&calls);
    let body = &sent[0].2;
    assert_eq!((sent.len(), sent[0].0.as_str()), (1, "POST"));
    assert_eq!(body["PASIEN"]["NIK"], NIK);
    assert_eq!(body["PASIEN"]["JENIS_KELAMIN"], "2");
    assert_eq!(body["RUJUKAN"]["JENIS_RUJUKAN"], "2");
    assert_eq!(body["RUJUKAN"]["KRITERIA"]["KELAS_PERAWATAN"], "3");
    assert_eq!(body["RUJUKAN"]["TANGGAL"].as_str().unwrap().len(), 19);
    assert_eq!(body["KONDISI_UMUM"]["KESADARAN"], "1");
    let twice = nurse.post(&sisrute, form).await;
    assert_eq!(twice.body["error"]["code"], "kemkes.referral_sent");
    let days = "from=2020-01-01&to=2099-12-31";
    let known = nurse.get(&api(&format!("sisrute/sent?{days}"))).await;
    assert_eq!(known.body["enabled"], true);
    assert_eq!(known.body["items"][0]["referral_id"], referral["id"]);
    let by = json!({ "officer_name": "Perawat Contoh", "officer_nik": OFFICER });
    let cancel = format!("{sisrute}/cancel");
    let res = nurse.post(&cancel, by.clone()).await;
    assert_eq!(res.status, StatusCode::NO_CONTENT, "{}", res.body);
    let res = nurse.post(&cancel, by).await;
    assert_eq!(res.body["error"]["code"], "kemkes.referral_not_sent");
    taken(&calls);

    // One that comes in, for a patient who is known here.
    let res = nurse.get(&api("sisrute/incoming")).await;
    let r = &res.body["items"][0];
    assert_eq!(r["patient_id"], patient["id"], "{}", res.body);
    assert_eq!(r["from_facility"], "RS Contoh Kedua");
    assert_eq!(r["consciousness"], "Sadar");
    let answers = api("sisrute/answers");
    let mut answer = json!({ "number": "330200012", "accepted": false,
                             "officer_name": "Perawat Contoh", "officer_nik": OFFICER });
    let res = nurse.post(&answers, answer.clone()).await;
    assert_eq!(res.body["error"]["code"], "common.required");
    answer["note"] = "Penuh".into();
    let res = nurse.post(&answers, answer.clone()).await;
    assert_eq!(res.status, StatusCode::NO_CONTENT, "{}", res.body);
    let sent = taken(&calls);
    assert_eq!(sent.last().unwrap().2["DITERIMA"], 0);
    answer["number"] = "9".into();
    let res = nurse.post(&answers, answer).await;
    assert_eq!(res.body["error"]["code"], "kemkes.refused");
    assert!(res.body.to_string().contains("Rujukan sudah direspon"));
}

#[derive(Clone, Default)]
struct Sirs {
    calls: Calls,
    beds: Arc<Mutex<Vec<Value>>>,
}

async fn sirs(
    State(s): State<Sirs>,
    method: Method,
    uri: Uri,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    if headers["X-rs-id"] != CODE
        || headers["X-pass"] != PASSWORD
        || !headers.contains_key("X-Timestamp")
    {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    if uri.path().ends_with("/Referensi/tempat_tidur") {
        return Json(json!({ "tempat_tidur": [{ "kode_tt": "3", "nama_tt": "Kelas III" }] }))
            .into_response();
    }
    let mut beds = s.beds.lock().unwrap();
    if method == Method::GET {
        return Json(json!({ "fasyankes": beds.clone() })).into_response();
    }
    let body: Value = serde_json::from_slice(&body).unwrap();
    let here = |b: &Value| b["id_t_tt"] == body["id_t_tt"];
    let mut message = "Berhasil";
    match method.as_str() {
        "POST" if body["id_tt"] == "99" => message = "Jenis tempat tidur tidak dikenal",
        "POST" => {
            let mut row = body.clone();
            row["id_t_tt"] = (beds.len() + 100).to_string().into();
            beds.push(row);
        }
        "DELETE" => beds.retain(|b| !here(b)),
        _ => {
            for b in beds.iter_mut().filter(|b| here(b)) {
                b["terpakai"] = body["terpakai"].clone();
            }
        }
    }
    let status = if message == "Berhasil" { "200" } else { "500" };
    s.calls
        .lock()
        .unwrap()
        .push((method.to_string(), uri.path().to_owned(), body));
    Json(json!({ "fasyankes": [{ "status": status, "message": message }] })).into_response()
}

#[sqlx::test(migrator = "rosela_db::MIGRATOR")]
async fn beds_are_reported_when_they_change(pool: PgPool) {
    let (app, router) = app(pool.clone()).await;
    let mut admin = Client::new(router);
    let f = setup_and_login(&mut admin).await;
    let (_, doctor, _) = clinic(&mut admin, &pool, &f, 10).await;
    let api = |p: &str| format!("/api/v1/facilities/{f}/{p}");
    let handlers = rosela_worker::outbox::Handlers::builtin();
    let mock = Sirs::default();
    let url = serve(Router::new().fallback(sirs).with_state(mock.clone())).await;

    let ward = post_ok(
        &mut admin,
        &api("units"),
        json!({ "code": "RI-MELATI", "name": "Bangsal Melati", "kind": "inpatient" }),
    )
    .await;
    let room = post_ok(
        &mut admin,
        &api("inpatient/rooms"),
        json!({ "unit_id": ward["id"], "code": "ML1", "name": "Melati 1", "care_class": "class_3",
                "sex": "female", "beds": ["A", "B", "C"] }),
    )
    .await;
    let connect = json!({ "enabled": true, "base_url": format!("{url}/fo/index.php"),
                          "user_code": CODE, "password": PASSWORD });
    let res = admin
        .send(
            "PUT",
            &api("kemkes/services/sirs_online"),
            Some(connect),
            true,
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    let types = admin.get(&api("kemkes/sirs/bed-types")).await;
    let kind = types.body["items"][0].clone();
    assert_eq!(kind, json!({ "code": "3", "name": "Kelas III" }));

    // A room is reported once it is matched.
    rosela_worker::outbox::drain(&app, &handlers).await.unwrap();
    assert!(taken(&mock.calls).is_empty());
    let this = api(&format!(
        "kemkes/sirs/rooms/{}",
        room["id"].as_str().unwrap()
    ));
    let res = admin
        .send("PUT", &this, Some(json!({ "bed_type": kind })), true)
        .await;
    assert_eq!(res.body["items"][0]["status"], "pending", "{}", res.body);
    rosela_worker::outbox::drain(&app, &handlers).await.unwrap();
    let sent = taken(&mock.calls);
    assert_eq!(sent.len(), 1, "{sent:?}");
    assert_eq!(sent[0].0, "POST");
    assert_eq!(sent[0].2["ruang"], "Bangsal Melati Melati 1 (ML1)");
    assert_eq!(
        (&sent[0].2["jumlah"], &sent[0].2["terpakai"]),
        (&json!("3"), &json!("0"))
    );

    // An admission takes a bed.
    let patient = post_ok(
        &mut admin,
        &api("patients"),
        patient_body(NIK, "Lina Contoh"),
    )
    .await;
    post_ok(
        &mut admin,
        &api("inpatient/admissions"),
        json!({ "patient_id": patient["id"], "bed_id": room["beds"][0]["id"],
                "attending_id": doctor, "origin": "direct",
                "admission_diagnosis": "Demam tifoid" }),
    )
    .await;
    rosela_worker::outbox::drain(&app, &handlers).await.unwrap();
    let sent = taken(&mock.calls);
    assert_eq!((sent.len(), sent[0].0.as_str()), (1, "PUT"), "{sent:?}");
    assert_eq!(sent[0].2["terpakai"], "1");
    let rooms = admin.get(&api("kemkes/sirs/rooms")).await;
    let r = &rooms.body["items"][0];
    assert_eq!(
        (&r["status"], &r["sent_occupied"]),
        (&json!("sent"), &json!(1))
    );

    // Another kind takes the old entry out; a refusal stays on the room.
    let other = json!({ "bed_type": { "code": "99", "name": "Tidak ada" } });
    admin.send("PUT", &this, Some(other), true).await;
    rosela_worker::outbox::drain(&app, &handlers).await.unwrap();
    let sent = taken(&mock.calls);
    assert_eq!((sent[0].0.as_str(), sent[1].0.as_str()), ("DELETE", "POST"));
    let rooms = admin.get(&api("kemkes/sirs/rooms")).await;
    let r = &rooms.body["items"][0];
    assert_eq!(r["status"], "failed");
    assert_eq!(r["last_error"], "Jenis tempat tidur tidak dikenal");

    // Not reported any more.
    let none = Some(json!({ "bed_type": null }));
    admin.send("PUT", &this, none, true).await;
    rosela_worker::outbox::drain(&app, &handlers).await.unwrap();
    let rooms = admin.get(&api("kemkes/sirs/rooms")).await;
    assert_eq!(rooms.body["items"][0]["status"], "deleted");
    assert!(mock.beds.lock().unwrap().is_empty());
}
