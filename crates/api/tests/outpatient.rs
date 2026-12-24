// SPDX-License-Identifier: AGPL-3.0-or-later
//! Patient registration, practice schedules and outpatient visits. All
//! patient data here is made up.
#![allow(clippy::unwrap_used)]

mod common;

use common::*;
use http::StatusCode;
use serde_json::{Value, json};
use sqlx::PgPool;

/// Today's ISO weekday in the facility's time zone (Asia/Jakarta).
async fn weekday(pool: &PgPool) -> i16 {
    sqlx::query_scalar::<_, i16>(
        "SELECT extract(isodow FROM now() AT TIME ZONE 'Asia/Jakarta')::smallint",
    )
    .fetch_one(pool)
    .await
    .unwrap()
}

/// An outpatient unit, a doctor and today's schedule with a quota.
pub async fn clinic(
    c: &mut Client,
    pool: &PgPool,
    f: &str,
    quota: i32,
) -> (String, String, String) {
    let res = c
        .post(
            &format!("/api/v1/facilities/{f}/units"),
            json!({ "code": "POLI-PD", "name": "Poli Penyakit Dalam", "kind": "outpatient", "queue_prefix": "pd" }),
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.body);
    assert_eq!(res.body["queue_prefix"], "PD");
    let unit = res.body["id"].as_str().unwrap().to_owned();
    let res = c
        .post(
            &format!("/api/v1/facilities/{f}/employees"),
            json!({ "employee_number": "D-001", "full_name": "dr. Contoh Dokter, Sp.PD",
                    "profession": "Dokter spesialis penyakit dalam", "practitioner_kind": "specialist" }),
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.body);
    let doctor = res.body["id"].as_str().unwrap().to_owned();
    let res = c
        .post(
            &format!("/api/v1/facilities/{f}/schedules"),
            json!({ "unit_id": unit, "employee_id": doctor, "weekday": weekday(pool).await,
                    "starts_at": "08:00", "ends_at": "12:00", "quota": quota }),
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.body);
    (unit, doctor, res.body["id"].as_str().unwrap().to_owned())
}

pub fn patient_body(nik: &str, name: &str) -> Value {
    json!({
        "nik": nik, "full_name": name, "birth_place": "Kota Contoh", "birth_date": "1972-03-14",
        "sex": "female", "religion": "islam", "occupation": "Wiraswasta", "education": "senior_high",
        "marital_status": "married", "phone": "0812-0000-0001", "address": "Jl. Contoh No. 1",
        "regency": "Kabupaten Contoh", "province": "Jawa Tengah"
    })
}

