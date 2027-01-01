// SPDX-License-Identifier: AGPL-3.0-or-later
//! What surrounds a visit: appointments, referrals, consultations and
//! scanned documents. All patient data here is made up.
#![allow(clippy::unwrap_used)]

mod common;

use axum::body::Body;
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use common::*;
use http::StatusCode;
use http_body_util::BodyExt;
use serde_json::{Value, json};
use sqlx::PgPool;
use tower::ServiceExt;

async fn day(pool: &PgPool, ahead: i32) -> String {
    sqlx::query_scalar("SELECT ((now() AT TIME ZONE 'Asia/Jakarta')::date + $1)::text")
        .bind(ahead)
        .fetch_one(pool)
        .await
        .unwrap()
}

async fn patient(c: &mut Client, f: &str, nik: &str, name: &str) -> String {
    id(&c
        .post(
            &format!("/api/v1/facilities/{f}/patients"),
            patient_body(nik, name),
        )
        .await)
}

#[sqlx::test(migrator = "rosela_db::MIGRATOR")]
async fn an_appointment_holds_a_place_and_becomes_a_visit(pool: PgPool) {
    let (_app, router) = app(pool.clone()).await;
    let mut admin = Client::new(router);
    let f = setup_and_login(&mut admin).await;
    // Two places a day.
    let (unit, _, schedule) = clinic(&mut admin, &pool, &f, 2).await;
    let base = format!("/api/v1/facilities/{f}");
    let url = format!("{base}/appointments");
    let budi = patient(&mut admin, &f, "3301010101010002", "Budi Contoh").await;
    let tuti = patient(&mut admin, &f, "3301010101010003", "Tuti Contoh").await;
    let today = day(&pool, 0).await;
    let next_week = day(&pool, 7).await;
    let booking = |who: Value, day: &str| {
        let mut b =
            json!({ "unit_id": unit, "schedule_id": schedule, "day": day, "payer": "self_pay" });
        b.as_object_mut()
            .unwrap()
            .extend(who.as_object().unwrap().clone());
        b
    };

    // Someone who was never here leaves a name and a number to call.
    let res = admin
        .post(&url, booking(json!({ "full_name": "Rina Contoh" }), &today))
        .await;
    assert_eq!(res.body["error"]["code"], "visit.appointment_phone");
    let rina = json!({ "full_name": "Rina Contoh", "phone": "081234567890" });
    let res = admin.post(&url, booking(rina.clone(), &today)).await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.body);
    let rina_booked = id(&res);

    // Not in the past, and only on a day the doctor practises.
    let res = admin
        .post(&url, booking(rina.clone(), &day(&pool, -1).await))
        .await;
    assert_eq!(res.body["error"]["code"], "visit.appointment_day");
    let res = admin
        .post(&url, booking(rina.clone(), &day(&pool, 1).await))
        .await;
    assert_eq!(res.body["error"]["code"], "visit.appointment_schedule");

    let res = admin
        .post(&url, booking(json!({ "patient_id": budi }), &today))
        .await;
    assert_eq!(res.body["mrn"], "00-00-00-01");
    let budi_booked = id(&res);
    let res = admin
        .post(&url, booking(json!({ "patient_id": budi }), &today))
        .await;
    assert_eq!(res.status, StatusCode::CONFLICT);

    let res = admin.get(&format!("{base}/schedules?day={today}")).await;
    assert_eq!(res.body["items"][0]["booked"], 2);

    // Both places are taken, for an appointment and for a walk-in.
    let res = admin
        .post(&url, booking(json!({ "patient_id": tuti }), &today))
        .await;
    assert_eq!(res.body["error"]["code"], "visit.quota_full");
    let visits = format!("{base}/visits");
    let walk_in =
        |who: &str| json!({ "patient_id": who, "unit_id": unit, "schedule_id": schedule });
    let res = admin.post(&visits, walk_in(&tuti)).await;
    assert_eq!(res.body["error"]["code"], "visit.quota_full");

    // Budi goes to the desk without a word about it and gets the place.
    let res = admin.post(&visits, walk_in(&budi)).await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.body);
    let visit = id(&res);
    let list = admin.get(&url).await;
    let find = |body: &Value, id: &str| {
        body["items"]
            .as_array()
            .unwrap()
            .iter()
            .find(|a| a["id"] == id)
            .unwrap()
            .clone()
    };
    let a = find(&list.body, &budi_booked);
    assert_eq!(a["status"], "arrived");
    assert_eq!(a["visit_id"], visit.as_str());
    assert_eq!(a["schedule_id"], schedule.as_str());

    // Rina needs a record first.
    let arrive = format!("{url}/{rina_booked}/arrive");
    let res = admin.post(&arrive, json!({})).await;
    assert_eq!(res.body["error"]["code"], "visit.appointment_patient");
    let record = patient(&mut admin, &f, "3301010101010004", "Rina Contoh").await;
    let res = admin.post(&arrive, json!({ "patient_id": record })).await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.body);
    assert_eq!(res.body["patient_name"], "Rina Contoh");
    assert_eq!(res.body["queue_number"], 2);
    let res = admin.post(&arrive, json!({})).await;
    assert_eq!(res.body["error"]["code"], "visit.appointment_closed");

    // Moved to next week, then cancelled.
    let res = admin
        .post(&url, booking(json!({ "patient_id": tuti }), &next_week))
        .await;
    let later = id(&res);
    let res = admin
        .post(&format!("{url}/{later}/arrive"), json!({}))
        .await;
    assert_eq!(res.body["error"]["code"], "visit.appointment_not_today");
    let mut moved = booking(json!({ "patient_id": tuti }), &next_week);
    moved["note"] = json!("Bawa hasil lab");
    let res = admin
        .send("PUT", &format!("{url}/{later}"), Some(moved), true)
        .await;
    assert_eq!(res.body["note"], "Bawa hasil lab");
    let res = admin
        .post(
            &format!("{url}/{later}/cancel"),
            json!({ "reason": "Dokter cuti" }),
        )
        .await;
    assert_eq!(res.body["status"], "cancelled");
    // Whoever did not come is told apart.
    sqlx::query("UPDATE visit.appointment SET day = day - 14, status = 'booked', cancelled_reason = NULL WHERE id = $1::uuid")
        .bind(&later)
        .execute(&pool)
        .await
        .unwrap();
    let past = day(&pool, -7).await;
    let res = admin.get(&format!("{url}?from={past}")).await;
    assert_eq!(res.body["items"][0]["status"], "absent");
}

