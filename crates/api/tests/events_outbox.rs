// SPDX-License-Identifier: AGPL-3.0-or-later
//! Idempotency-Key, the transactional outbox and the live event stream.
#![allow(clippy::unwrap_used)]

mod common;

use axum::body::Body;
use common::*;
use http::StatusCode;
use http_body_util::BodyExt;
use serde_json::json;
use sqlx::PgPool;
use std::time::Duration;
use tower::ServiceExt;

#[sqlx::test(migrator = "rosela_db::MIGRATOR")]
async fn a_repeated_request_with_the_same_key_is_answered_once(pool: PgPool) {
    let (_app, router) = app(pool.clone()).await;
    let mut c = Client::new(router.clone());
    let facility = setup_and_login(&mut c).await;
    let units = format!("/api/v1/facilities/{facility}/units");
    let unit = json!({ "code": "poli-gigi", "name": "Poli Gigi", "kind": "outpatient" });
    let key = [("idempotency-key", "8d0c6f0e-unit-1")];

    let first = c
        .send_with("POST", &units, Some(unit.clone()), true, &key)
        .await;
    assert_eq!(first.status, StatusCode::CREATED, "{}", first.body);
    assert!(first.headers.get("idempotent-replayed").is_none());

    // Same key, same request: the first answer again, and still one unit.
    let again = c
        .send_with("POST", &units, Some(unit.clone()), true, &key)
        .await;
    assert_eq!(again.status, StatusCode::CREATED, "{}", again.body);
    assert_eq!(again.body, first.body);
    assert_eq!(again.headers["idempotent-replayed"], "true");
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM core.unit WHERE code = 'POLI-GIGI'")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(count, 1);

    // Same key, different request: refused.
    let other = json!({ "code": "poli-anak", "name": "Poli Anak", "kind": "outpatient" });
    let res = c.send_with("POST", &units, Some(other), true, &key).await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", res.body);
    assert_eq!(res.body["error"]["code"], "common.idempotency_key_reused");

    // Keys belong to the user, not the session: the same retry from the
    // user's phone gets the same answer.
    let mut phone = Client::native(router.clone());
    phone.login("admin", ADMIN_PASSWORD).await;
    let res = phone
        .send_with("POST", &units, Some(unit.clone()), false, &key)
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.body);
    assert_eq!(res.headers["idempotent-replayed"], "true");

    // A key that is not visible ASCII is refused before anything runs.
    let res = c
        .send_with("POST", &units, Some(unit), true, &[("idempotency-key", "")])
        .await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(res.body["error"]["code"], "common.idempotency_key_invalid");
}

#[sqlx::test(migrator = "rosela_db::MIGRATOR")]
async fn a_request_cut_off_while_running_is_never_run_again_with_its_key(pool: PgPool) {
    let (app, router) = app(pool).await;
    let mut c = Client::new(router);
    let facility = setup_and_login(&mut c).await;
    let user_id: uuid::Uuid = c.get("/api/v1/auth/me").await.body["user_id"]
        .as_str()
        .unwrap()
        .parse()
        .unwrap();
    let units = format!("/api/v1/facilities/{facility}/units");
    let body = json!({ "code": "igd", "name": "IGD", "kind": "emergency" });
    // What the middleware records when the request timeout or a dropped
    // connection cancels the handler.
    let fp =
        rosela_app::usecase::idempotency::fingerprint("POST", &units, body.to_string().as_bytes());
    rosela_app::usecase::idempotency::mark_unknown(&app, user_id, "cut-1", &fp)
        .await
        .unwrap();
    let res = c
        .send_with(
            "POST",
            &units,
            Some(body),
            true,
            &[("idempotency-key", "cut-1")],
        )
        .await;
    assert_eq!(res.status, StatusCode::CONFLICT, "{}", res.body);
    assert_eq!(res.body["error"]["code"], "common.idempotency_unknown");
    assert!(
        c.get(&units).await.body["items"]
            .as_array()
            .unwrap()
            .is_empty()
    );
}

