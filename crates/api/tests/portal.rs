// SPDX-License-Identifier: AGPL-3.0-or-later
//! The patient portal: invitation by registration staff, activation with
//! the code, sign-in and lockout, the patient's own visits, laboratory
//! results, radiology reports and invoices, and revoking access. All
//! patient data here is made up.
#![allow(clippy::unwrap_used)]

mod common;

use common::*;
use http::StatusCode;
use serde_json::json;
use sqlx::PgPool;

fn id(res: &Res) -> String {
    res.body["id"].as_str().unwrap().to_owned()
}

const PASSWORD: &str = "kunjungan-sehat-teh-hangat";

#[sqlx::test(migrator = "rosela_db::MIGRATOR")]
async fn patients_read_their_own_record(pool: PgPool) {
    let (_app, router) = app_with(pool.clone(), |c| c.server.trust_proxy_headers = true).await;
    let mut admin = Client::new(router.clone());
    let f = setup_and_login(&mut admin).await;
    seed_codes(&pool).await;
    let (unit, _doctor, schedule) = clinic(&mut admin, &pool, &f, 10).await;
    let mut desk = user_with_role(&mut admin, &f, "loket", "registration_officer").await;
    let mut nurse = user_with_role(&mut admin, &f, "perawat", "nurse").await;
    let mut doctor = user_with_role(&mut admin, &f, "dokter", "doctor").await;
    let api = |p: &str| format!("/api/v1/facilities/{f}/{p}");

    let res = admin
        .post(
            &api("patients"),
            patient_body("3301010101010007", "Lina Contoh"),
        )
        .await;
    let lina = id(&res);
    let mrn = res.body["mrn"].as_str().unwrap().to_owned();
    let birth = res.body["birth_date"].as_str().unwrap().to_owned();
    let res = admin
        .post(
            &api("patients"),
            patient_body("3301010101010015", "Sari Contoh"),
        )
        .await;
    let sari = id(&res);
    for patient in [&lina, &sari] {
        let res = desk
            .post(
                &api("visits"),
                json!({ "patient_id": patient, "unit_id": unit, "schedule_id": schedule }),
            )
            .await;
        assert_eq!(res.status, StatusCode::CREATED, "{}", res.body);
        if patient == &lina {
            doctor
                .post(
                    &api(&format!("visits/{}/diagnoses", id(&res))),
                    json!({ "code": "I10", "kind": "primary" }),
                )
                .await;
            // A validated laboratory order for Lina.
            let visit = id(&res);
            sqlx::query(
                "WITH u AS (SELECT id FROM iam.user_account ORDER BY created_at LIMIT 1),
                      t AS (INSERT INTO lab.test (id, facility_id, code, name, section, specimen,
                                   value_type, unit, reference_low, reference_high)
                            VALUES (gen_random_uuid(), $1::uuid, 'GDS', 'Glukosa darah sewaktu',
                                    'Kimia klinik', 'serum', 'numeric', 'mg/dL', 70, 140)
                            RETURNING id),
                      o AS (INSERT INTO lab.order (id, facility_id, number, visit_id, patient_id,
                                   ordered_by, priority, status, validated_at, validated_by,
                                   conclusion)
                            SELECT gen_random_uuid(), $1::uuid, 'LAB-2026-000001', $2::uuid,
                                   $3::uuid, u.id, 'routine', 'validated', now(), u.id,
                                   'Glukosa sedikit tinggi'
                            FROM u RETURNING id),
                      i AS (INSERT INTO lab.order_item (id, facility_id, order_id, test_id,
                                   test_name, section, specimen, value_type, unit, reference_low,
                                   reference_high, position)
                            SELECT gen_random_uuid(), $1::uuid, o.id, t.id,
                                   'Glukosa darah sewaktu', 'Kimia klinik', 'serum', 'numeric',
                                   'mg/dL', 70, 140, 1
                            FROM o, t RETURNING id)
                 INSERT INTO lab.result (id, facility_id, order_item_id, value_numeric, flag,
                        entered_by)
                 SELECT gen_random_uuid(), $1::uuid, i.id, 152, 'high', u.id FROM i, u",
            )
            .bind(&f)
            .bind(&visit)
            .bind(&lina)
            .execute(&pool)
            .await
            .unwrap();
        }
    }

    // Staff invite Lina; the code is shown once.
    let portal = api(&format!("patients/{lina}/portal"));
    let res = nurse.post(&format!("{portal}/invite"), json!({})).await;
    assert_eq!(res.status, StatusCode::FORBIDDEN);
    let res = desk.post(&format!("{portal}/invite"), json!({})).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    let code = res.body["code"].as_str().unwrap().to_owned();
    assert_eq!(res.body["mrn"], mrn.as_str());
    let res = desk.get(&portal).await;
    assert_eq!(res.body["status"], "invited");
    assert!(!res.body.to_string().contains(&code));

    // The patient's own browser.
    let mut patient = Client::new(router.clone());
    let res = patient.get("/api/v1/portal/facilities").await;
    assert_eq!(res.body["items"][0]["id"], f.as_str(), "{}", res.body);
    let res = patient.get("/api/v1/portal/me").await;
    assert_eq!(res.status, StatusCode::UNAUTHORIZED);
    let activate = |code: &str, birth: &str, password: &str| {
        json!({ "facility_id": f, "mrn": mrn, "birth_date": birth, "code": code,
                "password": password })
    };
    let res = patient
        .send(
            "POST",
            "/api/v1/portal/activate",
            Some(activate("salah-kode-0000", &birth, PASSWORD)),
            false,
        )
        .await;
    assert_eq!(res.body["error"]["code"], "portal.activation_invalid");
    let res = patient
        .send(
            "POST",
            "/api/v1/portal/activate",
            Some(activate(&code, "1990-01-01", PASSWORD)),
            false,
        )
        .await;
    assert_eq!(res.body["error"]["code"], "portal.activation_invalid");
    let res = patient
        .send(
            "POST",
            "/api/v1/portal/activate",
            Some(activate(&code, &birth, "pendek")),
            false,
        )
        .await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", res.body);
    let typed = code.to_uppercase().replace('-', " ");
    let res = patient
        .send(
            "POST",
            "/api/v1/portal/activate",
            Some(activate(&typed, &birth, PASSWORD)),
            false,
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    patient.take_tokens(&res);
    assert!(patient.cookies.contains_key("rosela_portal"));
    // The browser becomes known to the account.
    assert!(patient.cookies.contains_key("rosela_portal_device"));
    // The code works once.
    let mut other = Client::new(router.clone());
    let res = other
        .send(
            "POST",
            "/api/v1/portal/activate",
            Some(activate(&code, &birth, PASSWORD)),
            false,
        )
        .await;
    assert_eq!(res.body["error"]["code"], "portal.activation_invalid");

    // Lina sees her own record only.
    let res = patient.get("/api/v1/portal/me").await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    assert_eq!(res.body["full_name"], "Lina Contoh");
    let res = patient.get("/api/v1/portal/visits").await;
    let visits = res.body["items"].as_array().unwrap();
    assert_eq!(visits.len(), 1, "{}", res.body);
    assert!(
        visits[0]["diagnoses"][0]
            .as_str()
            .unwrap()
            .starts_with("I10")
    );
    let res = patient.get("/api/v1/portal/lab-results").await;
    let orders = res.body["items"].as_array().unwrap();
    assert_eq!(orders.len(), 1, "{}", res.body);
    let item = &orders[0]["items"][0];
    assert_eq!(item["value"], "152");
    assert_eq!(item["reference"], "70 - 140");
    assert_eq!(item["flag"], "high");
    let res = patient.get("/api/v1/portal/radiology-reports").await;
    assert!(res.body["items"].as_array().unwrap().is_empty());
    let res = patient.get("/api/v1/portal/invoices").await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);

    // Changing requests need the portal's CSRF token.
    let res = patient
        .send("POST", "/api/v1/portal/logout", None, false)
        .await;
    assert_eq!(res.status, StatusCode::FORBIDDEN);
    let res = patient
        .send("POST", "/api/v1/portal/logout", None, true)
        .await;
    assert_eq!(res.status, StatusCode::NO_CONTENT, "{}", res.body);
    let res = patient.get("/api/v1/portal/me").await;
    assert_eq!(res.status, StatusCode::UNAUTHORIZED);

    // Signing in, and a lock after repeated failures.
    let login = |password: &str| json!({ "facility_id": f, "mrn": mrn, "password": password });
    let res = patient
        .send("POST", "/api/v1/portal/login", Some(login(PASSWORD)), false)
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    patient.take_tokens(&res);
    let mut last = None;
    for _ in 0..5 {
        let res = other
            .send(
                "POST",
                "/api/v1/portal/login",
                Some(login("bukan-kata-sandinya-123")),
                false,
            )
            .await;
        last = Some(res);
    }
    let last = last.unwrap();
    assert_eq!(last.status, StatusCode::TOO_MANY_REQUESTS, "{}", last.body);
    assert!(last.headers.contains_key(http::header::RETRY_AFTER));
    // The lock holds for that address only, so guessing elsewhere does not
    // keep the patient out of their own account.
    let mut at_home = Client::new(router.clone());
    let res = at_home
        .send_with(
            "POST",
            "/api/v1/portal/login",
            Some(login(PASSWORD)),
            false,
            &[("x-forwarded-for", "203.0.113.9")],
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    let res = other
        .send("POST", "/api/v1/portal/login", Some(login(PASSWORD)), false)
        .await;
    assert_eq!(res.status, StatusCode::TOO_MANY_REQUESTS, "{}", res.body);
    // The patient's own browser signed in before, so it is held only to its
    // own lock, even at the address that is locked now. It keeps its value.
    let device = patient.cookies["rosela_portal_device"].clone();
    let res = patient
        .send("POST", "/api/v1/portal/login", Some(login(PASSWORD)), false)
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    patient.take_tokens(&res);
    assert_eq!(patient.cookies["rosela_portal_device"], device);
    // A made-up device value does not get past the lock.
    other.cookies.insert(
        "rosela_portal_device".into(),
        "dibuat-buat-sendiri-0123456789".into(),
    );
    let res = other
        .send("POST", "/api/v1/portal/login", Some(login(PASSWORD)), false)
        .await;
    assert_eq!(res.body["error"]["code"], "auth.locked", "{}", res.body);

    // Guessing from many addresses meets the cap per account, which turns
    // away every browser that never signed in to the account...
    let mut capped = false;
    for i in 0..60 {
        let mut guesser = Client::new(router.clone());
        let res = guesser
            .send_with(
                "POST",
                "/api/v1/portal/login",
                Some(login("bukan-kata-sandinya-123")),
                false,
                &[("x-forwarded-for", &format!("198.51.100.{i}"))],
            )
            .await;
        if res.body["error"]["code"] == "auth.rate_limited" {
            capped = true;
            break;
        }
        assert_eq!(
            res.body["error"]["code"], "portal.invalid_credentials",
            "{}",
            res.body
        );
    }
    assert!(capped, "the cap per account was never reached");
    let mut new_phone = Client::new(router.clone());
    let res = new_phone
        .send_with(
            "POST",
            "/api/v1/portal/login",
            Some(login(PASSWORD)),
            false,
            &[("x-forwarded-for", "192.0.2.77")],
        )
        .await;
    assert_eq!(
        res.body["error"]["code"], "auth.rate_limited",
        "{}",
        res.body
    );
    // ...but not the browsers the patient signed in from before.
    let res = patient
        .send("POST", "/api/v1/portal/login", Some(login(PASSWORD)), false)
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    patient.take_tokens(&res);
    let res = at_home
        .send_with(
            "POST",
            "/api/v1/portal/login",
            Some(login(PASSWORD)),
            false,
            &[("x-forwarded-for", "203.0.113.9")],
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    let res = desk.get(&portal).await;
    assert!(res.body["last_login_at"].is_string(), "{}", res.body);

    // Revoking ends the session at once.
    let res = desk.post(&format!("{portal}/revoke"), json!({})).await;
    assert_eq!(res.body["status"], "revoked", "{}", res.body);
    let res = patient.get("/api/v1/portal/me").await;
    assert_eq!(res.status, StatusCode::UNAUTHORIZED);
    let res = desk
        .post(&api(&format!("patients/{sari}/portal/revoke")), json!({}))
        .await;
    assert_eq!(res.body["error"]["code"], "portal.not_invited");
}
