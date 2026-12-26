// SPDX-License-Identifier: AGPL-3.0-or-later
//! Queue numbers of the cashier, pharmacy and laboratory: taken at a kiosk
//! or given by staff, called to a counter and shown on the display of the
//! unit. All patient data here is made up.
#![allow(clippy::unwrap_used)]

mod common;

use common::*;
use http::StatusCode;
use serde_json::json;
use sqlx::PgPool;

#[sqlx::test(migrator = "rosela_db::MIGRATOR")]
async fn cashier_numbers_from_kiosk_to_counter(pool: PgPool) {
    let (app, router) = app(pool.clone()).await;
    let mut admin = Client::new(router.clone());
    let f = setup_and_login(&mut admin).await;
    let (poli, _doctor, schedule) = clinic(&mut admin, &pool, &f, 10).await;
    let res = admin
        .post(
            &format!("/api/v1/facilities/{f}/units"),
            json!({ "code": "KASIR", "name": "Kasir", "kind": "cashier", "queue_prefix": "K" }),
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.body);
    let cashier_unit = res.body["id"].as_str().unwrap().to_owned();
    let mut cashier = user_with_role(&mut admin, &f, "kasir", "cashier").await;
    let mut nurse = user_with_role(&mut admin, &f, "perawat", "nurse").await;

    // A kiosk at the cashier gives numbers without asking who you are.
    let kiosk = paired_device_with(
        &mut admin,
        &f,
        json!({ "name": "APM kasir", "kind": "kiosk", "unit_ids": [cashier_unit] }),
    )
    .await;
    let mut k = Client::new(router.clone());
    let hk = [("authorization", kiosk.as_str())];
    let res = k
        .send_with("GET", "/api/v1/devices/kiosk/menu", None, false, &hk)
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    assert_eq!(res.body["outpatient"], false);
    assert_eq!(res.body["ticket_units"][0]["unit_name"], "Kasir");
    let take = |unit: &str| json!({ "unit_id": unit });
    let res = k
        .send_with(
            "POST",
            "/api/v1/devices/kiosk/service-tickets",
            Some(take(&cashier_unit)),
            false,
            &hk,
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.body);
    assert_eq!(res.body["queue_code"], "K-001");
    assert_eq!(res.body["ahead"], 0);
    let res = k
        .send_with(
            "POST",
            "/api/v1/devices/kiosk/service-tickets",
            Some(take(&cashier_unit)),
            false,
            &hk,
        )
        .await;
    assert_eq!(res.body["queue_code"], "K-002");
    assert_eq!(res.body["ahead"], 1);
    let res = k
        .send_with(
            "POST",
            "/api/v1/devices/kiosk/service-tickets",
            Some(take(&poli)),
            false,
            &hk,
        )
        .await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(res.body["error"]["code"], "kiosk.unit_not_served");

    // Staff give a number to a patient of a visit.
    let res = admin
        .post(
            &format!("/api/v1/facilities/{f}/patients"),
            patient_body("3301010101010001", "Siti Contoh"),
        )
        .await;
    let patient = res.body["id"].as_str().unwrap().to_owned();
    let res = admin
        .post(
            &format!("/api/v1/facilities/{f}/visits"),
            json!({ "patient_id": patient, "unit_id": poli, "schedule_id": schedule }),
        )
        .await;
    let visit = res.body["id"].as_str().unwrap().to_owned();
    let tickets = format!("/api/v1/facilities/{f}/service-tickets");
    let res = nurse
        .post(
            &tickets,
            json!({ "unit_id": cashier_unit, "visit_id": visit }),
        )
        .await;
    assert_eq!(res.status, StatusCode::FORBIDDEN);
    let res = cashier
        .post(
            &tickets,
            json!({ "unit_id": cashier_unit, "visit_id": visit }),
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.body);
    assert_eq!(res.body["queue_code"], "K-003");
    assert_eq!(res.body["source"], "staff");
    assert_eq!(res.body["patient_name"], "Siti Contoh");
    let res = cashier.post(&tickets, json!({ "unit_id": poli })).await;
    assert_eq!(res.body["error"]["code"], "ticket.unit_not_service");

    // The display at the cashier shows the cashier's numbers only.
    let display = paired_device_with(
        &mut admin,
        &f,
        json!({ "name": "Layar kasir", "kind": "queue_display", "unit_ids": [cashier_unit] }),
    )
    .await;
    let mut d = Client::new(router);
    let hd = [("authorization", display.as_str())];
    let res = d
        .send_with("GET", "/api/v1/devices/display/board", None, false, &hd)
        .await;
    let items = res.body["items"].as_array().unwrap();
    assert_eq!(items.len(), 1, "{}", res.body);
    assert_eq!(items[0]["unit_name"], "Kasir");
    assert_eq!(items[0]["waiting"], 3);
    assert_eq!(items[0]["next"][2]["initials"], "S. C.");

    // Two counters call the next numbers; each gets its own.
    let mut events = app
        .events
        .subscribe_facility_queue(f.parse().unwrap())
        .await
        .unwrap();
    let next = format!("{tickets}/call-next");
    let res = cashier
        .post(&next, json!({ "unit_id": cashier_unit, "counter": "2" }))
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    assert_eq!(res.body["queue_code"], "K-001");
    assert_eq!(res.body["counter"], "2");
    // Times are RFC 3339 text, which the pages can read.
    for time in ["issued_at", "called_at"] {
        let time = &res.body[time];
        assert!(time.as_str().is_some_and(|t| t.contains('T')), "{time}");
    }
    let first = res.body["id"].as_str().unwrap().to_owned();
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
    assert_eq!(called["unit_name"], "Kasir Loket 2");
    assert_eq!(called["queue_code"], "K-001");
    assert_eq!(called["call_voice"], "devices");
    let res = cashier
        .post(&next, json!({ "unit_id": cashier_unit, "counter": "3" }))
        .await;
    assert_eq!(res.body["queue_code"], "K-002");
    let res = cashier
        .post(&next, json!({ "unit_id": cashier_unit, "counter": "<b>" }))
        .await;
    assert_eq!(res.body["error"]["code"], "ticket.counter_invalid");

    // Nobody came: skip, call again later, then served.
    let one = |s: &str| format!("{tickets}/{first}/{s}");
    let res = cashier.post(&one("serve"), json!({})).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    assert_eq!(res.body["status"], "served");
    let res = cashier.post(&one("skip"), json!({})).await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(res.body["error"]["code"], "ticket.status_invalid");
    let res = cashier
        .get(&format!("{tickets}?unit_id={cashier_unit}"))
        .await;
    let list = res.body["items"].as_array().unwrap();
    assert_eq!(list.len(), 3);
    let second = list[1]["id"].as_str().unwrap().to_owned();
    let two = |s: &str| format!("{tickets}/{second}/{s}");
    assert_eq!(
        cashier.post(&two("skip"), json!({})).await.body["status"],
        "skipped"
    );
    let res = cashier.post(&two("call"), json!({})).await;
    assert_eq!(res.body["status"], "called");
    assert_eq!(res.body["call_count"], 2);
    assert_eq!(res.body["counter"], "3");

    // Only the third number still waits.
    let res = d
        .send_with("GET", "/api/v1/devices/display/board", None, false, &hd)
        .await;
    assert_eq!(res.body["items"][0]["waiting"], 1);
    assert_eq!(res.body["items"][0]["calling"]["queue_code"], "K-002");
}
