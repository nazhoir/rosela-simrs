// SPDX-License-Identifier: AGPL-3.0-or-later
//! The registry service: what it accepts, keeps and deletes.
#![allow(clippy::unwrap_used)]

use axum::Router;
use axum::body::Body;
use http::{Request, StatusCode};
use rosela_registry::{Registry, Release, purge_silent, router};
use serde_json::{Value, json};
use sqlx::PgPool;
use tower::ServiceExt;
use uuid::Uuid;

fn app(db: PgPool) -> Router {
    router(Registry {
        db,
        release: Release {
            latest_version: "0.2.0".into(),
            release_url: Some("https://example.invalid/releases/0.2.0".into()),
            security: true,
        },
    })
}

async fn call(app: &Router, method: &str, path: &str, body: Option<Value>) -> (StatusCode, Value) {
    let req = Request::builder()
        .method(method)
        .uri(path)
        .header("content-type", "application/json")
        .body(match body {
            Some(b) => Body::from(b.to_string()),
            None => Body::empty(),
        })
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    let status = res.status();
    let bytes = axum::body::to_bytes(res.into_body(), 1 << 20)
        .await
        .unwrap();
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}

#[sqlx::test(migrations = "./migrations")]
async fn registry_keeps_only_what_was_sent_and_forgets(db: PgPool) {
    let app = app(db.clone());
    let inst = Uuid::new_v4();
    let fac = Uuid::new_v4();

    let (s, b) = call(
        &app,
        "POST",
        "/v1/update-check",
        Some(json!({ "schema_version": 2, "installation_id": inst, "rosela_version": "0.1.0", "os": "linux" })),
    )
    .await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(b["latest_version"], "0.2.0");
    assert_eq!(b["security"], true);

    // Unknown fields and old schema versions are refused.
    let (s, _) = call(
        &app,
        "POST",
        "/v1/update-check",
        Some(
            json!({ "schema_version": 2, "installation_id": inst, "rosela_version": "0.1.0",
                     "os": "linux", "patients": 10 }),
        ),
    )
    .await;
    assert!(s.is_client_error());
    let (s, b) = call(
        &app,
        "POST",
        "/v1/update-check",
        Some(json!({ "schema_version": 1, "installation_id": inst, "rosela_version": "0.1.0", "os": "linux" })),
    )
    .await;
    assert_eq!(
        (s, b["error"].as_str()),
        (StatusCode::UNPROCESSABLE_ENTITY, Some("schema_version"))
    );

    let reg = |public: bool| {
        json!({ "schema_version": 2, "installation_id": inst, "facility_ref": fac,
                "facility_name": "Klinik Contoh", "facility_kind": "clinic",
                "regency": "Kabupaten Contoh", "province": "Jawa Tengah",
                "contact_email": null, "public_listing": public })
    };
    let (s, _) = call(&app, "POST", "/v1/facilities", Some(reg(false))).await;
    assert_eq!(s, StatusCode::NO_CONTENT);
    let (_, list) = call(&app, "GET", "/v1/public-facilities", None).await;
    assert!(list.as_array().unwrap().is_empty());
    call(&app, "POST", "/v1/facilities", Some(reg(true))).await;
    let (_, list) = call(&app, "GET", "/v1/public-facilities", None).await;
    assert_eq!(list[0]["name"], "Klinik Contoh");
    assert!(list[0].get("contact_email").is_none());

    let stats = |range: &str| {
        json!({ "schema_version": 2, "installation_id": inst, "facility_ref": fac,
                "rosela_version": "0.1.0", "enabled_modules": ["core", "outpatient"],
                "active_users_range": range, "monthly_visits_range": "100-499",
                "bed_count_range": "0" })
    };
    let (s, b) = call(&app, "POST", "/v1/stats", Some(stats("12"))).await;
    assert_eq!(
        (s, b["error"].as_str()),
        (StatusCode::UNPROCESSABLE_ENTITY, Some("active_users_range"))
    );
    let (s, _) = call(&app, "POST", "/v1/stats", Some(stats("10-49"))).await;
    assert_eq!(s, StatusCode::NO_CONTENT);
    // Twice in a month keeps one row.
    call(&app, "POST", "/v1/stats", Some(stats("10-49"))).await;
    let n: i64 = sqlx::query_scalar("SELECT count(*) FROM registry.monthly_stats")
        .fetch_one(&db)
        .await
        .unwrap();
    assert_eq!(n, 1);

    // Withdrawal deletes the facility and its statistics.
    let (s, _) = call(
        &app,
        "POST",
        "/v1/facilities/withdraw",
        Some(json!({ "schema_version": 2, "installation_id": inst, "facility_ref": fac })),
    )
    .await;
    assert_eq!(s, StatusCode::NO_CONTENT);
    let left: i64 = sqlx::query_scalar(
        "SELECT (SELECT count(*) FROM registry.facility) + (SELECT count(*) FROM registry.monthly_stats)",
    )
    .fetch_one(&db)
    .await
    .unwrap();
    assert_eq!(left, 0);

    // Silent for a year: gone.
    call(&app, "POST", "/v1/facilities", Some(reg(true))).await;
    sqlx::query("UPDATE registry.installation SET last_seen = current_date - interval '13 months'")
        .execute(&db)
        .await
        .unwrap();
    assert_eq!(purge_silent(&db).await.unwrap(), 1);
    let left: i64 = sqlx::query_scalar("SELECT count(*) FROM registry.facility")
        .fetch_one(&db)
        .await
        .unwrap();
    assert_eq!(left, 0);

    // Large bodies are refused.
    let big = "x".repeat(20_000);
    let (s, _) = call(
        &app,
        "POST",
        "/v1/update-check",
        Some(json!({ "schema_version": 2, "installation_id": inst, "rosela_version": big, "os": "linux" })),
    )
    .await;
    assert_eq!(s, StatusCode::PAYLOAD_TOO_LARGE);
}

