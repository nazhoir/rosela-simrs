// SPDX-License-Identifier: AGPL-3.0-or-later
//! Quality and safety: who sees which incident, following it up, voiding,
//! and the counts and rates. All data here is made up.
#![allow(clippy::unwrap_used)]

mod common;

use common::*;
use http::StatusCode;
use serde_json::{Value, json};
use sqlx::PgPool;

fn incident(day: &str) -> Value {
    json!({
        "form": "patient_safety_incident", "occurred_on": day,
        "answers": {
            "time": "08.30", "place": "Koridor", "incident": "Pasien hampir jatuh",
            "chronology": "Lantai basah tanpa tanda.", "kind": "knc", "topic": "infection",
            "affected": "patient", "reporter": "staff", "impact": "3", "probability": "3",
            "action": "Lantai dikeringkan.", "happened_elsewhere": false
        }
    })
}

fn hais(day: &str, unit: &str, days: i32, vap: i32) -> Value {
    json!({
        "form": "hais_daily", "occurred_on": day, "unit_id": unit,
        "answers": {
            "patient_days": 20, "ventilator_days": days, "central_line_days": 0,
            "catheter_days": 0, "infusion_days": 0, "bedridden_days": 0, "operations": 0,
            "vap": vap, "iad": 0, "isk": 0, "plebitis": 0, "hap": 0, "ido": 0,
            "pressure_injury": 0
        }
    })
}

