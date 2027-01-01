// SPDX-License-Identifier: AGPL-3.0-or-later
//! Updating from the app, with a stand-in for the update agent.
#![cfg(unix)]
#![allow(clippy::unwrap_used)]

mod common;

use axum::http::StatusCode;
use common::{Client, app_with, setup_and_login, user_with_role};
use rosela_release::agent::{Job, Kind, Phase, Reply, Request, Status, codes};
use rosela_release::{Version, agent::Offer};
use serde_json::json;
use sqlx::PgPool;
use std::sync::{Arc, Mutex};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};

const UPDATE: &str = "/api/v1/system/update";

fn job(phase: Phase) -> Job {
    Job {
        from: Version::new(0, 1, 0),
        to: Version::new(0, 2, 0),
        phase,
        failed_in: None,
        progress: Some(40),
        planned_at: 1_800_000_000,
        started_at: 1_799_999_000,
        finished_at: None,
        error: None,
        detail: None,
        warnings: vec![],
    }
}

/// Offers 0.2.0, accepts that version only, and remembers what it was asked.
fn agent() -> (String, Arc<Mutex<Vec<Request>>>) {
    let socket = std::env::temp_dir().join(format!("rosela-{}.sock", uuid::Uuid::now_v7()));
    let listener = tokio::net::UnixListener::bind(&socket).unwrap();
    let asked = Arc::new(Mutex::new(vec![]));
    let log = asked.clone();
    tokio::spawn(async move {
        let mut status = Status {
            kind: Kind::Compose,
            version: Version::new(0, 1, 0),
            offer: None,
            checked_at: None,
            job: None,
        };
        loop {
            let (stream, _) = listener.accept().await.unwrap();
            let mut stream = BufReader::new(stream);
            let mut line = String::new();
            stream.read_line(&mut line).await.unwrap();
            let request: Request = serde_json::from_str(&line).unwrap();
            log.lock().unwrap().push(request.clone());
            let mut refused = None;
            match request {
                Request::Status {} => {}
                Request::Check {} => {
                    status.checked_at = Some(1_799_999_999);
                    status.offer = Some(Offer {
                        version: Version::new(0, 2, 0),
                        pub_date: None,
                        page: "javascript:alert(1)".into(),
                        blocked: None,
                    });
                }
                Request::Start { version, .. } if version == Version::new(0, 2, 0) => {
                    status.job = Some(job(Phase::Waiting));
                }
                Request::Start { .. } => refused = Some(codes::NOT_NEWER),
                Request::Cancel {} => status.job = Some(job(Phase::Cancelled)),
            }
            let reply = match refused {
                Some(code) => Reply::Refused {
                    code: code.into(),
                    detail: None,
                },
                None => Reply::Status(Box::new(status.clone())),
            };
            let mut out = serde_json::to_vec(&reply).unwrap();
            out.push(b'\n');
            stream.write_all(&out).await.unwrap();
        }
    });
    (socket.to_str().unwrap().to_owned(), asked)
}

async fn audited(pool: &PgPool) -> Vec<String> {
    sqlx::query_scalar(
        "SELECT action FROM audit.event WHERE action LIKE 'system.update%' ORDER BY id",
    )
    .fetch_all(pool)
    .await
    .unwrap()
}