#[sqlx::test(migrator = "rosela_db::MIGRATOR")]
async fn outbox_messages_are_sent_after_commit_and_retried_with_backoff(pool: PgPool) {
    let (app, _router) = app(pool.clone()).await;
    use rosela_app::usecase::outbox;

    // A rolled back transaction leaves nothing to send.
    let mut tx = app.system_tx().await.unwrap();
    outbox::enqueue(&mut tx, None, "system.ping", &json!({ "n": 0 }))
        .await
        .unwrap();
    tx.rollback().await.unwrap();

    let mut tx = app.system_tx().await.unwrap();
    let sent = outbox::enqueue(&mut tx, None, "system.ping", &json!({ "n": 1 }))
        .await
        .unwrap();
    let failing = outbox::enqueue(&mut tx, None, "test.fails", &json!({}))
        .await
        .unwrap();
    let unknown = outbox::enqueue(&mut tx, None, "test.unknown", &json!({}))
        .await
        .unwrap();
    tx.commit().await.unwrap();

    struct Fails;
    impl rosela_worker::outbox::Handler for Fails {
        fn send<'a>(
            &'a self,
            _app: &'a rosela_app::App,
            _m: &'a outbox::OutboxRow,
        ) -> rosela_worker::outbox::HandlerFuture<'a> {
            Box::pin(async { Err("bridge down".to_owned()) })
        }
    }
    let mut handlers = rosela_worker::outbox::Handlers::builtin();
    handlers.add("test.fails", Fails);
    let handled = rosela_worker::outbox::drain(&app, &handlers).await.unwrap();
    assert_eq!(handled, 2, "the unknown kind waits for a newer worker");

    let row = |id: uuid::Uuid| {
        let pool = pool.clone();
        async move {
            sqlx::query_as::<_, (String, i32, Option<String>, bool)>(
                "SELECT status, attempts, last_error, next_attempt_at > now() + interval '20 seconds'
                 FROM integration.outbox WHERE id = $1",
            )
            .bind(id)
            .fetch_one(&pool)
            .await
            .unwrap()
        }
    };
    assert_eq!(row(sent).await, ("sent".into(), 1, None, false));
    let (status, attempts, error, later) = row(failing).await;
    assert_eq!((status.as_str(), attempts, later), ("pending", 1, true));
    assert_eq!(error.as_deref(), Some("bridge down"));
    assert_eq!(row(unknown).await.0, "pending");
    let total: i64 = sqlx::query_scalar("SELECT count(*) FROM integration.outbox")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(total, 3);

    // After the last attempt the message is given up, and can be requeued.
    sqlx::query(
        "UPDATE integration.outbox SET attempts = $2, next_attempt_at = now() WHERE id = $1",
    )
    .bind(failing)
    .bind(outbox::MAX_ATTEMPTS - 1)
    .execute(&pool)
    .await
    .unwrap();
    rosela_worker::outbox::drain(&app, &handlers).await.unwrap();
    assert_eq!(row(failing).await.0, "dead");
    assert_eq!(outbox::retry_dead(&app).await.unwrap(), 1);
    assert_eq!(row(failing).await.0, "pending");
}

/// Writes down the messages it is given, after waiting.
struct Records(std::sync::Arc<std::sync::Mutex<Vec<i64>>>, Duration);

impl rosela_worker::outbox::Handler for Records {
    fn send<'a>(
        &'a self,
        _app: &'a rosela_app::App,
        m: &'a rosela_app::usecase::outbox::OutboxRow,
    ) -> rosela_worker::outbox::HandlerFuture<'a> {
        Box::pin(async {
            tokio::time::sleep(self.1).await;
            self.0
                .lock()
                .unwrap()
                .push(m.payload["n"].as_i64().unwrap());
            Ok(())
        })
    }
}

