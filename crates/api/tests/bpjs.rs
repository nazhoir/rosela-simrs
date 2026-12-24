// SPDX-License-Identifier: AGPL-3.0-or-later
//! BPJS VClaim against a mock server that checks the signature and
//! encrypts its answers: settings, code mappings, participants, referrals,
//! SEP (referral and control visits), control letters, deleting a SEP and
//! settling a BPJS invoice. All patient and BPJS data here is made up.
#![allow(clippy::unwrap_used)]

mod common;

use axum::body::Bytes;
use axum::extract::State;
use axum::response::{IntoResponse, Response};
use axum::{Json, Router};
use common::*;
use http::{HeaderMap, Method, StatusCode, Uri};
use rosela_integrations::bpjs;
use serde_json::{Value, json};
use sqlx::PgPool;
use std::sync::{Arc, Mutex};

const CONS_ID: &str = "12345";
const SECRET: &str = "rahasia-contoh";

#[derive(Clone, Default)]
struct Mock {
    calls: Arc<Mutex<Vec<(String, String, Value)>>>,
    seq: Arc<Mutex<u32>>,
}

fn answer(headers: &HeaderMap, code: &str, response: Option<Value>) -> Response {
    let ts = headers["X-timestamp"].to_str().unwrap();
    let response =
        response.map(|r| Value::String(bpjs::encrypt(CONS_ID, SECRET, ts, &r.to_string())));
    Json(json!({ "metaData": { "code": code, "message": if code == "200" { "OK" } else { "Data tidak ditemukan" } },
                 "response": response }))
    .into_response()
}

