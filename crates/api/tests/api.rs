// SPDX-License-Identifier: AGPL-3.0-or-later
#![allow(clippy::unwrap_used)]

mod common;

use common::*;
use http::StatusCode;
use rosela_audit::ChainCheck;
use serde_json::json;
use sqlx::PgPool;

#[sqlx::test(migrator = "rosela_db::MIGRATOR")]
async fn setup_runs_once_and_needs_the_token(pool: PgPool) {
    let (_app, router) = app(pool).await;
    let mut c = Client::new(router);
    assert_eq!(
        c.get("/api/v1/setup/status").await.body["needs_setup"],
        true
    );

    let res = c
        .send("POST", "/api/v1/setup", Some(setup_body("wrong")), false)
        .await;
    assert_eq!(res.status, StatusCode::UNAUTHORIZED);
    assert_eq!(res.body["error"]["code"], "setup.token_invalid");

    let mut weak = setup_body(SETUP_TOKEN);
    weak["admin"]["password"] = json!("pendek");
    let res = c.send("POST", "/api/v1/setup", Some(weak), false).await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(res.body["error"]["code"], "auth.password_too_short");

    let res = c
        .send(
            "POST",
            "/api/v1/setup",
            Some(setup_body(SETUP_TOKEN)),
            false,
        )
        .await;
    assert_eq!(res.status, StatusCode::NO_CONTENT);
    assert_eq!(
        c.get("/api/v1/setup/status").await.body["needs_setup"],
        false
    );
    let res = c
        .send(
            "POST",
            "/api/v1/setup",
            Some(setup_body(SETUP_TOKEN)),
            false,
        )
        .await;
    assert_eq!(res.status, StatusCode::CONFLICT);
}

#[sqlx::test(migrator = "rosela_db::MIGRATOR")]
async fn login_csrf_master_data_and_audit(pool: PgPool) {
    let (app, router) = app(pool.clone()).await;
    let mut c = Client::new(router);
    let facility = setup_and_login(&mut c).await;

    let mut stranger = Client::new(c.router.clone());
    let res = stranger.login("admin", "kata-sandi-yang-salah").await;
    assert_eq!(res.status, StatusCode::UNAUTHORIZED);
    assert_eq!(res.body["error"]["code"], "auth.invalid_credentials");
    assert_eq!(
        stranger.get("/api/v1/auth/me").await.status,
        StatusCode::UNAUTHORIZED
    );

    let me = c.get("/api/v1/auth/me").await;
    assert_eq!(me.body["username"], "admin");
    assert!(
        me.body["facilities"][0]["permissions"]
            .as_array()
            .unwrap()
            .len()
            >= 10
    );

    let units = format!("/api/v1/facilities/{facility}/units");
    let unit = json!({ "code": "poli-umum", "name": "Poli Umum", "kind": "outpatient" });
    // Without the CSRF header a cookie request that changes data is refused.
    let res = c.send("POST", &units, Some(unit.clone()), false).await;
    assert_eq!(res.status, StatusCode::FORBIDDEN);
    let res = c.post(&units, unit.clone()).await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.body);
    assert_eq!(res.body["code"], "POLI-UMUM");
    assert_eq!(c.post(&units, unit).await.status, StatusCode::CONFLICT);
    assert_eq!(
        c.get(&units).await.body["items"].as_array().unwrap().len(),
        1
    );

    let tariffs = format!("/api/v1/facilities/{facility}/tariffs");
    let res = c.post(&tariffs, json!({ "code": "KONSUL-UMUM", "name": "Konsultasi dokter umum", "amount": "75000.50" })).await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.body);
    assert_eq!(res.body["amount"], "75000.50");
    let res = c
        .post(
            &tariffs,
            json!({ "code": "X-1", "name": "x", "amount": "-1" }),
        )
        .await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);

    let employees = format!("/api/v1/facilities/{facility}/employees");
    let res = c.post(&employees, json!({ "employee_number": "P-001", "full_name": "dr. Contoh", "profession": "doctor" })).await;
    assert_eq!(res.status, StatusCode::CREATED);
    let res = c.get(&format!("{employees}?q=contoh")).await;
    assert_eq!(res.body["items"].as_array().unwrap().len(), 1);

    rosela_app::usecase::terminology::import_icd10(
        &app,
        "test",
        &[(
            "J06.9".into(),
            "Acute upper respiratory infection, unspecified".into(),
        )],
    )
    .await
    .unwrap();
    let res = c.get("/api/v1/terminology/icd10?q=j06").await;
    assert_eq!(res.body["items"][0]["code"], "J06.9");
    let res = c.get("/api/v1/terminology/icd10?q=respiratory").await;
    assert_eq!(res.body["items"].as_array().unwrap().len(), 1);

    let audit = c
        .get(&format!("/api/v1/facilities/{facility}/audit-events"))
        .await;
    let actions: Vec<&str> = audit.body["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["action"].as_str().unwrap())
        .collect();
    for expected in [
        "system.setup",
        "core.unit.create",
        "core.tariff.create",
        "core.employee.create",
    ] {
        assert!(
            actions.contains(&expected),
            "{expected} missing from {actions:?}"
        );
    }
    assert!(matches!(
        rosela_app::usecase::audit_log::verify_chain(&app)
            .await
            .unwrap(),
        ChainCheck::Intact { .. }
    ));

    // The audit table refuses changes, even from the table owner.
    assert!(
        sqlx::query("UPDATE audit.event SET action = 'x'")
            .execute(&pool)
            .await
            .is_err()
    );
    assert!(
        sqlx::query("DELETE FROM audit.event")
            .execute(&pool)
            .await
            .is_err()
    );

    let res = c.post("/api/v1/auth/logout", json!({})).await;
    assert_eq!(res.status, StatusCode::NO_CONTENT);
    assert_eq!(
        c.get("/api/v1/auth/me").await.status,
        StatusCode::UNAUTHORIZED
    );
}

