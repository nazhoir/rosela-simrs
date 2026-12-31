// SPDX-License-Identifier: AGPL-3.0-or-later
//! Database hardening: audit partitions, the runtime role and row level
//! security. These tests talk to PostgreSQL directly where the point is what
//! the database itself allows.
#![allow(clippy::unwrap_used)]

mod common;

use common::*;
use http::StatusCode;
use rosela_audit::{AuditRecord, ChainCheck, GENESIS_HASH};
use serde_json::json;
use sqlx::PgPool;
use sqlx::migrate::Migrator;
use time::macros::datetime;

/// The first migration only, to build data the way phase 0 stored it.
fn foundation_only() -> Migrator {
    let mut m = Migrator {
        migrations: rosela_db::MIGRATOR.migrations.clone(),
        ignore_missing: rosela_db::MIGRATOR.ignore_missing,
        locking: rosela_db::MIGRATOR.locking,
        no_tx: rosela_db::MIGRATOR.no_tx,
    };
    m.migrations = m
        .migrations
        .iter()
        .filter(|x| x.version <= 20261223000001)
        .cloned()
        .collect::<Vec<_>>()
        .into();
    m
}

#[sqlx::test(migrations = false)]
async fn partitioning_keeps_existing_events_and_their_chain(pool: PgPool) {
    foundation_only().run(&pool).await.unwrap();
    let mut a = AuditRecord::now("system.setup", "installation");
    a.occurred_at = datetime!(2026-11-30 23:59:59.5 UTC);
    let mut b = AuditRecord::now("core.unit.create", "unit");
    b.occurred_at = datetime!(2026-12-01 00:00:00 UTC);
    b.details = json!({ "code": "POLI-UMUM" });
    let ha = a.chain_hash(&GENESIS_HASH);
    let hb = b.chain_hash(&ha);
    for (r, prev, hash) in [(&a, &GENESIS_HASH[..], &ha[..]), (&b, &ha[..], &hb[..])] {
        sqlx::query(
            "INSERT INTO audit.event (id, occurred_at, action, resource_type, outcome, details, prev_hash, hash)
             VALUES ($1, $2, $3, $4, 'success', $5, $6, $7)",
        )
        .bind(r.id)
        .bind(r.occurred_at)
        .bind(&r.action)
        .bind(&r.resource_type)
        .bind(&r.details)
        .bind(prev)
        .bind(hash)
        .execute(&pool)
        .await
        .unwrap();
    }

    rosela_db::MIGRATOR.run(&pool).await.unwrap();

    let parts: Vec<String> = sqlx::query_scalar(
        "SELECT c.relname::text FROM pg_inherits i JOIN pg_class c ON c.oid = i.inhrelid
         WHERE i.inhparent = 'audit.event'::regclass ORDER BY 1",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    assert!(parts.contains(&"event_2026_11".to_owned()), "{parts:?}");
    assert!(parts.contains(&"event_2026_12".to_owned()), "{parts:?}");
    let seqs: Vec<i64> = sqlx::query_scalar("SELECT seq FROM audit.event ORDER BY seq")
        .fetch_all(&pool)
        .await
        .unwrap();
    assert_eq!(seqs, vec![1, 2]);

    // New events continue the same chain and the same numbering.
    let (app, _) = app(pool.clone()).await;
    rosela_app::usecase::setup::status(&app).await.unwrap();
    let mut tx = app.db.begin().await.unwrap();
    rosela_db::repo::audit::append(&mut tx, &AuditRecord::now("auth.login", "user_account"))
        .await
        .unwrap();
    tx.commit().await.unwrap();
    assert_eq!(
        rosela_app::usecase::audit_log::verify_chain(&app)
            .await
            .unwrap(),
        ChainCheck::Intact { events: 3 }
    );
    let last: i64 = sqlx::query_scalar("SELECT max(seq) FROM audit.event")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(last, 3);

    // Every partition refuses changes, also when addressed directly.
    for sql in [
        "UPDATE audit.event SET action = 'x'",
        "DELETE FROM audit.event",
        "TRUNCATE audit.event",
        "UPDATE audit.event_2026_11 SET action = 'x'",
        "TRUNCATE audit.event_2026_12",
    ] {
        assert!(sqlx::query(sql).execute(&pool).await.is_err(), "{sql}");
    }
}

#[sqlx::test(migrator = "rosela_db::MIGRATOR")]
async fn runtime_role_can_use_data_but_not_change_schema_or_history(pool: PgPool) {
    let (_app, router) = app(pool.clone()).await;
    let mut c = Client::new(router);
    setup_and_login(&mut c).await;
    let runtime = runtime_pool(&pool).await;
    for sql in [
        "CREATE TABLE core.sneaky (id int)",
        "ALTER TABLE iam.user_account ADD COLUMN sneaky int",
        "DROP TABLE core.tariff",
        "UPDATE audit.event SET action = 'x'",
        "DELETE FROM audit.event",
        "TRUNCATE audit.event",
        "ALTER TABLE core.unit DISABLE ROW LEVEL SECURITY",
    ] {
        let err = sqlx::query(sql).execute(&runtime).await;
        assert!(err.is_err(), "runtime role was allowed: {sql}");
    }
    // Partitions are not reachable directly, only through audit.event.
    let partition: String = sqlx::query_scalar(
        "SELECT c.relname::text FROM pg_inherits i JOIN pg_class c ON c.oid = i.inhrelid
         WHERE i.inhparent = 'audit.event'::regclass LIMIT 1",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    let direct = format!("SELECT * FROM audit.{partition}");
    assert!(sqlx::query(&direct).execute(&runtime).await.is_err());
    // It can still add next month's partition through the definer function.
    sqlx::query("SELECT audit.ensure_partition(now() + interval '2 months')")
        .execute(&runtime)
        .await
        .unwrap();
}

#[sqlx::test(migrator = "rosela_db::MIGRATOR")]
async fn row_level_security_keeps_facilities_apart(pool: PgPool) {
    let (_app, router) = app(pool.clone()).await;
    let mut c = Client::new(router);
    let facility_a = setup_and_login(&mut c).await;
    let res = c
        .post(
            "/api/v1/facilities",
            json!({ "code": "RS-B", "name": "RS B", "kind": "hospital_c" }),
        )
        .await;
    let facility_b = res.body["id"].as_str().unwrap().to_owned();
    for f in [&facility_a, &facility_b] {
        let res = c
            .post(
                &format!("/api/v1/facilities/{f}/units"),
                json!({ "code": "POLI-UMUM", "name": "Poli Umum", "kind": "outpatient" }),
            )
            .await;
        assert_eq!(res.status, StatusCode::CREATED, "{}", res.body);
    }

    let runtime = runtime_pool(&pool).await;
    let count = |scope: Option<(&'static str, String)>| {
        let runtime = runtime.clone();
        async move {
            let mut tx = runtime.begin().await.unwrap();
            if let Some((key, value)) = scope {
                sqlx::query("SELECT set_config($1, $2, true)")
                    .bind(key)
                    .bind(value)
                    .execute(&mut *tx)
                    .await
                    .unwrap();
            }
            // Deliberately no WHERE clause: only the policy filters.
            let n: i64 = sqlx::query_scalar("SELECT count(*) FROM core.unit")
                .fetch_one(&mut *tx)
                .await
                .unwrap();
            let events: i64 = sqlx::query_scalar("SELECT count(*) FROM audit.event")
                .fetch_one(&mut *tx)
                .await
                .unwrap();
            (n, events)
        }
    };
    assert_eq!(count(None).await, (0, 0));
    let (units, events_a) = count(Some(("rosela.facility_id", facility_a.clone()))).await;
    assert_eq!(units, 1);
    assert!(events_a >= 2, "setup and unit events of facility A");
    let (units, events_all) = count(Some(("rosela.scope", "system".into()))).await;
    assert_eq!(units, 2);
    assert!(
        events_all > events_a,
        "system scope also sees sign-in events"
    );

    // Writing another facility's row from facility A's scope is refused.
    let mut tx = runtime.begin().await.unwrap();
    rosela_db::scope_to_facility(&mut tx, facility_a.parse().unwrap())
        .await
        .unwrap();
    let res = sqlx::query(
        "INSERT INTO core.unit (id, facility_id, code, name, kind) VALUES ($1, $2, 'X', 'X', 'other')",
    )
    .bind(uuid::Uuid::now_v7())
    .bind(facility_b.parse::<uuid::Uuid>().unwrap())
    .execute(&mut *tx)
    .await;
    assert!(res.is_err());
}

/// The look-up by name runs as the owner, so it must check the facility
/// itself; and every query depends on the policy function being inlined.
#[sqlx::test(migrations = "../../migrations")]
async fn patient_names_are_found_with_an_index_and_only_in_the_own_facility(pool: PgPool) {
    let (_app, router) = app(pool.clone()).await;
    let mut c = Client::new(router);
    let facility_a = setup_and_login(&mut c).await;
    let res = c
        .post(
            "/api/v1/facilities",
            json!({ "code": "RS-B", "name": "RS B", "kind": "hospital_c" }),
        )
        .await;
    let facility_b = res.body["id"].as_str().unwrap().to_owned();
    for f in [&facility_a, &facility_b] {
        sqlx::query(
            "INSERT INTO patient.patient (id, facility_id, mrn, nik_absent_reason, full_name,
                                          birth_date, sex)
             VALUES (gen_random_uuid(), $1::uuid, '00-00-00-01', 'unidentified', 'Siti Rahayu', '1990-01-01', 'female')",
        )
        .bind(f)
        .execute(&pool)
        .await
        .unwrap();
    }

    let runtime = runtime_pool(&pool).await;
    let found = |scope: Option<String>, facility: String| {
        let runtime = runtime.clone();
        async move {
            let mut tx = runtime.begin().await.unwrap();
            if let Some(f) = scope {
                rosela_db::scope_to_facility(&mut tx, f.parse().unwrap())
                    .await
                    .unwrap();
            }
            sqlx::query_scalar::<_, i64>(
                "SELECT count(*) FROM patient.ids_by_name($1::uuid, 'rahayu')",
            )
            .bind(facility)
            .fetch_one(&mut *tx)
            .await
            .unwrap()
        }
    };
    let (a, b) = (facility_a, facility_b);
    assert_eq!(found(Some(a.clone()), a.clone()).await, 1);
    assert_eq!(found(Some(a.clone()), b.clone()).await, 0);
    assert_eq!(found(None, a.clone()).await, 0);

    // A SET clause or a sub-select in the policy function would make it a
    // call per row again. When it is inlined the plan does not name it.
    let mut tx = runtime.begin().await.unwrap();
    let plan: Vec<String> = sqlx::query_scalar("EXPLAIN SELECT * FROM patient.patient")
        .fetch_all(&mut *tx)
        .await
        .unwrap();
    let plan = plan.join("\n");
    assert!(plan.contains("current_setting"), "{plan}");
    assert!(!plan.contains("in_facility_scope"), "{plan}");
}

/// With a generic plan, a list with optional filters reads whole tables.
#[sqlx::test(migrations = "../../migrations")]
async fn queries_are_planned_for_their_values(pool: PgPool) {
    use sqlx::ConnectOptions;
    let url = pool.connect_options().to_url_lossy();
    let db = rosela_db::connect(url.as_str(), 1).await.unwrap();
    let mode: String = sqlx::query_scalar("SHOW plan_cache_mode")
        .fetch_one(&db)
        .await
        .unwrap();
    assert_eq!(mode, "force_custom_plan");
}

/// A day of the facility, as an instant range.
#[sqlx::test(migrations = "../../migrations")]
async fn a_day_starts_at_midnight_in_the_facility(pool: PgPool) {
    let (_app, router) = app(pool.clone()).await;
    let mut c = Client::new(router);
    let facility = setup_and_login(&mut c).await;
    let start: time::OffsetDateTime =
        sqlx::query_scalar("SELECT core.day_start($1::uuid, '2026-12-31')")
            .bind(&facility)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(start, datetime!(2026-12-30 17:00 UTC));
}

#[sqlx::test(migrator = "rosela_db::MIGRATOR")]
async fn migrate_prepares_a_runtime_login_role(pool: PgPool) {
    let role = "rosela_api_test";
    let password = "test-runtime-password-1234";
    assert!(
        rosela_db::ensure_runtime_login(&pool, "pg_bad", password)
            .await
            .is_err()
    );
    assert!(
        rosela_db::ensure_runtime_login(&pool, role, "short")
            .await
            .is_err()
    );
    rosela_db::ensure_runtime_login(&pool, role, password)
        .await
        .unwrap();
    // Running it again (next upgrade) only refreshes the password.
    rosela_db::ensure_runtime_login(&pool, role, password)
        .await
        .unwrap();

    let options = (*pool.connect_options())
        .clone()
        .username(role)
        .password(password);
    let login = sqlx::postgres::PgPoolOptions::new()
        .max_connections(1)
        .connect_with(options)
        .await
        .unwrap();
    let (user, bypass): (String, bool) = sqlx::query_as(
        "SELECT current_user::text, rolbypassrls FROM pg_roles WHERE rolname = current_user",
    )
    .fetch_one(&login)
    .await
    .unwrap();
    assert_eq!(user, role);
    assert!(!bypass);
    let member: bool =
        sqlx::query_scalar("SELECT pg_has_role(current_user, 'rosela_runtime', 'USAGE')")
            .fetch_one(&login)
            .await
            .unwrap();
    assert!(member);
    assert!(
        sqlx::query("CREATE TABLE core.sneaky (id int)")
            .execute(&login)
            .await
            .is_err()
    );
}

#[sqlx::test(migrator = "rosela_db::MIGRATOR")]
async fn a_non_superuser_owner_can_refresh_the_runtime_role(pool: PgPool) {
    // A server without Docker owns the schema with a CREATEROLE login that
    // is not a superuser; migrating twice must not fail on role attributes.
    let owner = "rosela_owner_nosuper_test";
    let role = "rosela_api_nosuper_test";
    let password = "test-runtime-password-1234";
    for stmt in [
        format!("DROP ROLE IF EXISTS {role}"),
        format!("DROP ROLE IF EXISTS {owner}"),
        format!("CREATE ROLE {owner} LOGIN CREATEROLE PASSWORD '{password}'"),
        format!("GRANT rosela_runtime TO {owner} WITH ADMIN OPTION"),
    ] {
        sqlx::query(&stmt).execute(&pool).await.unwrap();
    }
    let options = (*pool.connect_options())
        .clone()
        .username(owner)
        .password(password);
    let as_owner = sqlx::postgres::PgPoolOptions::new()
        .max_connections(1)
        .connect_with(options)
        .await
        .unwrap();
    rosela_db::ensure_runtime_login(&as_owner, role, password)
        .await
        .unwrap();
    rosela_db::ensure_runtime_login(&as_owner, role, password)
        .await
        .unwrap();

    // A runtime role that a superuser let bypass row-level security is refused.
    sqlx::query(&format!("ALTER ROLE {role} BYPASSRLS"))
        .execute(&pool)
        .await
        .unwrap();
    assert!(matches!(
        rosela_db::ensure_runtime_login(&as_owner, role, password).await,
        Err(rosela_db::RoleError::TooPowerful)
    ));
    as_owner.close().await;
    for stmt in [
        format!("DROP ROLE {role}"),
        format!("DROP OWNED BY {owner}"),
        format!("DROP ROLE {owner}"),
    ] {
        sqlx::query(&stmt).execute(&pool).await.unwrap();
    }
}

/// The URL of the per-test database, built from DATABASE_URL.
fn test_db_url(pool: &PgPool) -> String {
    let mut url = url::Url::parse(&std::env::var("DATABASE_URL").unwrap()).unwrap();
    url.set_path(pool.connect_options().get_database().unwrap());
    url.to_string()
}

#[sqlx::test(migrator = "rosela_db::MIGRATOR")]
async fn upgrade_checks_the_installation_and_records_itself(pool: PgPool) {
    let (_app, router) = app(pool.clone()).await;
    let mut c = Client::new(router);
    setup_and_login(&mut c).await;
    let mut config = rosela_app::Config::default();
    config.database.url = test_db_url(&pool);

    let report = rosela_app::maintenance::upgrade(&config, true)
        .await
        .unwrap();
    assert!(report.pending.is_empty(), "{:?}", report.pending);
    assert!(report.audit_events >= 2);
    assert!(!report.applied);

    let report = rosela_app::maintenance::upgrade(&config, false)
        .await
        .unwrap();
    assert!(report.applied);
    let n: i64 =
        sqlx::query_scalar("SELECT count(*) FROM audit.event WHERE action = 'system.upgrade'")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(n, 1);

    // A database that a newer release migrated is refused.
    sqlx::query(
        "INSERT INTO _sqlx_migrations (version, description, success, checksum, execution_time)
         VALUES (29991231000001, 'from the future', true, '\\x00', 0)",
    )
    .execute(&pool)
    .await
    .unwrap();
    let err = rosela_app::maintenance::upgrade(&config, true)
        .await
        .unwrap_err();
    assert!(err.to_string().contains("newer Rosela-SIMRS"), "{err}");
}