#[sqlx::test(migrator = "rosela_db::MIGRATOR")]
async fn referrals_and_consultations_belong_to_a_visit(pool: PgPool) {
    let (_app, router) = app(pool.clone()).await;
    let mut admin = Client::new(router);
    let f = setup_and_login(&mut admin).await;
    let (unit, employee, schedule) = clinic(&mut admin, &pool, &f, 20).await;
    let base = format!("/api/v1/facilities/{f}");
    let budi = patient(&mut admin, &f, "3301010101010002", "Budi Contoh").await;
    let visit = id(&admin
        .post(
            &format!("{base}/visits"),
            json!({ "patient_id": budi, "unit_id": unit, "schedule_id": schedule }),
        )
        .await);

    // ----- referrals
    let mut desk = user_with_role(&mut admin, &f, "loket", "registration_officer").await;
    let of_visit = format!("{base}/visits/{visit}/referrals");
    let coming = json!({ "direction": "in", "number": "440/12/PKM", "other_facility": "Puskesmas Contoh",
                         "kind": "non_surgical", "diagnosis": "Hipertensi" });
    let res = desk.post(&of_visit, coming.clone()).await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.body);
    let incoming = id(&res);
    let res = desk.post(&of_visit, coming.clone()).await;
    assert_eq!(res.body["error"]["code"], "visit.referral_exists");
    let mut nurse = user_with_role(&mut admin, &f, "perawat", "nurse").await;
    let res = nurse
        .post(
            &of_visit,
            json!({ "direction": "out", "other_facility": "RS Contoh", "kind": "surgical",
                    "diagnosis": "Apendisitis akut", "transport": "our_ambulance" }),
        )
        .await;
    assert!(res.body["number"].as_str().unwrap().starts_with("RJ"));
    // A mistake is taken back, and the right one goes in its place.
    let res = desk
        .post(
            &format!("{base}/referrals/{incoming}/void"),
            json!({ "reason": "Salah pasien" }),
        )
        .await;
    assert_eq!(res.status, StatusCode::NO_CONTENT);
    assert_eq!(
        desk.post(&of_visit, coming).await.status,
        StatusCode::CREATED
    );
    let res = desk.get(&format!("{base}/referrals?direction=out")).await;
    assert_eq!(res.body["items"].as_array().unwrap().len(), 1);
    let mut cashier = user_with_role(&mut admin, &f, "kasir", "cashier").await;
    assert_eq!(
        cashier.get(&format!("{base}/referrals")).await.status,
        StatusCode::FORBIDDEN
    );

    // ----- consultations
    let mut doctor = user_with_role(&mut admin, &f, "dokter", "doctor").await;
    let of_visit = format!("{base}/visits/{visit}/consultations");
    let res = nurse
        .post(
            &of_visit,
            json!({ "kind": "nursing", "practitioner_id": employee, "urgent": true,
                    "question": "Tekanan darah 180/110", "background": "Riwayat hipertensi",
                    "assessment": "Hipertensi berat", "recommendation": "Mohon terapi" }),
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.body);
    assert_eq!(res.body["purpose"], "report");
    let report = id(&res);
    let answer = format!("{base}/consultations/{report}/answer");
    let reply = json!({ "answer": "Berikan amlodipin 10 mg", "diagnosis": "Hipertensi derajat 2" });
    assert_eq!(
        nurse.post(&answer, reply.clone()).await.status,
        StatusCode::FORBIDDEN
    );
    let res = doctor.post(&answer, reply.clone()).await;
    assert_eq!(res.body["status"], "answered", "{}", res.body);
    assert_eq!(
        doctor.post(&answer, reply).await.body["error"]["code"],
        "emr.consultation_closed"
    );
    // The database keeps an answer as it is.
    assert!(
        sqlx::query("UPDATE emr.consultation SET answer = 'x' WHERE id = $1::uuid")
            .bind(&report)
            .execute(&pool)
            .await
            .is_err()
    );

    let ask = json!({ "kind": "medical", "practitioner_id": employee, "question": "Mohon opini" });
    let res = doctor.post(&of_visit, ask.clone()).await;
    assert_eq!(res.body["error"]["code"], "emr.consultation_purpose");
    let mut ask = ask;
    ask["purpose"] = json!("opinion");
    let asked = id(&doctor.post(&of_visit, ask).await);
    let res = doctor
        .post(
            &format!("{base}/consultations/{asked}/answer"),
            json!({ "answer": "Setuju" }),
        )
        .await;
    assert_eq!(res.body["error"]["code"], "emr.consultation_own");
    let res = nurse
        .post(
            &format!("{base}/consultations/{asked}/cancel"),
            json!({ "reason": "Batal" }),
        )
        .await;
    assert_eq!(res.body["error"]["code"], "emr.consultation_not_own");
    let res = doctor
        .get(&format!("{base}/consultations?status=requested"))
        .await;
    assert_eq!(res.body["items"].as_array().unwrap().len(), 1);
    assert_eq!(res.body["items"][0]["is_mine"], true);
    let res = doctor.get(&format!("{base}/consultations?mine=true")).await;
    assert_eq!(res.body["items"], json!([]));
}