#[sqlx::test(migrator = "rosela_db::MIGRATOR")]
async fn patients_get_record_numbers_and_identity_rules(pool: PgPool) {
    let (_app, router) = app(pool.clone()).await;
    let mut c = Client::new(router);
    let f = setup_and_login(&mut c).await;
    let path = format!("/api/v1/facilities/{f}/patients");

    let mut no_id = patient_body("", "Pasien Contoh Satu");
    no_id["nik"] = Value::Null;
    let res = c.post(&path, no_id.clone()).await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(res.body["error"]["code"], "patient.nik_required");

    let res = c
        .post(&path, patient_body("12345", "Pasien Contoh Satu"))
        .await;
    assert_eq!(res.body["error"]["code"], "patient.nik_invalid");

    let res = c
        .post(
            &path,
            patient_body("3301010101010001", "Pasien Contoh Satu"),
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.body);
    assert_eq!(res.body["mrn"], "00-00-00-01");
    assert_eq!(res.body["phone"], "081200000001");
    let first = res.body["id"].as_str().unwrap().to_owned();

    let res = c
        .post(&path, patient_body("3301010101010001", "Orang Lain"))
        .await;
    assert_eq!(res.status, StatusCode::CONFLICT);
    assert_eq!(res.body["error"]["code"], "patient.nik_exists");

    // A newborn without a NIK.
    no_id["nik_absent_reason"] = json!("newborn");
    no_id["full_name"] = json!("Bayi Ny. Contoh");
    let res = c.post(&path, no_id).await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.body);
    assert_eq!(res.body["mrn"], "00-00-00-02");

    // Search: by name, NIK and record number; NIK masked in results.
    let res = c.get(&format!("{path}?q=contoh%20satu")).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    let items = res.body["items"].as_array().unwrap();
    assert_eq!(items.len(), 1);
    assert_eq!(items[0]["nik_masked"], "************0001");
    assert!(items[0].get("nik").is_none());
    let res = c.get(&format!("{path}?q=3301010101010001")).await;
    assert_eq!(res.body["items"][0]["id"], first.as_str());
    let res = c.get(&format!("{path}?q=1")).await;
    assert_eq!(res.body["items"][0]["mrn"], "00-00-00-01");
    let res = c.get(&format!("{path}?q=ab")).await;
    assert_eq!(res.body["error"]["code"], "patient.search_too_short");

    // Correction keeps the record number; opening is audited.
    let mut fix = patient_body("3301010101010001", "Pasien Contoh Satu Benar");
    fix["phone"] = json!("+62 812 0000 0002");
    let res = c
        .send("PUT", &format!("{path}/{first}"), Some(fix), true)
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    assert_eq!(res.body["mrn"], "00-00-00-01");
    assert_eq!(res.body["phone"], "+6281200000002");
    let res = c.get(&format!("{path}/{first}")).await;
    assert_eq!(res.body["full_name"], "Pasien Contoh Satu Benar");
    let actions: Vec<String> = sqlx::query_scalar(
        "SELECT action FROM audit.event WHERE resource_type = 'patient' ORDER BY seq",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    for a in [
        "patient.patient.create",
        "patient.patient.search",
        "patient.patient.update",
        "patient.patient.read",
    ] {
        assert!(actions.iter().any(|x| x == a), "{a} missing in {actions:?}");
    }
    // Nothing typed into the search box reaches the audit log.
    let details: Vec<Value> = sqlx::query_scalar(
        "SELECT details FROM audit.event WHERE action = 'patient.patient.search'",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    assert!(
        details
            .iter()
            .all(|d| !d.to_string().contains("3301010101010001"))
    );
}

#[sqlx::test(migrator = "rosela_db::MIGRATOR")]
async fn visits_get_queue_numbers_and_respect_quota(pool: PgPool) {
    let (_app, router) = app(pool.clone()).await;
    let mut c = Client::new(router);
    let f = setup_and_login(&mut c).await;
    let (unit, doctor, schedule) = clinic(&mut c, &pool, &f, 2).await;

    let res = c
        .get(&format!("/api/v1/facilities/{f}/schedules?today=true"))
        .await;
    assert_eq!(res.body["items"][0]["booked"], 0);
    assert_eq!(res.body["items"][0]["starts_at"], "08:00");

    let mut patients = Vec::new();
    for (i, nik) in ["3301010101010001", "3301010101010002", "3301010101010003"]
        .iter()
        .enumerate()
    {
        let res = c
            .post(
                &format!("/api/v1/facilities/{f}/patients"),
                patient_body(nik, &format!("Pasien Contoh {i}")),
            )
            .await;
        patients.push(res.body["id"].as_str().unwrap().to_owned());
    }
    let visits = format!("/api/v1/facilities/{f}/visits");
    let res = c
        .post(
            &visits,
            json!({ "patient_id": patients[0], "unit_id": unit, "schedule_id": schedule }),
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.body);
    assert_eq!(res.body["queue_code"], "PD-001");
    assert_eq!(res.body["status"], "waiting");
    assert_eq!(res.body["practitioner_id"], doctor.as_str());
    assert_eq!(res.body["payer"], "self_pay");
    assert!(res.body["age_years"].as_i64().unwrap() >= 53);
    let first = res.body["id"].as_str().unwrap().to_owned();

    let res = c
        .post(
            &visits,
            json!({ "patient_id": patients[0], "unit_id": unit, "schedule_id": schedule }),
        )
        .await;
    assert_eq!(res.status, StatusCode::CONFLICT);
    assert_eq!(res.body["error"]["code"], "visit.already_registered");

    let res = c
        .post(
            &visits,
            json!({ "patient_id": patients[1], "unit_id": unit, "schedule_id": schedule }),
        )
        .await;
    assert_eq!(res.body["queue_code"], "PD-002");
    let res = c
        .post(
            &visits,
            json!({ "patient_id": patients[2], "unit_id": unit, "schedule_id": schedule }),
        )
        .await;
    assert_eq!(res.status, StatusCode::CONFLICT);
    assert_eq!(res.body["error"]["code"], "visit.quota_full");

    // Cancelling frees the place in the quota; the number is not reused.
    let res = c
        .post(
            &format!("{visits}/{first}/cancel"),
            json!({ "reason": "Pasien batal datang" }),
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    assert_eq!(res.body["status"], "cancelled");
    let res = c
        .post(
            &visits,
            json!({ "patient_id": patients[2], "unit_id": unit, "schedule_id": schedule }),
        )
        .await;
    assert_eq!(res.body["queue_code"], "PD-003");

    let res = c.get(&format!("{visits}?unit_id={unit}")).await;
    let codes: Vec<&str> = res.body["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v["queue_code"].as_str().unwrap())
        .collect();
    assert_eq!(codes, ["PD-001", "PD-002", "PD-003"]);
    let res = c
        .get(&format!(
            "/api/v1/facilities/{f}/patients/{}/visits",
            patients[0]
        ))
        .await;
    assert_eq!(res.body["items"][0]["status"], "cancelled");
}

#[sqlx::test(migrator = "rosela_db::MIGRATOR")]
async fn other_facilities_and_roles_cannot_reach_patients(pool: PgPool) {
    let (_app, router) = app(pool.clone()).await;
    let mut c = Client::new(router);
    let f = setup_and_login(&mut c).await;
    let res = c
        .post(
            &format!("/api/v1/facilities/{f}/patients"),
            patient_body("3301010101010001", "Pasien Contoh"),
        )
        .await;
    let patient = res.body["id"].as_str().unwrap().to_owned();

    // A second facility in the same installation.
    let res = c
        .post(
            "/api/v1/facilities",
            json!({ "code": "KLINIK-2", "name": "Klinik Kedua", "kind": "clinic" }),
        )
        .await;
    let other = res.body["id"].as_str().unwrap().to_owned();
    let res = c
        .get(&format!("/api/v1/facilities/{other}/patients/{patient}"))
        .await;
    assert_eq!(res.status, StatusCode::NOT_FOUND);
    let res = c
        .get(&format!(
            "/api/v1/facilities/{other}/patients?q=3301010101010001"
        ))
        .await;
    assert_eq!(res.body["items"].as_array().unwrap().len(), 0);
    // Its own numbering starts again at 1.
    let res = c
        .post(
            &format!("/api/v1/facilities/{other}/patients"),
            patient_body("3301010101010001", "Pasien Contoh"),
        )
        .await;
    assert_eq!(res.body["mrn"], "00-00-00-01");

    // A cashier may look patients up but not register them.
    let mut cashier = user_with_role(&mut c, &f, "kasir", "cashier").await;
    let res = cashier
        .get(&format!(
            "/api/v1/facilities/{f}/patients?q=3301010101010001"
        ))
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    let res = cashier
        .post(
            &format!("/api/v1/facilities/{f}/patients"),
            patient_body("3301010101010009", "Pasien Lain"),
        )
        .await;
    assert_eq!(res.status, StatusCode::FORBIDDEN);
}

#[sqlx::test(migrator = "rosela_db::MIGRATOR")]
async fn quota_time_zone_and_inactive_practitioners(pool: PgPool) {
    let (_app, router) = app(pool.clone()).await;
    let mut c = Client::new(router.clone());
    let f = setup_and_login(&mut c).await;
    let (unit, doctor, schedule) = clinic(&mut c, &pool, &f, 1).await;

    // Two desks register for the last place at the same moment: one wins.
    let mut ids = Vec::new();
    for nik in ["3301010101010011", "3301010101010012"] {
        let res = c
            .post(
                &format!("/api/v1/facilities/{f}/patients"),
                patient_body(nik, "Pasien Bersamaan"),
            )
            .await;
        ids.push(res.body["id"].as_str().unwrap().to_owned());
    }
    let mut a = Client::new(router.clone());
    a.cookies = c.cookies.clone();
    a.csrf = c.csrf.clone();
    let mut b = Client::new(router.clone());
    b.cookies = c.cookies.clone();
    b.csrf = c.csrf.clone();
    let url = format!("/api/v1/facilities/{f}/visits");
    let (ra, rb) = tokio::join!(
        a.post(
            &url,
            json!({ "patient_id": ids[0], "unit_id": unit, "schedule_id": schedule })
        ),
        b.post(
            &url,
            json!({ "patient_id": ids[1], "unit_id": unit, "schedule_id": schedule })
        ),
    );
    let mut statuses = [ra.status, rb.status];
    statuses.sort();
    assert_eq!(statuses, [StatusCode::CREATED, StatusCode::CONFLICT]);

    // A deactivated practitioner's schedules are no longer offered today.
    let res = c
        .send(
            "PUT",
            &format!("/api/v1/facilities/{f}/employees/{doctor}"),
            Some(
                json!({ "full_name": "dr. Contoh Dokter, Sp.PD", "profession": "Dokter",
                         "practitioner_kind": "specialist", "is_active": false }),
            ),
            true,
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    let res = c
        .get(&format!("/api/v1/facilities/{f}/schedules?today=true"))
        .await;
    assert!(res.body["items"].as_array().unwrap().is_empty());
    let res = c.get(&format!("/api/v1/facilities/{f}/schedules")).await;
    assert_eq!(res.body["items"][0]["employee_active"], false);

    // The facility's time zone: WIB by default, chosen on creation, changed later.
    let res = c.get("/api/v1/facilities").await;
    assert_eq!(res.body["items"][0]["time_zone"], "wib");
    let res = c
        .post(
            "/api/v1/facilities",
            json!({ "code": "KLINIK-MKS", "name": "Klinik Makassar", "kind": "clinic",
                    "time_zone": "wita" }),
        )
        .await;
    assert_eq!(res.body["time_zone"], "wita", "{}", res.body);
    let res = c
        .send(
            "PUT",
            &format!("/api/v1/facilities/{f}/time-zone"),
            Some(json!({ "time_zone": "wit" })),
            true,
        )
        .await;
    assert_eq!(res.body["time_zone"], "wit", "{}", res.body);
    let zone: String =
        sqlx::query_scalar("SELECT time_zone FROM core.facility WHERE id = $1::uuid")
            .bind(&f)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(zone, "Asia/Jayapura");
    let mut clerk = user_with_role(&mut c, &f, "loket", "registration_officer").await;
    let res = clerk
        .send(
            "PUT",
            &format!("/api/v1/facilities/{f}/time-zone"),
            Some(json!({ "time_zone": "wib" })),
            true,
        )
        .await;
    assert_eq!(res.status, StatusCode::FORBIDDEN);
}