#[sqlx::test(migrator = "rosela_db::MIGRATOR")]
async fn an_incident_is_reported_followed_up_and_closed(pool: PgPool) {
    let (_app, router) = app(pool.clone()).await;
    let mut admin = Client::new(router);
    let f = setup_and_login(&mut admin).await;
    let mut nurse = user_with_role(&mut admin, &f, "perawat", "nurse").await;
    let mut other = user_with_role(&mut admin, &f, "kasir", "cashier").await;
    let mut team = user_with_role(&mut admin, &f, "mutu", "quality_officer").await;
    let base = format!("/api/v1/facilities/{f}/quality");

    let check = nurse
        .post(
            &format!("{base}/forms/patient_safety_incident/evaluate"),
            json!({ "answers": incident("2026-01-05")["answers"] }),
        )
        .await;
    assert_eq!(check.status, StatusCode::OK, "{}", check.body);
    assert_eq!(check.body["result"]["conclusion"]["level"], "high");

    let mut open = incident("2026-01-05");
    open["answers"].as_object_mut().unwrap().remove("action");
    let res = nurse.post(&format!("{base}/records"), open).await;
    assert_eq!(res.body["error"]["code"], "form.incomplete");
    let res = nurse
        .post(&format!("{base}/records"), incident("2999-01-01"))
        .await;
    assert_eq!(res.body["error"]["code"], "form.observed_in_future");

    let made = nurse
        .post(&format!("{base}/records"), incident("2026-01-05"))
        .await;
    assert_eq!(made.status, StatusCode::CREATED, "{}", made.body);
    assert_eq!(made.body["status"], "open");
    assert_eq!(made.body["level"], "high");
    let one = format!("{base}/records/{}", id(&made));

    // Everyone may report, but only sees their own.
    let list = format!("{base}/records?category=incident&from=2026-01-01&to=2026-01-31");
    assert_eq!(
        nurse.get(&list).await.body["items"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    assert_eq!(other.get(&list).await.body["items"], json!([]));
    assert_eq!(
        team.get(&list).await.body["items"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    assert_eq!(other.get(&one).await.status, StatusCode::NOT_FOUND);
    let summary = format!("{base}/summary?form=patient_safety_incident&period=month");
    assert_eq!(nurse.get(&summary).await.status, StatusCode::FORBIDDEN);

    let note = json!({ "note": "Tanda lantai basah disediakan." });
    let refused = nurse.post(&format!("{one}/follow-ups"), note.clone()).await;
    assert_eq!(refused.status, StatusCode::FORBIDDEN);
    let res = team.post(&format!("{one}/follow-ups"), note.clone()).await;
    assert_eq!(res.body["status"], "open", "{}", res.body);
    let done = json!({ "note": "Selesai.", "close": true });
    let res = team.post(&format!("{one}/follow-ups"), done).await;
    assert_eq!(res.body["status"], "closed");
    assert_eq!(res.body["follow_ups"].as_array().unwrap().len(), 2);
    let res = team.post(&format!("{one}/follow-ups"), note).await;
    assert_eq!(res.body["error"]["code"], "quality.not_open");

    // The record itself cannot be rewritten, not even in the database.
    let changed = sqlx::query("UPDATE quality.record SET answers = '{}'")
        .execute(&pool)
        .await;
    assert!(changed.is_err());

    let logged: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM audit.event WHERE resource_type = 'quality_record'
         AND action IN ('quality.record.create', 'quality.record.close')",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(logged, 2);

    // Forms of the facility are not forms of a visit and the other way round.
    let mut screening = incident("2026-01-05");
    screening["form"] = json!("hypertension");
    let res = nurse.post(&format!("{base}/records"), screening).await;
    assert_eq!(res.status, StatusCode::NOT_FOUND);
}

#[sqlx::test(migrator = "rosela_db::MIGRATOR")]
async fn surveillance_adds_up_to_rates(pool: PgPool) {
    let (_app, router) = app(pool.clone()).await;
    let mut admin = Client::new(router);
    let f = setup_and_login(&mut admin).await;
    let (unit, _, _) = clinic(&mut admin, &pool, &f, 5).await;
    let base = format!("/api/v1/facilities/{f}/quality");
    let mut last = String::new();
    for (day, days, vap) in [
        ("2026-01-05", 5, 0),
        ("2026-01-06", 5, 1),
        ("2026-02-01", 10, 0),
        ("2026-02-02", 90, 9),
    ] {
        let res = admin
            .post(&format!("{base}/records"), hais(day, &unit, days, vap))
            .await;
        assert_eq!(res.status, StatusCode::CREATED, "{}", res.body);
        assert_eq!(res.body["status"], "closed");
        last = id(&res);
    }
    // Entered in error: it no longer counts.
    let res = admin
        .post(
            &format!("{base}/records/{last}/void"),
            json!({ "reason": "Salah ketik" }),
        )
        .await;
    assert_eq!(res.body["status"], "voided", "{}", res.body);
    let again = admin
        .post(
            &format!("{base}/records/{last}/void"),
            json!({ "reason": "Lagi" }),
        )
        .await;
    assert_eq!(again.body["error"]["code"], "quality.not_voidable");

    let path = format!("{base}/summary?form=hais_daily&from=2026-01-01&to=2026-12-31&period=month");
    let all = admin.get(&path).await;
    assert_eq!(all.status, StatusCode::OK, "{}", all.body);
    assert_eq!(all.body["periods"], json!(["2026-01", "2026-02"]));
    assert_eq!(all.body["rows"][0]["cells"][0]["rates"]["vap_rate"], 100.0);
    assert_eq!(all.body["rows"][0]["cells"][1]["rates"]["vap_rate"], 0.0);
    assert_eq!(all.body["total"]["records"], 3);
    assert_eq!(all.body["total"]["rates"]["vap_rate"], 50.0);
    assert_eq!(all.body["total"]["totals"]["ventilator_days"], 20.0);
    // Nothing was operated on, so there is no rate of it.
    assert!(all.body["total"]["rates"].get("ido_rate").is_none());

    let by_unit = admin.get(&format!("{path}&by=unit")).await;
    assert_eq!(by_unit.body["rows"].as_array().unwrap().len(), 1);
    assert!(by_unit.body["rows"][0]["label"].is_string());
    let unknown = admin.get(&format!("{path}&by=shoe_size")).await;
    assert_eq!(unknown.body["error"]["code"], "quality.unknown_question");
}
