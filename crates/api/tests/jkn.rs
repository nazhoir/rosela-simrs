// SPDX-License-Identifier: AGPL-3.0-or-later
//! The Mobile JKN online queue against a mock BPJS gateway: a desk visit
//! added after its SEP with its steps, a cancellation, and the web service
//! Mobile JKN calls (token, queue status, booking, remaining, cancel and
//! check-in). All patient and BPJS data here is made up.
#![allow(clippy::unwrap_used)]

mod common;

use common::bpjs_gateway::{CONS_ID, SECRET, mock_bpjs};
use common::*;
use http::StatusCode;
use serde_json::{Value, json};
use sqlx::PgPool;

#[sqlx::test(migrator = "rosela_db::MIGRATOR")]
async fn the_online_queue_both_ways(pool: PgPool) {
    let (app, router) = app(pool.clone()).await;
    let mut admin = Client::new(router.clone());
    let mut mobile = Client::new(router.clone());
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

    // Guessing the password locks the address, also for the right one.
    // The token given before keeps working: the bookings below use it.
    for _ in 0..5 {
        let res = mobile
            .send_with(
                "GET",
                &ws("token"),
                None,
                false,
                &[("x-username", "tebakan"), ("x-password", "salah")],
            )
            .await;
        assert_eq!(
            res.body["metadata"]["message"],
            "Username atau password tidak sesuai"
        );
    }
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
    assert_eq!(res.body["metadata"]["code"], 201, "{}", res.body);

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

    // Bookings that arrive together do not overfill the schedule.
    sqlx::query("UPDATE core.practice_schedule SET quota = 1 WHERE id = $1::uuid")
        .bind(&schedule)
        .execute(&pool)
        .await
        .unwrap();
    let niks: Vec<String> = (101..=104).map(|n| format!("330101010101{n:04}")).collect();
    for nik in &niks {
        let res = admin
            .post(&api("patients"), patient_body(nik, "Pasien Contoh"))
            .await;
        assert_eq!(res.status, StatusCode::CREATED, "{}", res.body);
    }
    // Opening connections would space the bookings out.
    let mut open = Vec::new();
    for _ in 0..4 {
        open.push(app.db.acquire().await.unwrap());
    }
    drop(open);
    let mut together = tokio::task::JoinSet::new();
    for nik in &niks {
        let (path, body, token) = (ws("antrean"), booking(nik), token.clone());
        let mut phone = Client::new(router.clone());
        together.spawn(async move {
            phone
                .send_with(
                    "POST",
                    &path,
                    Some(body),
                    false,
                    &[("x-username", "mobilejkn"), ("x-token", &token)],
                )
                .await
                .body["metadata"]["code"]
                .clone()
        });
    }
    let codes = together.join_all().await;
    assert_eq!(codes.iter().filter(|c| **c == 200).count(), 1, "{codes:?}");
    sqlx::query("UPDATE core.practice_schedule SET quota = 10 WHERE id = $1::uuid")
        .bind(&schedule)
        .execute(&pool)
        .await
        .unwrap();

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
