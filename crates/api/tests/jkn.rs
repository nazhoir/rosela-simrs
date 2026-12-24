// SPDX-License-Identifier: AGPL-3.0-or-later
//! The Mobile JKN online queue against a mock BPJS gateway: a desk visit
//! added after its SEP with its steps, a cancellation, and the web service
//! Mobile JKN calls (token, queue status, booking, remaining, cancel and
//! check-in). All patient and BPJS data here is made up.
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
    let path = uri
        .path()
        .trim_start_matches("/vclaim/")
        .trim_start_matches("/antrean/")
        .to_owned();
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
        ("POST", ["antrean", _]) => {
            Json(json!({ "metadata": { "code": 200, "message": "Ok" } })).into_response()
        }
        ("POST", ["RencanaKontrol", "insert"]) => answer(
            &headers,
            "200",
            Some(json!({ "noSuratKontrol": format!("0301R0011226K{:06}", next()) })),
        ),
        _ => StatusCode::NOT_FOUND.into_response(),
    }
}

async fn mock_bpjs() -> (String, Mock) {
    let m = Mock::default();
    let app = Router::new().fallback(vclaim).with_state(m.clone());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    (format!("http://{addr}"), m)
}

fn id(res: &Res) -> String {
    res.body["id"].as_str().unwrap().to_owned()
}