#[sqlx::test(migrations = "./migrations")]
async fn the_summary_counts_and_folds_small_groups(db: PgPool) {
    let app = app(db.clone());
    // Four installations on 0.2.0 with a clinic each; one on 0.1.0 with a
    // hospital, which is too small a group to show.
    for i in 0..5 {
        let inst = Uuid::new_v4();
        let fac = Uuid::new_v4();
        let version = if i < 4 { "0.2.0" } else { "0.1.0" };
        call(
            &app,
            "POST",
            "/v1/update-check",
            Some(json!({ "schema_version": 2, "installation_id": inst, "rosela_version": version, "os": "linux" })),
        )
        .await;
        call(
            &app,
            "POST",
            "/v1/facilities",
            Some(
                json!({ "schema_version": 2, "installation_id": inst, "facility_ref": fac,
                "facility_name": format!("Faskes Contoh {i}"),
                "facility_kind": if i < 4 { "clinic" } else { "hospital_c" },
                "regency": null, "province": "Jawa Tengah",
                "contact_email": null, "public_listing": false }),
            ),
        )
        .await;
        call(
            &app,
            "POST",
            "/v1/stats",
            Some(
                json!({ "schema_version": 2, "installation_id": inst, "facility_ref": fac,
                "rosela_version": version, "enabled_modules": ["core", "outpatient"],
                "active_users_range": "10-49", "monthly_visits_range": "100-499",
                "bed_count_range": "0" }),
            ),
        )
        .await;
    }
    let (s, b) = call(&app, "GET", "/v1/summary", None).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(b["installations_active"], 5);
    assert_eq!(b["facilities"], 5);
    assert_eq!(b["versions"], json!([{ "key": "0.2.0", "count": 4 }]));
    assert_eq!(
        b["facility_kinds"],
        json!([{ "key": "clinic", "count": 4 }])
    );
    assert_eq!(
        b["provinces"],
        json!([{ "key": "Jawa Tengah", "count": 5 }])
    );
    assert_eq!(b["reporting_facilities"], 5);
    assert_eq!(b["modules"][0]["count"], 5);
    // No names reach the summary.
    assert!(!b.to_string().contains("Faskes"));

    let res = app
        .clone()
        .oneshot(Request::builder().uri("/").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    assert!(
        res.headers()["content-security-policy"]
            .to_str()
            .unwrap()
            .contains("default-src 'none'")
    );
}
