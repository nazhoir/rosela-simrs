// SPDX-License-Identifier: AGPL-3.0-or-later
//! The opt-in registry sender against the real registry service: nothing
//! without consent, each message only as often as promised, a facility
//! reference instead of its id, withdrawal, and the update notice.
#![allow(clippy::unwrap_used)]

mod common;

use common::*;
use http::StatusCode;
use rosela_app::usecase::telemetry::send_due;
use serde_json::json;
use sqlx::PgPool;

#[sqlx::test(migrator = "rosela_db::MIGRATOR")]
async fn the_registry_hears_only_what_was_allowed(pool: PgPool) {
    // The registry service, on the same test database in its own schema.
    sqlx::raw_sql(include_str!(
        "../../../apps/registry/migrations/20261225000001_registry.sql"
    ))
    .execute(&pool)
    .await
    .unwrap();
    let registry = rosela_registry::router(rosela_registry::Registry {
        db: pool.clone(),
        release: rosela_registry::Release {
            latest_version: "9.9.9".into(),
            release_url: Some("https://example.invalid/releases/9.9.9".into()),
            security: false,
        },
    });
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, registry).await.unwrap() });

    let (app, router) = app_with(pool.clone(), |c| {
        c.telemetry.registry_url = Some(format!("http://{addr}"));
    })
    .await;
    let mut admin = Client::new(router);
    let f = setup_and_login(&mut admin).await;

    // Nobody consented: nothing is sent.
    assert!(send_due(&app).await.unwrap().sent.is_empty());
    assert!(admin.get("/api/v1/telemetry/release").await.body.is_null());

    let settings = format!("/api/v1/facilities/{f}/telemetry");
    let all = json!({ "update_check": true, "register_facility": true, "public_listing": true,
                      "basic_stats": true, "contact_email": "it@klinik.example" });
    let res = admin.send("PUT", &settings, Some(all.clone()), true).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    let report = send_due(&app).await.unwrap();
    let mut sent = report.sent.clone();
    sent.sort();
    assert_eq!(
        sent,
        [
            format!("registration:{f}"),
            format!("stats:{f}"),
            "update_check".into()
        ]
    );

    // What the registry holds: no facility id, ranges only.
    let (name, reference): (String, uuid::Uuid) =
        sqlx::query_as("SELECT name, facility_ref FROM registry.facility")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(name, "Klinik Contoh");
    assert_ne!(reference.to_string(), f);
    let users: String = sqlx::query_scalar("SELECT active_users_range FROM registry.monthly_stats")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(users, "1-9");
    let res = admin.get("/api/v1/telemetry/release").await;
    assert_eq!(res.body["latest_version"], "9.9.9");
    assert_eq!(res.body["newer"], true);

    // Nothing more is due today; a changed registration goes out again.
    assert!(send_due(&app).await.unwrap().sent.is_empty());
    let mut changed = all.clone();
    changed["contact_email"] = json!("admin@klinik.example");
    admin
        .send("PUT", &settings, Some(changed.clone()), true)
        .await;
    assert_eq!(
        send_due(&app).await.unwrap().sent,
        [format!("registration:{f}")]
    );
    let email: Option<String> = sqlx::query_scalar("SELECT contact_email FROM registry.facility")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(email.as_deref(), Some("admin@klinik.example"));

    // Withdrawing the registration removes the facility from the registry.
    let mut off = changed.clone();
    off["register_facility"] = json!(false);
    admin.send("PUT", &settings, Some(off), true).await;
    assert_eq!(
        send_due(&app).await.unwrap().sent,
        [format!("withdraw:registration:{f}")]
    );
    let left: i64 = sqlx::query_scalar("SELECT count(*) FROM registry.facility")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(left, 0);

    // Everything off: the installation identity is gone and nothing is sent.
    let none = json!({ "update_check": false, "register_facility": false,
                       "public_listing": false, "basic_stats": false });
    admin.send("PUT", &settings, Some(none), true).await;
    sqlx::query("DELETE FROM telemetry.delivery")
        .execute(&pool)
        .await
        .unwrap();
    assert!(send_due(&app).await.unwrap().sent.is_empty());
}

#[sqlx::test(migrator = "rosela_db::MIGRATOR")]
async fn nothing_is_sent_without_a_registry_address(pool: PgPool) {
    let (app, router) = app(pool.clone()).await;
    let mut admin = Client::new(router);
    let f = setup_and_login(&mut admin).await;
    admin
        .send(
            "PUT",
            &format!("/api/v1/facilities/{f}/telemetry"),
            Some(json!({ "update_check": true, "register_facility": true,
                         "public_listing": false, "basic_stats": true })),
            true,
        )
        .await;
    let report = send_due(&app).await.unwrap();
    assert!(report.sent.is_empty() && report.failed.is_empty());
}