#[sqlx::test(migrator = "rosela_db::MIGRATOR")]
async fn the_online_queue_both_ways(pool: PgPool) {
    let (app, router) = app(pool.clone()).await;
    let mut admin = Client::new(router.clone());
    let mut mobile = Client::new(router);
    let f = setup_and_login(&mut admin).await;
    seed_codes(&pool).await;
    let (unit, doctor_employee, schedule) = clinic(&mut admin, &pool, &f, 10).await;
    let mut desk = user_with_role(&mut admin, &f, "loket", "registration_officer").await;
    let mut nurse = user_with_role(&mut admin, &f, "perawat", "nurse").await;
    let mut doctor = user_with_role(&mut admin, &f, "dokter", "doctor").await;
    let handlers = rosela_worker::outbox::Handlers::builtin();
    let (url, mock) = mock_bpjs().await;
    let api = |p: &str| format!("/api/v1/facilities/{f}/{p}");

    // Antrean needs the VClaim settings first.
    let res = admin
        .send(
            "PUT",
            &api("bpjs/antrean"),
            Some(
                json!({ "enabled": true, "antrean_url": format!("{url}/antrean"),
                         "user_key": "kunci-pengguna" }),
            ),
            true,
        )
        .await;
    assert_eq!(res.body["error"]["code"], "bpjs.not_configured");
    admin
        .send(
            "PUT",
            &api("bpjs/settings"),
            Some(json!({ "enabled": true, "environment": "development",
                         "vclaim_url": format!("{url}/vclaim"), "cons_id": CONS_ID,
                         "ppk_code": "0301R001", "secret": SECRET, "user_key": "kunci-pengguna" })),
            true,
        )
        .await;
    let res = admin
        .send(
            "PUT",
            &api("bpjs/antrean"),
            Some(
                json!({ "enabled": true, "antrean_url": format!("{url}/antrean"),
                         "user_key": "kunci-pengguna", "ws_username": "mobilejkn",
                         "ws_password": "pendek" }),
            ),
            true,
        )
        .await;
    assert_eq!(res.body["error"]["code"], "jkn.password_short");
    let res = admin
        .send(
            "PUT",
            &api("bpjs/antrean"),
            Some(
                json!({ "enabled": true, "antrean_url": format!("{url}/antrean"),
                         "user_key": "kunci-pengguna", "ws_username": "mobilejkn",
                         "ws_password": "kata-sandi-contoh-panjang" }),
            ),
            true,
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    assert_eq!(res.body["has_ws_password"], true);
    assert_eq!(res.body["ws_path"], format!("/api/v1/jkn/{f}"));
    assert!(!res.body.to_string().contains("kata-sandi"));
    admin
        .send(
            "PUT",
            &api(&format!("bpjs/units/{unit}")),
            Some(json!({ "code": "INT" })),
            true,
        )
        .await;
    admin
        .send(
            "PUT",
            &api(&format!("bpjs/doctors/{doctor_employee}")),
            Some(json!({ "code": "12345" })),
            true,
        )
        .await;

    // A desk visit joins the online queue once its SEP is issued.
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
    let visit = id(&res);
    let queue_code = res.body["queue_code"].as_str().unwrap().to_owned();
    let v = |p: &str| api(&format!("visits/{visit}/{p}"));
    let res = desk.get(&api("bpjs/referrals?card=0001234567890")).await;
    let r = res.body["items"][0].clone();
    let res = desk
        .post(
            &v("sep"),
            json!({ "card_number": "0001234567890", "basis": "primary_referral",
                    "referral_number": r["number"], "referral_date": r["date"],
                    "referral_ppk": r["from_code"], "diagnosis_code": "I10",
                    "phone": "081200000001" }),
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.body);
    // The doctor starts and finishes.
    nurse.post(&v("start"), json!({})).await;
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
    // Steps sent before the booking wait for it; drain until all are sent.
    for _ in 0..4 {
        rosela_worker::outbox::drain(&app, &handlers).await.unwrap();
        sqlx::query(
            "UPDATE integration.outbox SET next_attempt_at = now() WHERE status = 'pending'",
        )
        .execute(&pool)
        .await
        .unwrap();
    }
    {
        let calls = mock.calls.lock().unwrap();
        let antrean: Vec<&(String, String, Value)> = calls
            .iter()
            .filter(|c| c.1.starts_with("antrean/"))
            .collect();
        assert_eq!(antrean[0].1, "antrean/add", "{calls:?}");
        let add = &antrean[0].2;
        assert_eq!(add["kodepoli"], "INT");
        assert_eq!(add["kodedokter"], 12345);
        assert_eq!(add["jenispasien"], "JKN");
        assert_eq!(add["jeniskunjungan"], 1);
        assert_eq!(add["nomorantrean"], queue_code.as_str());
        assert_eq!(add["nomorreferensi"], r["number"]);
        assert_eq!(add["jampraktek"], "08:00-12:00");
        let tasks: Vec<i64> = antrean
            .iter()
            .filter(|c| c.1 == "antrean/updatewaktu")
            .map(|c| c.2["taskid"].as_i64().unwrap())
            .collect();
        assert_eq!(tasks, [3, 4, 5]);
    }

    // The web service: sign in first.
    let ws = |p: &str| format!("/api/v1/jkn/{f}/{p}");
    let res = mobile
        .send_with(
            "GET",
            &ws("token"),
            None,
            false,
            &[("x-username", "mobilejkn"), ("x-password", "salah")],
        )
        .await;
    assert_eq!(res.body["metadata"]["code"], 201);
    let res = mobile
        .send_with(
            "GET",
            &ws("token"),
            None,
            false,
            &[
                ("x-username", "mobilejkn"),
                ("x-password", "kata-sandi-contoh-panjang"),
            ],
        )
        .await;
    assert_eq!(res.body["metadata"]["code"], 200, "{}", res.body);
    let token = res.body["response"]["token"].as_str().unwrap().to_owned();
    let signed = [("x-username", "mobilejkn"), ("x-token", token.as_str())];
    let res = mobile
        .send_with(
            "POST",
            &ws("antrean/status"),
            Some(
                json!({ "kodepoli": "INT", "kodedokter": 12345, "tanggalperiksa": "2026-01-01",
                         "jampraktek": "08:00-12:00" }),
            ),
            false,
            &[("x-username", "mobilejkn"), ("x-token", "palsu")],
        )
        .await;
    assert_eq!(res.body["metadata"]["code"], 201);

    // A booking a week ahead, on the same weekday.
    let today: time::Date = sqlx::query_scalar(
        "SELECT (now() AT TIME ZONE time_zone)::date FROM core.facility WHERE id = $1::uuid",
    )
    .bind(&f)
    .fetch_one(&pool)
    .await
    .unwrap();
    let day = (today + time::Duration::days(7)).to_string();
    let booking = |nik: &str| {
        json!({ "nomorkartu": "0001234567890", "nik": nik, "nohp": "081200000001",
                "kodepoli": "INT", "tanggalperiksa": day, "kodedokter": 12345,
                "jampraktek": "08:00-12:00", "jeniskunjungan": 1,
                "nomorreferensi": "0301B0011226P000123" })
    };
    let res = mobile
        .send_with(
            "POST",
            &ws("antrean"),
            Some(booking("3301010101019999")),
            false,
            &signed,
        )
        .await;
    assert_eq!(res.body["metadata"]["code"], 202, "{}", res.body);
    let mut bad = booking("3301010101010007");
    bad["jampraktek"] = json!("13:00-15:00");
    let res = mobile
        .send_with("POST", &ws("antrean"), Some(bad), false, &signed)
        .await;
    assert_eq!(res.body["metadata"]["code"], 201);
    let res = mobile
        .send_with(
            "POST",
            &ws("antrean"),
            Some(booking("3301010101010007")),
            false,
            &signed,
        )
        .await;
    assert_eq!(res.body["metadata"]["code"], 200, "{}", res.body);
    let code = res.body["response"]["kodebooking"]
        .as_str()
        .unwrap()
        .to_owned();
    assert_eq!(res.body["response"]["angkaantrean"], 1);
    assert_eq!(res.body["response"]["kuotajkn"], 10);
    let res = mobile
        .send_with(
            "POST",
            &ws("antrean"),
            Some(booking("3301010101010007")),
            false,
            &signed,
        )
        .await;
    assert_eq!(res.body["metadata"]["code"], 201);
    let res = mobile
        .send_with(
            "POST",
            &ws("antrean/status"),
            Some(
                json!({ "kodepoli": "INT", "kodedokter": "12345", "tanggalperiksa": day,
                         "jampraktek": "08:00-12:00" }),
            ),
            false,
            &signed,
        )
        .await;
    assert_eq!(res.body["response"]["totalantrean"], 1, "{}", res.body);
    assert_eq!(res.body["response"]["sisakuotajkn"], 9);
    let res = mobile
        .send_with(
            "POST",
            &ws("antrean/sisa"),
            Some(json!({ "kodebooking": code })),
            false,
            &signed,
        )
        .await;
    assert_eq!(res.body["response"]["sisaantrean"], 0, "{}", res.body);
    let res = mobile
        .send_with(
            "POST",
            &ws("antrean/checkin"),
            Some(json!({ "kodebooking": code, "waktu": 1 })),
            false,
            &signed,
        )
        .await;
    assert_eq!(res.body["metadata"]["code"], 201);
    let res = mobile
        .send_with(
            "POST",
            &ws("antrean/batal"),
            Some(json!({ "kodebooking": code, "keterangan": "Berhalangan" })),
            false,
            &signed,
        )
        .await;
    assert_eq!(res.body["metadata"]["code"], 200, "{}", res.body);
    let res = mobile
        .send_with(
            "POST",
            &ws("antrean/sisa"),
            Some(json!({ "kodebooking": code })),
            false,
            &signed,
        )
        .await;
    assert_eq!(res.body["metadata"]["message"], "Antrean sudah dibatalkan");

    // A desk visit cancelled after its SEP is cancelled at BPJS too.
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
            json!({ "patient_id": other, "unit_id": unit, "schedule_id": schedule, "payer": "bpjs" }),
        )
        .await;
    let second = id(&res);
    desk.post(
        &api(&format!("visits/{second}/sep")),
        json!({ "card_number": "0001234567891", "basis": "primary_referral",
                "referral_number": r["number"], "referral_date": r["date"],
                "referral_ppk": r["from_code"], "diagnosis_code": "I10", "phone": "081200000002" }),
    )
    .await;
    let res = desk
        .post(
            &api(&format!("visits/{second}/cancel")),
            json!({ "reason": "Pasien pulang" }),
        )
        .await;
    assert_eq!(res.body["status"], "cancelled", "{}", res.body);
    for _ in 0..3 {
        rosela_worker::outbox::drain(&app, &handlers).await.unwrap();
        sqlx::query(
            "UPDATE integration.outbox SET next_attempt_at = now() WHERE status = 'pending'",
        )
        .execute(&pool)
        .await
        .unwrap();
    }
    let calls = mock.calls.lock().unwrap();
    let cancel = calls.iter().find(|c| c.1 == "antrean/batal").unwrap();
    assert_eq!(cancel.2["keterangan"], "Pasien pulang");
}
