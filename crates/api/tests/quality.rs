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

#[sqlx::test(migrator = "rosela_db::MIGRATOR")]
async fn building_work_is_followed_per_project(pool: PgPool) {
    let (_app, router) = app(pool.clone()).await;
    let mut admin = Client::new(router);
    let f = setup_and_login(&mut admin).await;
    let mut nurse = user_with_role(&mut admin, &f, "perawat", "nurse").await;
    let base = format!("/api/v1/facilities/{f}/quality");
    let projects = format!("{base}/projects");
    let day = |ago: i32| {
        let pool = pool.clone();
        async move {
            sqlx::query_scalar::<_, String>(
                "SELECT ((now() AT TIME ZONE 'Asia/Jakarta')::date - $1)::text",
            )
            .bind(ago)
            .fetch_one(&pool)
            .await
            .unwrap()
        }
    };
    let body = json!({
        "name": "Renovasi ruang anak", "location": "Lantai 2", "contractor": "PT Contoh Bangun",
        "starts_on": day(10).await, "status": "running", "icra_every_days": 3,
        "pcra_every_days": 14
    });
    let res = nurse.post(&projects, body.clone()).await;
    assert_eq!(res.status, StatusCode::FORBIDDEN);
    let mut often = body.clone();
    often["icra_every_days"] = json!(0);
    let res = admin.post(&projects, often).await;
    assert_eq!(res.body["error"]["code"], "quality.interval_invalid");
    let res = admin.post(&projects, body.clone()).await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.body);
    // The first rounds were due on the first day.
    assert_eq!(res.body["icra_rounds"]["overdue"], true);
    let project = id(&res);

    let round = |on: String, project: Value| {
        json!({
            "form": "icra_monitoring", "occurred_on": on, "project_id": project,
            "answers": {
                "barrier": "yes", "door": "yes", "ventilation": "yes", "negative": "no",
                "mat": "na", "route": "yes", "debris": "yes", "clothing": "yes", "clean": "yes",
                "signage": "yes"
            }
        })
    };
    let records = format!("{base}/records");
    let res = nurse.post(&records, round(day(2).await, Value::Null)).await;
    assert_eq!(res.body["error"]["code"], "quality.project_mismatch");
    let mut stray = incident(&day(2).await);
    stray["project_id"] = json!(project);
    let res = nurse.post(&records, stray).await;
    assert_eq!(res.body["error"]["code"], "quality.project_mismatch");
    let res = nurse
        .post(&records, round(day(2).await, json!(project)))
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.body);
    assert_eq!(res.body["project_name"], "Renovasi ruang anak");
    let record = id(&res);

    // Whoever records sees where the project stands.
    let res = nurse.get(&projects).await;
    let p = &res.body["items"][0];
    assert_eq!(p["icra_rounds"]["count"], 1);
    assert_eq!(p["icra_rounds"]["overdue"], false);
    assert_eq!(p["icra_rounds"]["compliance"], 88.89);
    assert_eq!(p["pcra_rounds"]["overdue"], true);
    let res = admin
        .get(&format!(
            "{records}?category=construction&project_id={project}&from={}",
            day(30).await
        ))
        .await;
    assert_eq!(res.body["items"].as_array().unwrap().len(), 1);
    let moved = sqlx::query("UPDATE quality.record SET project_id = NULL WHERE id = $1::uuid")
        .bind(&record)
        .execute(&pool)
        .await;
    assert!(moved.is_err(), "a record left its project");

    // A record entered in error no longer counts; no round is due once done.
    let res = nurse
        .post(
            &format!("{records}/{record}/void"),
            json!({ "reason": "Salah proyek" }),
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    let mut done = body;
    done["status"] = json!("finished");
    let res = admin
        .send("PUT", &format!("{projects}/{project}"), Some(done), true)
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    assert_eq!(res.body["icra_rounds"]["count"], 0);
    assert_eq!(res.body["icra_rounds"]["next_on"], Value::Null);
}