#[sqlx::test(migrator = "rosela_db::MIGRATOR")]
async fn a_slow_system_holds_up_no_other_and_order_is_kept(pool: PgPool) {
    let (app, _router) = app(pool.clone()).await;
    let fast = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let mut handlers = rosela_worker::outbox::Handlers::default();
    handlers.add("slow.send", Records(fast.clone(), Duration::from_secs(60)));
    handlers.add("fast.first", Records(fast.clone(), Duration::ZERO));
    handlers.add("fast.second", Records(fast.clone(), Duration::ZERO));
    // One transaction, so every message becomes due at the same instant.
    let mut tx = app.system_tx().await.unwrap();
    for n in 0..40 {
        for kind in ["slow.send", ["fast.first", "fast.second"][n % 2]] {
            rosela_app::usecase::outbox::enqueue(&mut tx, None, kind, &json!({ "n": n }))
                .await
                .unwrap();
        }
    }
    tx.commit().await.unwrap();
    let worker = tokio::spawn(rosela_worker::outbox::run(app, handlers));
    let deadline = tokio::time::Instant::now() + Duration::from_secs(10);
    while fast.lock().unwrap().len() < 40 && tokio::time::Instant::now() < deadline {
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    worker.abort();
    assert_eq!(*fast.lock().unwrap(), (0..40).collect::<Vec<i64>>());
}

#[sqlx::test(migrator = "rosela_db::MIGRATOR")]
async fn facility_outbox_rows_follow_row_level_security(pool: PgPool) {
    let (app, _router) = app(pool.clone()).await;
    let mut c = Client::new(_router.clone());
    let facility: uuid::Uuid = setup_and_login(&mut c).await.parse().unwrap();
    let other = uuid::Uuid::now_v7();
    sqlx::query(
        "INSERT INTO core.facility (id, code, name, kind) VALUES ($1, 'LAIN', 'Lain', 'clinic')",
    )
    .bind(other)
    .execute(&pool)
    .await
    .unwrap();

    let mut tx = app.facility_tx(facility).await.unwrap();
    rosela_app::usecase::outbox::enqueue(&mut tx, Some(facility), "system.ping", &json!({}))
        .await
        .unwrap();
    // Writing a message for another facility is refused by the policy.
    let err = rosela_app::usecase::outbox::enqueue(&mut tx, Some(other), "system.ping", &json!({}))
        .await
        .unwrap_err();
    assert!(format!("{err:?}").contains("row-level security"), "{err:?}");
}

async fn next_event(body: &mut Body) -> String {
    let mut text = String::new();
    loop {
        let frame = tokio::time::timeout(Duration::from_secs(5), body.frame())
            .await
            .expect("an event within five seconds")
            .expect("the stream is open")
            .unwrap();
        if let Ok(data) = frame.into_data() {
            text.push_str(std::str::from_utf8(&data).unwrap());
            if text.ends_with("\n\n") && !text.trim_start().starts_with(':') {
                return text;
            }
        }
    }
}

#[sqlx::test(migrator = "rosela_db::MIGRATOR")]
async fn the_event_stream_reports_new_notices_and_closes_when_its_session_ends(pool: PgPool) {
    let (_app, router) = app(pool).await;
    let mut web = Client::new(router.clone());
    setup_and_login(&mut web).await;
    let session_id = web.get("/api/v1/auth/me").await.body["session_id"]
        .as_str()
        .unwrap()
        .to_owned();

    let res = router
        .clone()
        .oneshot(
            web.request("GET", "/api/v1/events", false)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    assert_eq!(res.headers()["content-type"], "text/event-stream");
    let mut body = res.into_body();
    // Give the stream a moment to subscribe before anything is published.
    tokio::time::sleep(Duration::from_millis(200)).await;

    // A sign-in on a new device sends a notice.
    let mut phone = Client::native(router.clone());
    assert_eq!(
        phone.login("admin", ADMIN_PASSWORD).await.status,
        StatusCode::OK
    );
    let event = next_event(&mut body).await;
    assert!(event.contains("event: notification"), "{event}");

    // The phone signs the browser out: the stream says so and closes.
    let res = phone
        .send(
            "DELETE",
            &format!("/api/v1/auth/sessions/{session_id}"),
            None,
            false,
        )
        .await;
    assert_eq!(res.status, StatusCode::NO_CONTENT, "{}", res.body);
    let event = next_event(&mut body).await;
    assert!(event.contains("event: session.ended"), "{event}");
    assert!(event.contains(&session_id), "{event}");
    let end = tokio::time::timeout(Duration::from_secs(5), body.frame())
        .await
        .unwrap();
    assert!(end.is_none(), "the stream closed");

    // Without a session there is no stream.
    let mut anon = Client::new(router);
    assert_eq!(
        anon.get("/api/v1/events").await.status,
        StatusCode::UNAUTHORIZED
    );
}