#[sqlx::test(migrations = "../../migrations")]
async fn the_system_admin_checks_starts_and_calls_off(pool: PgPool) {
    let (socket, asked) = agent();
    let (_, router) = app_with(pool.clone(), |c| c.update.socket = Some(socket)).await;
    let mut admin = Client::new(router);
    setup_and_login(&mut admin).await;

    let res = admin.get(UPDATE).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    assert_eq!(res.body["available"], true);
    assert_eq!(res.body["kind"], "compose");
    assert_eq!(res.body["offer"], json!(null));
    assert_eq!(
        admin.get(&format!("{UPDATE}/notice")).await.body,
        json!(null)
    );

    let res = admin.post(&format!("{UPDATE}/check"), json!({})).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    assert_eq!(res.body["offer"]["version"], "0.2.0");
    // Only a web page becomes a link.
    assert_eq!(res.body["offer"]["page"], json!(null));

    // The reason of the agent reaches the page.
    let start = format!("{UPDATE}/start");
    let res = admin.post(&start, json!({ "version": "0.0.9" })).await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(res.body["error"]["code"], "system.update_refused");
    assert_eq!(
        res.body["error"]["params"]["message"], "not_newer",
        "{}",
        res.body
    );
    // What is not a version never reaches it.
    for bad in [
        json!({ "version": "0.2.0; reboot" }),
        json!({ "version": "0.2.0", "delay_minutes": 721 }),
    ] {
        let res = admin.post(&start, bad).await;
        assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
    }

    let res = admin
        .post(&start, json!({ "version": "0.2.0", "delay_minutes": 15 }))
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    assert_eq!(res.body["job"]["phase"], "waiting");
    assert_eq!(res.body["job"]["cancellable"], true);
    let notice = admin.get(&format!("{UPDATE}/notice")).await.body;
    assert_eq!(notice["version"], "0.2.0");
    assert_eq!(notice["planned_at"], "2027-01-15T08:00:00Z");

    let res = admin.post(&format!("{UPDATE}/cancel"), json!({})).await;
    assert_eq!(res.body["job"]["phase"], "cancelled", "{}", res.body);
    assert_eq!(
        admin.get(&format!("{UPDATE}/notice")).await.body,
        json!(null)
    );

    let starts: Vec<_> = asked
        .lock()
        .unwrap()
        .iter()
        .filter(|r| matches!(r, Request::Start { .. }))
        .cloned()
        .collect();
    assert_eq!(starts.len(), 2);
    // The refused attempt is on record too.
    assert_eq!(
        audited(&pool).await,
        [
            "system.update.start",
            "system.update.start",
            "system.update.cancel"
        ]
    );
}

#[sqlx::test(migrations = "../../migrations")]
async fn an_update_takes_the_right_in_every_facility(pool: PgPool) {
    let (socket, asked) = agent();
    let (_, router) = app_with(pool.clone(), |c| c.update.socket = Some(socket)).await;
    let mut admin = Client::new(router.clone());
    let facility = setup_and_login(&mut admin).await;
    let start = json!({ "version": "0.2.0" });
    let path = format!("{UPDATE}/start");

    let mut clerk = user_with_role(&mut admin, &facility, "loket", "registration_officer").await;
    for res in [
        clerk.get(UPDATE).await,
        clerk.post(&format!("{UPDATE}/check"), json!({})).await,
        clerk.post(&path, start.clone()).await,
        clerk.post(&format!("{UPDATE}/cancel"), json!({})).await,
    ] {
        assert_eq!(res.status, StatusCode::FORBIDDEN, "{}", res.body);
    }
    // Everyone signed in may know when the server stops; nobody else.
    let notice = format!("{UPDATE}/notice");
    assert_eq!(clerk.get(&notice).await.status, StatusCode::OK);
    assert_eq!(
        Client::new(router).get(&notice).await.status,
        StatusCode::UNAUTHORIZED
    );

    let mut local = user_with_role(&mut admin, &facility, "kepala-it", "system_admin").await;
    assert_eq!(local.get(UPDATE).await.status, StatusCode::OK);
    let res = admin
        .post(
            "/api/v1/facilities",
            json!({ "code": "KLINIK-2", "name": "Klinik Dua", "kind": "clinic" }),
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.body);
    // That admin has no say in the second facility, whose work would stop.
    let res = local.post(&path, start.clone()).await;
    assert_eq!(res.status, StatusCode::CONFLICT, "{}", res.body);
    assert_eq!(res.body["error"]["code"], "system.not_every_facility");
    assert!(
        !asked
            .lock()
            .unwrap()
            .iter()
            .any(|r| matches!(r, Request::Start { .. }))
    );
    // Whoever made the second facility has both.
    let res = admin.post(&path, start).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_server_without_the_agent_says_so(pool: PgPool) {
    let (_, router) = app_with(pool.clone(), |c| {
        c.update.socket = Some("/nonexistent/updater.sock".into());
    })
    .await;
    let mut admin = Client::new(router);
    setup_and_login(&mut admin).await;
    let res = admin.get(UPDATE).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    assert_eq!(res.body["available"], false);
    let res = admin
        .post(&format!("{UPDATE}/start"), json!({ "version": "9.0.0" }))
        .await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(res.body["error"]["params"]["message"], codes::UNAVAILABLE);
}