#[sqlx::test(migrator = "rosela_db::MIGRATOR")]
async fn permissions_are_scoped_per_facility(pool: PgPool) {
    let (app, router) = app(pool.clone()).await;
    let mut admin = Client::new(router.clone());
    let facility_a = setup_and_login(&mut admin).await;
    let res = admin
        .post(
            "/api/v1/facilities",
            json!({ "code": "RS-B", "name": "RS B", "kind": "hospital_c" }),
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.body);
    let facility_b = res.body["id"].as_str().unwrap().to_owned();
    assert_eq!(
        admin.get("/api/v1/facilities").await.body["items"]
            .as_array()
            .unwrap()
            .len(),
        2
    );

    // A staff account in facility A only.
    let hash = app.hasher.hash("petugas-kata-sandi-panjang").unwrap();
    let mut conn = pool.acquire().await.unwrap();
    let id = uuid::Uuid::now_v7();
    rosela_db::repo::iam::insert_user(&mut conn, id, "petugas", "Petugas", &hash)
        .await
        .unwrap();
    rosela_db::repo::iam::grant_role(&mut conn, id, "staff", facility_a.parse().unwrap())
        .await
        .unwrap();

    let mut staff = Client::new(router);
    assert_eq!(
        staff
            .login("petugas", "petugas-kata-sandi-panjang")
            .await
            .status,
        StatusCode::OK
    );
    assert_eq!(
        staff
            .get(&format!("/api/v1/facilities/{facility_a}/units"))
            .await
            .status,
        StatusCode::OK
    );
    let res = staff
        .get(&format!("/api/v1/facilities/{facility_b}/units"))
        .await;
    assert_eq!(res.status, StatusCode::FORBIDDEN);
    assert_eq!(res.body["error"]["code"], "auth.forbidden");
    let res = staff
        .post(
            &format!("/api/v1/facilities/{facility_a}/units"),
            json!({ "code": "X1", "name": "X", "kind": "other" }),
        )
        .await;
    assert_eq!(res.status, StatusCode::FORBIDDEN);
    assert_eq!(
        staff
            .get(&format!("/api/v1/facilities/{facility_a}/telemetry"))
            .await
            .status,
        StatusCode::FORBIDDEN
    );
}

