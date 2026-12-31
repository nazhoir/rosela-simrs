// SPDX-License-Identifier: AGPL-3.0-or-later
//! The polyclinic queue: triage, calls and examination, the queue display
//! and the self-service kiosk. All patient data here is made up.
#![allow(clippy::unwrap_used)]

mod common;

use common::*;
use http::StatusCode;
use serde_json::json;
use sqlx::PgPool;

/// Registers patients at the desk and returns their visit IDs.
async fn queue_of(c: &mut Client, f: &str, unit: &str, schedule: &str, n: usize) -> Vec<String> {
    let mut out = Vec::new();
    for i in 0..n {
        let res = c
            .post(
                &format!("/api/v1/facilities/{f}/patients"),
                patient_body(
                    &format!("33010101010100{:02}", i + 1),
                    &format!("Siti Contoh {i}"),
                ),
            )
            .await;
        let patient = res.body["id"].as_str().unwrap().to_owned();
        let res = c
            .post(
                &format!("/api/v1/facilities/{f}/visits"),
                json!({ "patient_id": patient, "unit_id": unit, "schedule_id": schedule }),
            )
            .await;
        assert_eq!(res.status, StatusCode::CREATED, "{}", res.body);
        out.push(res.body["id"].as_str().unwrap().to_owned());
    }
    out
}