async fn vclaim(
    State(m): State<Mock>,
    method: Method,
    uri: Uri,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let ts = headers["X-timestamp"].to_str().unwrap();
    if headers["X-cons-id"] != CONS_ID
        || headers["X-signature"] != bpjs::signature(CONS_ID, SECRET, ts).as_str()
        || headers["user_key"] != "kunci-pengguna"
    {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    let path = uri.path().trim_start_matches("/vclaim/").to_owned();
    let body: Value = serde_json::from_slice(&body).unwrap_or(Value::Null);
    m.calls
        .lock()
        .unwrap()
        .push((method.to_string(), path.clone(), body));
    let parts: Vec<&str> = path.split('/').collect();
    let next = || {
        let mut n = m.seq.lock().unwrap();
        *n += 1;
        *n
    };
    match (method.as_str(), parts.as_slice()) {
        ("GET", ["Peserta", "nokartu", card, "tglSEP", _]) => {
            let active = *card != "0000000000002";
            answer(
                &headers,
                "200",
                Some(json!({ "peserta": {
                    "noKartu": card, "nik": "3301010101010007", "nama": "LINA CONTOH", "sex": "P",
                    "tglLahir": "1972-03-14",
                    "statusPeserta": { "kode": if active { "0" } else { "9" },
                                       "keterangan": if active { "AKTIF" } else { "TIDAK AKTIF" } },
                    "jenisPeserta": { "keterangan": "PEKERJA MANDIRI" },
                    "hakKelas": { "kode": "3", "keterangan": "KELAS III" },
                    "provUmum": { "kdProvider": "0301B001", "nmProvider": "PUSKESMAS CONTOH" },
                    "mr": { "noTelepon": "081200000001" }
                } })),
            )
        }
        ("GET", ["Rujukan", "List", "Peserta", _]) => {
            let date =
                (time::OffsetDateTime::now_utc().date() - time::Duration::days(10)).to_string();
            answer(
                &headers,
                "200",
                Some(json!({ "rujukan": [{
                    "noKunjungan": "0301B0011226P000123", "tglKunjungan": date,
                    "provPerujuk": { "kode": "0301B001", "nama": "PUSKESMAS CONTOH" },
                    "poliRujukan": { "kode": "INT", "nama": "PENYAKIT DALAM" },
                    "diagnosa": { "kode": "I10", "nama": "Essential (primary) hypertension" }
                }] })),
            )
        }
        ("GET", ["Rujukan", "RS", "List", "Peserta", _]) => answer(&headers, "201", None),
        ("POST", ["SEP", "2.0", "insert"]) => answer(
            &headers,
            "200",
            Some(json!({ "sep": { "noSep": format!("0301R0011226V{:06}", next()) } })),
        ),
        ("DELETE", ["SEP", "2.0", "delete"]) => answer(&headers, "200", None),
        ("POST", ["RencanaKontrol", "insert"]) => answer(
            &headers,
            "200",
            Some(json!({ "noSuratKontrol": format!("0301R0011226K{:06}", next()) })),
        ),
        _ => StatusCode::NOT_FOUND.into_response(),
    }
}

async fn mock_vclaim() -> (String, Mock) {
    let m = Mock::default();
    let app = Router::new().fallback(vclaim).with_state(m.clone());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    (format!("http://{addr}/vclaim"), m)
}

fn id(res: &Res) -> String {
    res.body["id"].as_str().unwrap().to_owned()
}

#[sqlx::test(migrator = "rosela_db::MIGRATOR")]
async fn a_bpjs_visit_with_sep_and_control_letter(pool: PgPool) {
    let (_app, router) = app(pool.clone()).await;
    let mut admin = Client::new(router);
    let f = setup_and_login(&mut admin).await;
    seed_codes(&pool).await;
    let (unit, doctor_employee, schedule) = clinic(&mut admin, &pool, &f, 10).await;
    let mut desk = user_with_role(&mut admin, &f, "loket", "registration_officer").await;
    let mut doctor = user_with_role(&mut admin, &f, "dokter", "doctor").await;
    let mut cashier = user_with_role(&mut admin, &f, "kasir", "cashier").await;
    let (url, mock) = mock_vclaim().await;
    let api = |p: &str| format!("/api/v1/facilities/{f}/{p}");

    // Settings: secrets are required once and never returned.
    let settings = json!({ "enabled": true, "environment": "development", "vclaim_url": url,
                           "cons_id": CONS_ID, "ppk_code": "0301R001" });
    let res = admin
        .send("PUT", &api("bpjs/settings"), Some(settings.clone()), true)
        .await;
    assert_eq!(res.body["error"]["code"], "common.required");
    let mut full = settings.clone();
    full["secret"] = json!(SECRET);
    full["user_key"] = json!("kunci-pengguna");
    let res = admin
        .send("PUT", &api("bpjs/settings"), Some(full), true)
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    assert_eq!(res.body["has_secret"], true);
    assert!(!res.body.to_string().contains(SECRET));
    let res = admin
        .send("PUT", &api("bpjs/settings"), Some(settings), true)
        .await;
    assert_eq!(res.body["has_user_key"], true, "{}", res.body);

    // Codes of the polyclinic and the doctor.
    let res = admin
        .send(
            "PUT",
            &api(&format!("bpjs/units/{unit}")),
            Some(json!({ "code": "x" })),
            true,
        )
        .await;
    assert_eq!(res.body["error"]["code"], "bpjs.poli_code_invalid");
    admin
        .send(
            "PUT",
            &api(&format!("bpjs/units/{unit}")),
            Some(json!({ "code": "int" })),
            true,
        )
        .await;
    let res = admin
        .send(
            "PUT",
            &api(&format!("bpjs/doctors/{doctor_employee}")),
            Some(json!({ "code": "12345" })),
            true,
        )
        .await;
    assert_eq!(res.body["units"][0]["code"], "INT", "{}", res.body);
    assert_eq!(res.body["doctors"][0]["code"], "12345");

    // The participant and their referrals.
    let res = desk.get(&api("bpjs/participant?card=0001234567890")).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    assert_eq!(res.body["active"], true);
    assert_eq!(res.body["class_code"], "3");
    let res = desk.get(&api("bpjs/participant?card=0000000000002")).await;
    assert_eq!(res.body["active"], false);
    let res = desk.get(&api("bpjs/participant?card=123")).await;
    assert_eq!(res.body["error"]["code"], "bpjs.card_invalid");
    let res = desk.get(&api("bpjs/referrals?card=0001234567890")).await;
    let refs = res.body["items"].as_array().unwrap();
    assert_eq!(refs.len(), 1, "{}", res.body);
    assert_eq!(refs[0]["basis"], "primary_referral");
    assert_eq!(refs[0]["expired"], false);
    let referral = refs[0].clone();

    // A self-paying visit gets no SEP.
    let res = admin
        .post(
            &api("patients"),
            patient_body("3301010101010006", "Budi Contoh"),
        )
        .await;
    let other = id(&res);
    let res = desk
        .post(
            &api("visits"),
            json!({ "patient_id": other, "unit_id": unit, "schedule_id": schedule }),
        )
        .await;
    let self_pay = id(&res);
    let sep_body = json!({ "card_number": "0001234567890", "basis": "primary_referral",
        "referral_number": referral["number"], "referral_date": referral["date"],
        "referral_ppk": referral["from_code"], "diagnosis_code": "I10", "phone": "081200000001" });
    let res = desk
        .post(&api(&format!("visits/{self_pay}/sep")), sep_body.clone())
        .await;
    assert_eq!(res.body["error"]["code"], "bpjs.visit_not_bpjs");

    // The BPJS visit.
    let res = admin
        .post(
            &api("patients"),
            patient_body("3301010101010007", "Lina Contoh"),
        )
        .await;
    let patient = id(&res);
    let res = desk
        .post(
            &api("visits"),
            json!({ "patient_id": patient, "unit_id": unit, "schedule_id": schedule, "payer": "bpjs" }),
        )
        .await;
    assert_eq!(res.body["payer"], "bpjs", "{}", res.body);
    let visit = id(&res);
    let v = |p: &str| api(&format!("visits/{visit}/{p}"));
    let res = desk
        .post(
            &v("sep"),
            json!({ "card_number": "0001234567890", "basis": "primary_referral",
                    "diagnosis_code": "I10", "phone": "081200000001" }),
        )
        .await;
    assert_eq!(res.body["error"]["code"], "bpjs.referral_required");
    let res = desk
        .post(
            &v("sep"),
            json!({ "card_number": "0001234567890", "basis": "emergency",
                                  "diagnosis_code": "I10", "phone": "081200000001" }),
        )
        .await;
    assert_eq!(res.body["error"]["code"], "bpjs.basis_invalid");
    let res = doctor.post(&v("sep"), sep_body.clone()).await;
    assert_eq!(res.status, StatusCode::FORBIDDEN);
    let res = desk.post(&v("sep"), sep_body.clone()).await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.body);
    let sep = res.body["number"].as_str().unwrap().to_owned();
    assert_eq!(res.body["class_entitled"], "KELAS III");
    {
        let calls = mock.calls.lock().unwrap();
        let (_, path, body) = calls.iter().find(|c| c.1 == "SEP/2.0/insert").unwrap();
        assert_eq!(path, "SEP/2.0/insert");
        let t = &body["request"]["t_sep"];
        assert_eq!(t["noKartu"], "0001234567890");
        assert_eq!(t["ppkPelayanan"], "0301R001");
        assert_eq!(t["poli"]["tujuan"], "INT");
        assert_eq!(t["dpjpLayan"], "12345");
        assert_eq!(t["rujukan"]["asalRujukan"], "1");
        assert_eq!(t["rujukan"]["noRujukan"], referral["number"]);
        assert_eq!(t["klsRawat"]["klsRawatHak"], "3");
        assert_eq!(t["diagAwal"], "I10");
        assert_eq!(t["user"], "loket");
    }
    let res = desk.post(&v("sep"), sep_body.clone()).await;
    assert_eq!(res.body["error"]["code"], "bpjs.sep_exists");

    // An inactive participant gets no SEP.
    let res = admin
        .post(
            &api("patients"),
            patient_body("3301010101010005", "Sari Contoh"),
        )
        .await;
    let inactive = id(&res);
    let res = desk
        .post(
            &api("visits"),
            json!({ "patient_id": inactive, "unit_id": unit, "schedule_id": schedule, "payer": "bpjs" }),
        )
        .await;
    let inactive_visit = id(&res);
    let mut body = sep_body.clone();
    body["card_number"] = json!("0000000000002");
    let res = desk
        .post(&api(&format!("visits/{inactive_visit}/sep")), body)
        .await;
    assert_eq!(res.body["error"]["code"], "bpjs.participant_inactive");
    assert_eq!(res.body["error"]["params"]["message"], "TIDAK AKTIF");

    // A control letter for a later day, issued by the doctor.
    let today = time::OffsetDateTime::now_utc().date();
    let res = doctor
        .post(
            &v("control-letters"),
            json!({ "planned_date": today.to_string(), "unit_id": unit,
                    "practitioner_id": doctor_employee }),
        )
        .await;
    assert_eq!(res.body["error"]["code"], "bpjs.control_date_invalid");
    let later = (today + time::Duration::days(14)).to_string();
    let res = doctor
        .post(
            &v("control-letters"),
            json!({ "planned_date": later, "unit_id": unit, "practitioner_id": doctor_employee }),
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.body);
    let control = res.body["number"].as_str().unwrap().to_owned();
    let res = desk.get(&v("bpjs")).await;
    assert_eq!(res.body["sep"]["number"], sep.as_str());
    assert_eq!(res.body["control_letters"][0]["number"], control.as_str());

    // A control visit: the SEP carries the letter and the earlier referral.
    let res = admin
        .post(
            &api("units"),
            json!({ "code": "POLI-JT", "name": "Poli Jantung", "kind": "outpatient" }),
        )
        .await;
    let heart = id(&res);
    admin
        .send(
            "PUT",
            &api(&format!("bpjs/units/{heart}")),
            Some(json!({ "code": "JAN" })),
            true,
        )
        .await;
    let res = desk
        .post(
            &api("visits"),
            json!({ "patient_id": patient, "unit_id": heart, "practitioner_id": doctor_employee,
                    "payer": "bpjs" }),
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.body);
    let second = id(&res);
    let res = desk.get(&api(&format!("visits/{second}/bpjs"))).await;
    assert_eq!(
        res.body["open_control_letters"][0]["number"],
        control.as_str(),
        "{}",
        res.body
    );
    let res = desk
        .post(
            &api(&format!("visits/{second}/sep")),
            json!({ "card_number": "0001234567890", "basis": "control", "control_number": control,
                    "diagnosis_code": "I10", "phone": "081200000001" }),
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.body);
    {
        let calls = mock.calls.lock().unwrap();
        let (_, _, body) = calls
            .iter()
            .rev()
            .find(|c| c.1 == "SEP/2.0/insert")
            .unwrap();
        let t = &body["request"]["t_sep"];
        assert_eq!(t["skdp"]["noSurat"], control.as_str());
        assert_eq!(t["skdp"]["kodeDPJP"], "12345");
        assert_eq!(t["rujukan"]["noRujukan"], referral["number"]);
        assert_eq!(t["poli"]["tujuan"], "JAN");
    }

    // The cashier settles the BPJS visit with its SEP, never in cash.
    doctor
        .post(&v("diagnoses"), json!({ "code": "I10", "kind": "primary" }))
        .await;
    doctor
        .send(
            "PUT",
            &v("note"),
            Some(json!({ "subjective": "Kontrol tensi" })),
            true,
        )
        .await;
    let res = doctor
        .post(&v("note/sign"), json!({ "finish": true }))
        .await;
    assert_eq!(res.body["status"], "finished", "{}", res.body);
    let res = cashier.post(&v("invoice"), json!({})).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    let invoice = id(&res);
    let total = res.body["total"].clone();
    let pay = api(&format!("invoices/{invoice}/pay"));
    let res = cashier
        .post(
            &pay,
            json!({ "method": "cash", "expected_total": total, "tendered": "100000" }),
        )
        .await;
    assert_eq!(res.body["error"]["code"], "billing.method_payer_mismatch");
    let res = cashier
        .post(&pay, json!({ "method": "bpjs", "expected_total": total }))
        .await;
    assert_eq!(res.body["status"], "paid", "{}", res.body);

    // Deleting a SEP needs a reason and reaches BPJS.
    let s = |p: &str| api(&format!("visits/{second}/{p}"));
    let res = desk.post(&s("sep/delete"), json!({ "reason": " " })).await;
    assert_eq!(res.body["error"]["code"], "common.required");
    let res = desk
        .post(&s("sep/delete"), json!({ "reason": "Salah poli" }))
        .await;
    assert!(res.body["sep"].is_null(), "{}", res.body);
    let calls = mock.calls.lock().unwrap();
    let (_, _, body) = calls.iter().find(|c| c.0 == "DELETE").unwrap();
    assert!(body["request"]["t_sep"]["noSep"].is_string());
}