#[sqlx::test(migrator = "rosela_db::MIGRATOR")]
async fn totp_mfa_and_recovery_codes(pool: PgPool) {
    let (_app, router) = app(pool).await;
    let mut c = Client::new(router.clone());
    setup_and_login(&mut c).await;

    let res = c.post("/api/v1/auth/mfa/totp/setup", json!({})).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    let secret_b32 = res.body["secret_base32"].as_str().unwrap().to_owned();
    let secret = totp_rs_secret(&secret_b32);
    let now = time::OffsetDateTime::now_utc().unix_timestamp() as u64;
    let code = rosela_auth::totp::current_code(&secret, "admin", now).unwrap();
    assert_eq!(
        c.post("/api/v1/auth/mfa/totp/confirm", json!({ "code": "000000" }))
            .await
            .status,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    let res = c
        .post("/api/v1/auth/mfa/totp/confirm", json!({ "code": code }))
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    let recovery = res.body["codes"][0].as_str().unwrap().to_owned();
    // Enabling MFA ends the existing sessions.
    assert_eq!(
        c.get("/api/v1/auth/me").await.status,
        StatusCode::UNAUTHORIZED
    );

    let mut c2 = Client::new(router.clone());
    let res = c2.login("admin", ADMIN_PASSWORD).await;
    assert_eq!(res.body["status"], "mfa_required");
    // A pending session cannot reach anything else.
    assert_eq!(
        c2.get("/api/v1/auth/me").await.status,
        StatusCode::UNAUTHORIZED
    );
    let res = c2
        .post("/api/v1/auth/mfa/verify", json!({ "code": code }))
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    c2.cookie = res.set_cookie.clone();
    c2.csrf = res.body["csrf_token"].as_str().map(str::to_owned);
    assert_eq!(c2.get("/api/v1/auth/me").await.body["mfa_enabled"], true);

    // Recovery codes work exactly once.
    for expected in [StatusCode::OK, StatusCode::UNAUTHORIZED] {
        let mut c3 = Client::new(router.clone());
        c3.login("admin", ADMIN_PASSWORD).await;
        let res = c3
            .post("/api/v1/auth/mfa/verify", json!({ "code": recovery }))
            .await;
        assert_eq!(res.status, expected);
    }
}

#[sqlx::test(migrator = "rosela_db::MIGRATOR")]
async fn telemetry_is_off_until_chosen(pool: PgPool) {
    let (_app, router) = app(pool.clone()).await;
    let mut c = Client::new(router);
    let facility = setup_and_login(&mut c).await;
    let path = format!("/api/v1/facilities/{facility}/telemetry");

    let res = c.get(&path).await;
    for key in [
        "update_check",
        "register_facility",
        "public_listing",
        "basic_stats",
    ] {
        assert_eq!(res.body[key], false, "{key}");
    }
    let preview = c.get(&format!("{path}/preview")).await;
    assert!(preview.body["update_check"].is_null() && preview.body["basic_stats"].is_null());
    let ids: i64 = sqlx::query_scalar("SELECT count(*) FROM telemetry.installation")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(ids, 0, "no installation identity before consent");

    let body = json!({ "update_check": true, "register_facility": true, "public_listing": true,
                       "basic_stats": false, "contact_email": "admin@klinik.example" });
    let res = c.send("PUT", &path, Some(body), true).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    let preview = c.get(&format!("{path}/preview")).await;
    assert_eq!(
        preview.body["facility_registration"]["facility_name"],
        "Klinik Contoh"
    );
    assert!(preview.body["basic_stats"].is_null());
    let ids: i64 = sqlx::query_scalar("SELECT count(*) FROM telemetry.installation")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(ids, 1);

    let off = json!({ "update_check": false, "register_facility": false, "public_listing": false, "basic_stats": false });
    assert_eq!(
        c.send("PUT", &path, Some(off), true).await.status,
        StatusCode::OK
    );
    let ids: i64 = sqlx::query_scalar("SELECT count(*) FROM telemetry.installation")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(ids, 0, "identity removed when every option is off");
}

fn totp_rs_secret(b32: &str) -> Vec<u8> {
    // RFC 4648 base32 without padding.
    const ALPHABET: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";
    let mut bits = 0u64;
    let mut n = 0;
    let mut out = Vec::new();
    for ch in b32.bytes().filter(|b| *b != b'=') {
        let v = ALPHABET.iter().position(|a| *a == ch).unwrap() as u64;
        bits = (bits << 5) | v;
        n += 5;
        if n >= 8 {
            n -= 8;
            out.push((bits >> n) as u8);
            bits &= (1 << n) - 1;
        }
    }
    out
}