#[sqlx::test(migrator = "rosela_db::MIGRATOR")]
async fn documents_are_kept_and_opened(pool: PgPool) {
    let (_app, router) = app(pool.clone()).await;
    let mut admin = Client::new(router);
    let f = setup_and_login(&mut admin).await;
    let base = format!("/api/v1/facilities/{f}");
    let budi = patient(&mut admin, &f, "3301010101010002", "Budi Contoh").await;
    let url = format!("{base}/patients/{budi}/files");
    let mut desk = user_with_role(&mut admin, &f, "loket", "registration_officer").await;
    let mut nurse = user_with_role(&mut admin, &f, "perawat", "nurse").await;
    let file = |content: &[u8]| json!({ "category": "identity", "title": "KTP", "content": STANDARD.encode(content) });

    let res = desk.post(&url, file(b"<html><script>")).await;
    assert_eq!(res.body["error"]["code"], "emr.file_kind");
    // Larger than what other requests may hold.
    let mut scan = b"%PDF-1.7\n".to_vec();
    scan.resize(3 * 1024 * 1024, b' ');
    let res = desk.post(&url, file(&scan)).await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.body);
    assert_eq!(res.body["media_type"], "application/pdf");
    let card = id(&res);
    let res = desk.post(&url, file(&scan)).await;
    assert_eq!(res.body["error"]["code"], "emr.file_exists");
    let mut huge = b"%PDF-1.7\n".to_vec();
    huge.resize(10 * 1024 * 1024 + 1, b' ');
    let res = desk.post(&url, file(&huge)).await;
    assert_eq!(res.body["error"]["code"], "emr.file_too_large");

    let result = id(&nurse
        .post(
            &url,
            json!({ "category": "result", "title": "Hasil lab luar",
                    "content": STANDARD.encode(b"\xff\xd8\xff\xe0 foto") }),
        )
        .await);
    // The desk sees what it scanned, the nurse sees everything.
    let count = |res: &Res| res.body["items"].as_array().unwrap().len();
    assert_eq!(count(&desk.get(&url).await), 1);
    assert_eq!(count(&nurse.get(&url).await), 2);
    let open = |id: &str| format!("{base}/files/{id}");
    assert_eq!(desk.get(&open(&result)).await.status, StatusCode::NOT_FOUND);
    let req = nurse.request("GET", &open(&card), false);
    let res = nurse
        .router
        .clone()
        .oneshot(req.body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    assert_eq!(res.headers()["content-type"], "application/pdf");
    assert_eq!(res.headers()["x-content-type-options"], "nosniff");
    let body = res.into_body().collect().await.unwrap().to_bytes();
    assert_eq!(body.as_ref(), scan.as_slice());
    let reads: i64 =
        sqlx::query_scalar("SELECT count(*) FROM audit.event WHERE action = 'emr.file.read'")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(reads, 1);

    let res = nurse
        .post(
            &format!("{}/remove", open(&result)),
            json!({ "reason": "Milik pasien lain" }),
        )
        .await;
    assert_eq!(res.status, StatusCode::NO_CONTENT);
    assert_eq!(count(&nurse.get(&url).await), 1);
    assert_eq!(
        nurse.get(&open(&result)).await.status,
        StatusCode::NOT_FOUND
    );
}