#[sqlx::test(migrator = "rosela_db::MIGRATOR")]
async fn triage_calls_and_examination(pool: PgPool) {
    let (app, router) = app(pool.clone()).await;
    let mut admin = Client::new(router);
    let f = setup_and_login(&mut admin).await;
    let (unit, _doctor, schedule) = clinic(&mut admin, &pool, &f, 10).await;
    let visits = queue_of(&mut admin, &f, &unit, &schedule, 3).await;
    let mut nurse = user_with_role(&mut admin, &f, "perawat", "nurse").await;
    let mut cashier = user_with_role(&mut admin, &f, "kasir", "cashier").await;
    let mut events = app
        .events
        .subscribe_facility_queue(f.parse().unwrap())
        .await
        .unwrap();

    // Vital signs: checked against plausible ranges.
    let vitals = format!("/api/v1/facilities/{f}/visits/{}/vitals", visits[1]);
    let res = nurse
        .post(&vitals, json!({ "systolic": 1300, "diastolic": 85 }))
        .await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(res.body["error"]["code"], "emr.vital_out_of_range");
    assert_eq!(res.body["error"]["params"]["field"], "systolic");
    let res = nurse.post(&vitals, json!({ "systolic": 130 })).await;
    assert_eq!(res.body["error"]["code"], "emr.blood_pressure_incomplete");
    let res = nurse.post(&vitals, json!({})).await;
    assert_eq!(res.body["error"]["code"], "emr.vitals_empty");
    let res = nurse
        .post(
            &vitals,
            json!({ "systolic": 130, "diastolic": 85, "pulse": 88, "temperature": "36.8",
                    "weight": "62.5", "height": "158" }),
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.body);
    assert_eq!(res.body["bmi"], 25.0);
    assert_eq!(res.body["temperature"], "36.8");
    assert_eq!(
        cashier.post(&vitals, json!({ "pulse": 80 })).await.status,
        StatusCode::FORBIDDEN
    );
    // A correction replaces the earlier entry; both stay in the record.
    nurse
        .post(&vitals, json!({ "systolic": 128, "diastolic": 84 }))
        .await;
    let res = nurse.get(&vitals).await;
    let list = res.body["items"].as_array().unwrap();
    assert_eq!(list.len(), 2);
    assert_eq!(list[0]["is_current"], true);
    assert_eq!(list[1]["is_current"], false);

    let queue = format!("/api/v1/facilities/{f}/queue?unit_id={unit}");
    let res = nurse.get(&queue).await;
    let items = res.body["items"].as_array().unwrap();
    assert_eq!(items[1]["visit"]["status"], "ready");
    assert_eq!(items[1]["vitals"]["systolic"], 128);
    assert!(items[0]["vitals"].is_null());
    // Without the medical record permission the queue has no vital signs.
    let res = cashier.get(&queue).await;
    assert!(res.body["items"][1]["vitals"].is_null());

    // Call next takes the patient who is ready, ahead of the first number.
    let res = nurse
        .post(
            &format!("/api/v1/facilities/{f}/queue/call-next"),
            json!({ "unit_id": unit }),
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    assert_eq!(res.body["queue_code"], "PD-002");
    assert_eq!(res.body["status"], "called");
    assert_eq!(res.body["call_count"], 1);
    let mut called = None;
    for _ in 0..4 {
        let e = tokio::time::timeout(std::time::Duration::from_secs(2), events.next())
            .await
            .unwrap()
            .unwrap();
        if e.name == "queue.called" {
            called = Some(e.data);
            break;
        }
    }
    let called = called.expect("queue.called event");
    assert_eq!(called["queue_code"], "PD-002");
    assert_eq!(called["initials"], "S. C.");
    assert_eq!(called["call_voice"], "devices");
    assert!(!called.to_string().contains("Siti"));

    let step = |v: &str, s: &str| format!("/api/v1/facilities/{f}/visits/{v}/{s}");
    let res = nurse.post(&step(&visits[1], "call"), json!({})).await;
    assert_eq!(res.body["call_count"], 2);
    let res = nurse.post(&step(&visits[1], "skip"), json!({})).await;
    assert_eq!(res.body["status"], "skipped");
    let res = nurse.post(&step(&visits[1], "finish"), json!({})).await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(res.body["error"]["code"], "visit.status_invalid");
    nurse.post(&step(&visits[1], "call"), json!({})).await;
    let res = nurse.post(&step(&visits[1], "start"), json!({})).await;
    assert_eq!(res.body["status"], "in_exam");
    assert!(res.body["exam_started_at"].is_string());
    // The examination cannot end without a primary diagnosis.
    let res = nurse.post(&step(&visits[1], "finish"), json!({})).await;
    assert_eq!(res.status, StatusCode::CONFLICT);
    assert_eq!(res.body["error"]["code"], "emr.primary_diagnosis_required");
    seed_codes(&pool).await;
    let res = admin
        .post(
            &format!("/api/v1/facilities/{f}/visits/{}/diagnoses", visits[1]),
            json!({ "code": "i10", "kind": "primary" }),
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.body);
    let res = nurse.post(&step(&visits[1], "finish"), json!({})).await;
    assert_eq!(res.body["status"], "finished");
    let res = nurse.post(&vitals, json!({ "pulse": 80 })).await;
    assert_eq!(res.status, StatusCode::CONFLICT);
    assert_eq!(res.body["error"]["code"], "visit.closed");

    // The next call takes the first waiting number.
    let res = nurse
        .post(
            &format!("/api/v1/facilities/{f}/queue/call-next"),
            json!({ "unit_id": unit }),
        )
        .await;
    assert_eq!(res.body["queue_code"], "PD-001");
    assert_eq!(
        cashier
            .post(&step(&visits[2], "call"), json!({}))
            .await
            .status,
        StatusCode::FORBIDDEN
    );
}

#[sqlx::test(migrator = "rosela_db::MIGRATOR")]
async fn queue_display_shows_numbers_and_initials_only(pool: PgPool) {
    let (_app, router) = app(pool.clone()).await;
    let mut admin = Client::new(router.clone());
    let f = setup_and_login(&mut admin).await;
    let (unit, _doctor, schedule) = clinic(&mut admin, &pool, &f, 10).await;
    let visits = queue_of(&mut admin, &f, &unit, &schedule, 3).await;
    admin
        .post(
            &format!("/api/v1/facilities/{f}/visits/{}/call", visits[0]),
            json!({}),
        )
        .await;
    let display = paired_device(&mut admin, &f, "queue_display").await;
    let mut d = Client::new(router);
    let res = d
        .send_with(
            "GET",
            "/api/v1/devices/display/board",
            None,
            false,
            &[("authorization", &display)],
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    let board = &res.body["items"][0];
    assert_eq!(board["unit_name"], "Poli Penyakit Dalam");
    assert_eq!(board["calling"]["queue_code"], "PD-001");
    assert_eq!(board["calling"]["initials"], "S. C.");
    assert_eq!(board["waiting"], 2);
    assert_eq!(board["next"][0]["queue_code"], "PD-002");
    let text = res.body.to_string();
    assert!(
        !text.contains("Siti") && !text.contains("00-00-00"),
        "{text}"
    );

    // A display cannot use the kiosk, and a person's session cannot use either.
    let res = d
        .send_with(
            "GET",
            "/api/v1/devices/kiosk/services",
            None,
            false,
            &[("authorization", &display)],
        )
        .await;
    assert_eq!(res.status, StatusCode::FORBIDDEN);
    assert_eq!(
        admin.get("/api/v1/devices/display/board").await.status,
        StatusCode::UNAUTHORIZED
    );
}

#[sqlx::test(migrator = "rosela_db::MIGRATOR")]
async fn kiosk_issues_numbers_to_returning_patients(pool: PgPool) {
    let (_app, router) = app(pool.clone()).await;
    let mut admin = Client::new(router.clone());
    let f = setup_and_login(&mut admin).await;
    let (unit, _doctor, schedule) = clinic(&mut admin, &pool, &f, 2).await;
    queue_of(&mut admin, &f, &unit, &schedule, 1).await;
    let res = admin
        .post(
            &format!("/api/v1/facilities/{f}/patients"),
            patient_body("3301010101010099", "Agus Contoh"),
        )
        .await;
    let mrn = res.body["mrn"].as_str().unwrap().to_owned();
    let kiosk = paired_device(&mut admin, &f, "kiosk").await;
    let mut k = Client::new(router);
    let h = [("authorization", kiosk.as_str())];

    let res = k
        .send_with("GET", "/api/v1/devices/kiosk/services", None, false, &h)
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    assert_eq!(res.body["items"][0]["unit_id"], unit.as_str());
    assert_eq!(res.body["items"][0]["schedules"][0]["remaining"], 1);

    // A wrong birth date looks the same as an unknown patient.
    let res = k
        .send_with(
            "POST",
            "/api/v1/devices/kiosk/identify",
            Some(json!({ "identifier": "3301010101010099", "birth_date": "1980-01-01" })),
            false,
            &h,
        )
        .await;
    assert_eq!(res.status, StatusCode::NOT_FOUND);
    assert_eq!(res.body["error"]["code"], "kiosk.patient_not_found");
    let res = k
        .send_with(
            "POST",
            "/api/v1/devices/kiosk/identify",
            Some(json!({ "identifier": mrn.replace('-', ""), "birth_date": "1972-03-14" })),
            false,
            &h,
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    assert_eq!(res.body["initials"], "A. C.");
    assert!(res.body.get("full_name").is_none());

    let res = k
        .send_with(
            "POST",
            "/api/v1/devices/kiosk/visits",
            Some(
                json!({ "identifier": "3301010101010099", "birth_date": "1972-03-14",
                         "unit_id": unit, "schedule_id": schedule }),
            ),
            false,
            &h,
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.body);
    assert_eq!(res.body["queue_code"], "PD-002");
    assert_eq!(res.body["ahead"], 1);
    let res = admin
        .get(&format!("/api/v1/facilities/{f}/visits?unit_id={unit}"))
        .await;
    assert_eq!(res.body["items"][1]["source"], "kiosk");

    // The quota is now full for everyone.
    let res = k
        .send_with("GET", "/api/v1/devices/kiosk/services", None, false, &h)
        .await;
    assert_eq!(res.body["items"][0]["schedules"][0]["remaining"], 0);
}

#[sqlx::test(migrator = "rosela_db::MIGRATOR")]
async fn triage_at_the_same_moment_keeps_one_current_entry(pool: PgPool) {
    let (_app, router) = app(pool.clone()).await;
    let mut admin = Client::new(router.clone());
    let f = setup_and_login(&mut admin).await;
    let (unit, doctor, schedule) = clinic(&mut admin, &pool, &f, 10).await;
    let visits = queue_of(&mut admin, &f, &unit, &schedule, 1).await;
    let nurse = user_with_role(&mut admin, &f, "perawat", "nurse").await;
    let url = format!("/api/v1/facilities/{f}/visits/{}/vitals", visits[0]);
    let mut a = Client::new(router.clone());
    a.cookies = nurse.cookies.clone();
    a.csrf = nurse.csrf.clone();
    let mut b = Client::new(router.clone());
    b.cookies = nurse.cookies.clone();
    b.csrf = nurse.csrf.clone();
    let (ra, rb) = tokio::join!(
        a.post(&url, json!({ "systolic": 120, "diastolic": 80 })),
        b.post(&url, json!({ "systolic": 130, "diastolic": 85 })),
    );
    assert_eq!(
        (ra.status, rb.status),
        (StatusCode::CREATED, StatusCode::CREATED)
    );
    let current: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM emr.vital_sign WHERE visit_id = $1::uuid AND replaced_by IS NULL",
    )
    .bind(&visits[0])
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(current, 1);

    // A deactivated doctor's schedule is not offered at the kiosk.
    admin
        .send(
            "PUT",
            &format!("/api/v1/facilities/{f}/employees/{doctor}"),
            Some(
                json!({ "full_name": "dr. Contoh Dokter, Sp.PD", "profession": "Dokter",
                         "practitioner_kind": "specialist", "is_active": false }),
            ),
            true,
        )
        .await;
    let kiosk = paired_device(&mut admin, &f, "kiosk").await;
    let mut d = Client::new(router.clone());
    let res = d
        .send_with(
            "GET",
            "/api/v1/devices/kiosk/services",
            None,
            false,
            &[("authorization", &kiosk)],
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    let offered = res.body["items"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|u| u["schedules"].as_array().unwrap().clone())
        .count();
    assert_eq!(offered, 0);
}

#[sqlx::test(migrator = "rosela_db::MIGRATOR")]
async fn devices_serve_only_the_units_they_are_placed_at(pool: PgPool) {
    let (_app, router) = app(pool.clone()).await;
    let mut admin = Client::new(router.clone());
    let f = setup_and_login(&mut admin).await;
    let (internal, doctor, schedule) = clinic(&mut admin, &pool, &f, 10).await;
    queue_of(&mut admin, &f, &internal, &schedule, 1).await;
    let res = admin
        .post(
            &format!("/api/v1/facilities/{f}/units"),
            json!({ "code": "POLI-GIGI", "name": "Poli Gigi", "kind": "outpatient", "queue_prefix": "G" }),
        )
        .await;
    let dental = res.body["id"].as_str().unwrap().to_owned();
    let res = admin
        .post(
            &format!("/api/v1/facilities/{f}/schedules"),
            json!({ "unit_id": dental, "employee_id": doctor, "weekday": weekday(&pool).await,
                    "starts_at": "13:00", "ends_at": "15:00", "quota": 5 }),
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.body);
    let dental_schedule = res.body["id"].as_str().unwrap().to_owned();
    let res = admin
        .post(
            &format!("/api/v1/facilities/{f}/units"),
            json!({ "code": "TU", "name": "Tata Usaha", "kind": "administration" }),
        )
        .await;
    let office = res.body["id"].as_str().unwrap().to_owned();

    // A voice-only display at the dental clinic.
    let display = paired_device_with(
        &mut admin,
        &f,
        json!({ "name": "Speaker poli gigi", "kind": "queue_display", "mode": "voice_only",
                "unit_ids": [dental] }),
    )
    .await;
    let mut d = Client::new(router.clone());
    let h = [("authorization", display.as_str())];
    let res = d
        .send_with("GET", "/api/v1/devices/me", None, false, &h)
        .await;
    assert_eq!(res.body["mode"], "voice_only");
    assert_eq!(res.body["unit_ids"], json!([dental]));
    let res = d
        .send_with("GET", "/api/v1/devices/display/board", None, false, &h)
        .await;
    let items = res.body["items"].as_array().unwrap();
    assert_eq!(items.len(), 1, "{}", res.body);
    assert_eq!(items[0]["unit_name"], "Poli Gigi");

    // A kiosk at the internal medicine clinic offers only that clinic.
    let res = admin
        .post(
            &format!("/api/v1/facilities/{f}/devices"),
            json!({ "name": "APM poli dalam", "kind": "kiosk", "mode": "voice_only",
                    "unit_ids": [internal] }),
        )
        .await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", res.body);
    let kiosk = paired_device_with(
        &mut admin,
        &f,
        json!({ "name": "APM poli dalam", "kind": "kiosk", "unit_ids": [internal] }),
    )
    .await;
    let mut k = Client::new(router.clone());
    let hk = [("authorization", kiosk.as_str())];
    let res = k
        .send_with("GET", "/api/v1/devices/kiosk/services", None, false, &hk)
        .await;
    let items = res.body["items"].as_array().unwrap();
    assert_eq!(items.len(), 1, "{}", res.body);
    assert_eq!(items[0]["unit_id"], internal.as_str());
    let res = admin
        .post(
            &format!("/api/v1/facilities/{f}/patients"),
            patient_body("3301010101010099", "Agus Contoh"),
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.body);
    let res = k
        .send_with(
            "POST",
            "/api/v1/devices/kiosk/visits",
            Some(
                json!({ "identifier": "3301010101010099", "birth_date": "1972-03-14",
                         "unit_id": dental, "schedule_id": dental_schedule }),
            ),
            false,
            &hk,
        )
        .await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", res.body);
    assert_eq!(res.body["error"]["code"], "kiosk.unit_not_served");

    // The admin moves the display; a unit without queue numbers is refused.
    let list = admin.get(&format!("/api/v1/facilities/{f}/devices")).await;
    let speaker = list.body["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|x| x["name"] == "Speaker poli gigi")
        .unwrap()
        .clone();
    assert_eq!(speaker["units"][0]["name"], "Poli Gigi");
    assert_eq!(speaker["mode"], "voice_only");
    let id = speaker["id"].as_str().unwrap().to_owned();
    let path = format!("/api/v1/facilities/{f}/devices/{id}/placement");
    let res = admin
        .send(
            "PUT",
            &path,
            Some(json!({ "mode": "display_voice", "unit_ids": [office] })),
            true,
        )
        .await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", res.body);
    assert_eq!(res.body["error"]["code"], "device.unit_not_placeable");
    let res = admin
        .send(
            "PUT",
            &path,
            Some(json!({ "mode": "display_voice", "unit_ids": [] })),
            true,
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    assert_eq!(res.body["mode"], "display_voice");
    let res = d
        .send_with("GET", "/api/v1/devices/display/board", None, false, &h)
        .await;
    assert_eq!(
        res.body["items"].as_array().unwrap().len(),
        2,
        "{}",
        res.body
    );
}

#[sqlx::test(migrator = "rosela_db::MIGRATOR")]
async fn a_unit_can_have_its_calls_said_by_its_staff_computers(pool: PgPool) {
    let (app, router) = app(pool.clone()).await;
    let mut admin = Client::new(router);
    let f = setup_and_login(&mut admin).await;
    let (unit, _doctor, schedule) = clinic(&mut admin, &pool, &f, 10).await;
    let visits = queue_of(&mut admin, &f, &unit, &schedule, 1).await;
    let mut nurse = user_with_role(&mut admin, &f, "perawat", "nurse").await;
    let path = format!("/api/v1/facilities/{f}/units/{unit}/call-voice");
    let body = json!({ "call_voice": "workstation" });

    let res = nurse.send("PUT", &path, Some(body.clone()), true).await;
    assert_eq!(res.status, StatusCode::FORBIDDEN);
    let res = admin.send("PUT", &path, Some(body), true).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    assert_eq!(res.body["call_voice"], "workstation");
    let res = admin.get(&format!("/api/v1/facilities/{f}/units")).await;
    assert_eq!(res.body["items"][0]["call_voice"], "workstation");

    let mut events = app
        .events
        .subscribe_facility_queue(f.parse().unwrap())
        .await
        .unwrap();
    nurse
        .post(
            &format!("/api/v1/facilities/{f}/visits/{}/call", visits[0]),
            json!({}),
        )
        .await;
    let mut called = None;
    for _ in 0..4 {
        let e = tokio::time::timeout(std::time::Duration::from_secs(2), events.next())
            .await
            .unwrap()
            .unwrap();
        if e.name == "queue.called" {
            called = Some(e.data);
            break;
        }
    }
    assert_eq!(
        called.expect("queue.called event")["call_voice"],
        "workstation"
    );
}

#[sqlx::test(migrator = "rosela_db::MIGRATOR")]
async fn calling_at_the_same_moment_calls_different_patients(pool: PgPool) {
    let (_app, router) = app(pool.clone()).await;
    let mut admin = Client::new(router.clone());
    let f = setup_and_login(&mut admin).await;
    let (unit, _doctor, schedule) = clinic(&mut admin, &pool, &f, 10).await;
    queue_of(&mut admin, &f, &unit, &schedule, 5).await;
    let mut nurses = Vec::new();
    for n in 0..5 {
        nurses.push(user_with_role(&mut admin, &f, &format!("perawat{n}"), "nurse").await);
    }
    let mut together = tokio::task::JoinSet::new();
    for mut nurse in nurses {
        let path = format!("/api/v1/facilities/{f}/queue/call-next");
        let body = json!({ "unit_id": unit });
        together.spawn(async move { nurse.post(&path, body).await });
    }
    let mut called: Vec<String> = Vec::new();
    for res in together.join_all().await {
        assert_eq!(res.status, StatusCode::OK, "{}", res.body);
        called.push(res.body["queue_code"].as_str().unwrap().to_owned());
    }
    called.sort();
    called.dedup();
    assert_eq!(called.len(), 5, "{called:?}");
}
