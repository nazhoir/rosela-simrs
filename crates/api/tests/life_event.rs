// SPDX-License-Identifier: AGPL-3.0-or-later
//! Births, deaths, immunisations, the overview of a patient, the beds of a
//! facility and the dose of an X-ray. All patient data here is made up.
#![allow(clippy::unwrap_used)]

mod common;

use common::*;
use http::StatusCode;
use serde_json::{Value, json};
use sqlx::PgPool;
use time::format_description::well_known::Rfc3339;
use time::{Duration, OffsetDateTime};

fn hours_ago(n: i64) -> String {
    (OffsetDateTime::now_utc() - Duration::hours(n))
        .format(&Rfc3339)
        .unwrap()
}

async fn patient(c: &mut Client, f: &str, nik: &str, name: &str) -> String {
    let url = format!("/api/v1/facilities/{f}/patients");
    id(&c.post(&url, patient_body(nik, name)).await)
}

#[sqlx::test(migrator = "rosela_db::MIGRATOR")]
async fn a_child_born_alive_gets_a_record(pool: PgPool) {
    let (_app, router) = app(pool.clone()).await;
    let mut admin = Client::new(router);
    let f = setup_and_login(&mut admin).await;
    let (unit, doctor, _) = clinic(&mut admin, &pool, &f, 10).await;
    let base = format!("/api/v1/facilities/{f}");
    let mut midwife = user_with_role(&mut admin, &f, "bidan", "nurse").await;
    let mut desk = user_with_role(&mut admin, &f, "admisi", "registration_officer").await;
    let mother = patient(&mut admin, &f, "3301010101010003", "Tuti Contoh").await;
    let mut man = patient_body("3301010101010002", "Budi Contoh");
    man["sex"] = json!("male");
    let father = id(&admin.post(&format!("{base}/patients"), man).await);
    let mut visit = async |who: &str| {
        let url = format!("{base}/visits");
        id(&admin
            .post(&url, json!({ "patient_id": who, "unit_id": unit }))
            .await)
    };
    let of_mother = visit(&mother).await;
    let of_father = visit(&father).await;
    let url = format!("{base}/visits/{of_mother}/births");
    let birth = |extra: Value| {
        let mut b = json!({ "outcome": "live", "born_at": hours_ago(2), "sex": "female",
            "delivery": "spontaneous", "gestation_weeks": 39, "child_number": 2, "weight_g": 3100,
            "length_cm": "49.5", "apgar_1": 8, "apgar_5": 9, "attendant_id": doctor });
        b.as_object_mut()
            .unwrap()
            .extend(extra.as_object().unwrap().clone());
        b
    };

    let res = desk.post(&url, birth(json!({}))).await;
    assert_eq!(res.status, StatusCode::FORBIDDEN);
    let res = midwife
        .post(
            &format!("{base}/visits/{of_father}/births"),
            birth(json!({})),
        )
        .await;
    assert_eq!(res.body["error"]["code"], "patient.birth_mother");
    let res = midwife
        .post(&url, birth(json!({ "weight_g": 31_000 })))
        .await;
    assert_eq!(res.body["error"]["code"], "patient.measure_range");
    let res = midwife
        .post(&url, birth(json!({ "born_at": hours_ago(-2) })))
        .await;
    assert_eq!(res.body["error"]["code"], "patient.time_in_future");

    let res = midwife.post(&url, birth(json!({ "several": true }))).await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.body);
    assert_eq!(res.body["child_name"], "Bayi 1 Ny. Tuti Contoh");
    assert_eq!(res.body["child_mrn"], "00-00-00-03");
    assert_eq!(res.body["length_cm"], "49.5");
    let (first, child) = (id(&res), res.body["child_id"].clone());
    let res = midwife.post(&url, birth(json!({}))).await;
    assert_eq!(res.body["error"]["code"], "patient.birth_exists");
    let second = json!({ "birth_order": 2, "several": true, "outcome": "stillborn" });
    let res = midwife.post(&url, birth(second)).await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.body);
    assert!(res.body["child_id"].is_null());

    let res = admin
        .get(&format!("{base}/patients/{}", child.as_str().unwrap()))
        .await;
    assert_eq!(res.body["nik_absent_reason"], "newborn");
    assert_eq!(res.body["mother_name"], "Tuti Contoh");
    assert_eq!(res.body["address"], "Jl. Contoh No. 1");

    // Taken back: gone from the list, while the child's record stays.
    let res = midwife
        .post(
            &format!("{base}/births/{first}/void"),
            json!({ "reason": "Salah catat" }),
        )
        .await;
    assert_eq!(res.status, StatusCode::NO_CONTENT);
    let res = midwife.get(&url).await;
    assert_eq!(res.body["items"].as_array().unwrap().len(), 1);
    let res = midwife.post(&url, birth(json!({}))).await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.body);
    // Two hours ago can be last month.
    let res = admin.get(&format!("{base}/births?from=2020-01-01")).await;
    assert_eq!(res.body["items"].as_array().unwrap().len(), 2);
}

#[sqlx::test(migrator = "rosela_db::MIGRATOR")]
async fn a_death_ends_visits_and_appointments(pool: PgPool) {
    let (_app, router) = app(pool.clone()).await;
    let mut admin = Client::new(router);
    let f = setup_and_login(&mut admin).await;
    seed_codes(&pool).await;
    let (unit, doctor_id, _) = clinic(&mut admin, &pool, &f, 10).await;
    let base = format!("/api/v1/facilities/{f}");
    let mut doctor = user_with_role(&mut admin, &f, "dokter", "doctor").await;
    let mut desk = user_with_role(&mut admin, &f, "admisi", "registration_officer").await;
    let budi = patient(&mut admin, &f, "3301010101010002", "Budi Contoh").await;
    let lina = patient(&mut admin, &f, "3301010101010007", "Lina Contoh").await;

    // Recorded by hand, with the cause named after its code.
    let death = format!("{base}/patients/{budi}/death");
    let res = desk.get(&death).await;
    assert!(res.body["death"].is_null());
    let body = |code: &str| {
        json!({ "died_at": hours_ago(30), "place": "home", "immediate_cause": "Gagal napas",
                "underlying_code": code })
    };
    let res = desk.send("PUT", &death, Some(body("I10")), true).await;
    assert_eq!(res.status, StatusCode::FORBIDDEN);
    let res = doctor.send("PUT", &death, Some(body("Q99.99")), true).await;
    assert_eq!(res.body["error"]["code"], "emr.code_unknown");
    let res = doctor.send("PUT", &death, Some(body("I10")), true).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    assert!(!res.body["underlying_cause"].is_null());
    // The desk learns of the death, not of its cause.
    let res = desk.get(&death).await;
    assert_eq!(res.body["death"]["place"], "home");
    assert!(res.body["death"]["immediate_cause"].is_null());
    let res = desk.get(&format!("{base}/deaths")).await;
    assert_eq!(res.status, StatusCode::FORBIDDEN);

    let walk_in = json!({ "patient_id": budi, "unit_id": unit });
    let visits = format!("{base}/visits");
    let res = desk.post(&visits, walk_in.clone()).await;
    assert_eq!(res.body["error"]["code"], "patient.deceased");

    // The wrong patient after all.
    let res = doctor
        .post(
            &format!("{death}/remove"),
            json!({ "reason": "Salah pasien" }),
        )
        .await;
    assert_eq!(res.status, StatusCode::NO_CONTENT, "{}", res.body);
    let res = desk.post(&visits, walk_in).await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.body);

    // A patient who arrived dead is recorded by the disposition.
    let res = admin
        .post(
            &format!("{base}/units"),
            json!({ "code": "IGD", "name": "Instalasi Gawat Darurat", "kind": "emergency" }),
        )
        .await;
    let igd = id(&res);
    let res = admin
        .post(
            &format!("{base}/emergency/arrivals"),
            json!({ "unit_id": igd, "patient_id": lina, "arrival_mode": "walk_in",
                    "case_kind": "non_trauma", "chief_complaint": "Tidak sadar" }),
        )
        .await;
    let visit = res.body["visit"]["id"].as_str().unwrap().to_owned();
    let res = doctor
        .post(
            &format!("{base}/emergency/visits/{visit}/disposition"),
            json!({ "disposition": "dead_on_arrival", "practitioner_id": doctor_id }),
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    let death = format!("{base}/patients/{lina}/death");
    let res = doctor.get(&death).await;
    assert_eq!(res.body["death"]["place"], "before_arrival");
    assert_eq!(res.body["death"]["visit_id"], visit.as_str());
    assert_eq!(res.body["death"]["unit_name"], "Instalasi Gawat Darurat");
    let res = doctor
        .post(
            &format!("{death}/remove"),
            json!({ "reason": "Salah pasien" }),
        )
        .await;
    assert_eq!(res.body["error"]["code"], "patient.death_in_visit");
    let res = doctor.get(&format!("{base}/deaths")).await;
    assert_eq!(res.body["items"].as_array().unwrap().len(), 1);
}

#[sqlx::test(migrator = "rosela_db::MIGRATOR")]
async fn immunisations_and_the_overview(pool: PgPool) {
    let (_app, router) = app(pool.clone()).await;
    let mut admin = Client::new(router);
    let f = setup_and_login(&mut admin).await;
    seed_codes(&pool).await;
    let (unit, doctor_id, _) = clinic(&mut admin, &pool, &f, 10).await;
    let base = format!("/api/v1/facilities/{f}");
    let mut doctor = user_with_role(&mut admin, &f, "dokter", "doctor").await;
    let mut desk = user_with_role(&mut admin, &f, "admisi", "registration_officer").await;
    let who = patient(&mut admin, &f, "3301010101010002", "Budi Contoh").await;

    let url = format!("{base}/patients/{who}/immunizations");
    let given = |day: &str| {
        json!({ "vaccine": "Vaksin Contoh", "given_on": day, "dose_number": 1,
                "batch_no": "AB12", "elsewhere": true, "given_by": "Puskesmas Contoh" })
    };
    let res = desk.post(&url, given("2020-05-04")).await;
    assert_eq!(res.status, StatusCode::FORBIDDEN);
    for day in ["1960-01-01", "2999-01-01"] {
        let res = doctor.post(&url, given(day)).await;
        assert_eq!(res.body["error"]["code"], "emr.immunization_day");
    }
    let res = doctor.post(&url, given("2020-05-04")).await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.body);
    let one = res.body["items"][0]["id"].as_str().unwrap().to_owned();
    // A name typed once can be picked the next time.
    let res = doctor.get(&format!("{base}/vaccines")).await;
    let names = res.body["items"].as_array().unwrap();
    assert!(names.contains(&json!("Vaksin Contoh")) && names.contains(&json!("BCG")));
    let res = doctor
        .post(
            &format!("{base}/immunizations/{one}/remove"),
            json!({ "reason": "Kartu orang lain" }),
        )
        .await;
    assert_eq!(res.status, StatusCode::NO_CONTENT);
    let res = doctor.get(&url).await;
    assert!(res.body["items"].as_array().unwrap().is_empty());

    // The overview holds a visit once it is finished.
    let res = admin
        .post(
            &format!("{base}/visits"),
            json!({ "patient_id": who, "unit_id": unit, "practitioner_id": doctor_id }),
        )
        .await;
    let visit = id(&res);
    let overview = format!("{base}/patients/{who}/overview");
    let res = desk.get(&overview).await;
    assert_eq!(res.status, StatusCode::FORBIDDEN);
    let res = doctor.get(&overview).await;
    assert!(res.body["visits"].as_array().unwrap().is_empty());
    let res = doctor
        .post(
            &format!("{base}/visits/{visit}/diagnoses"),
            json!({ "code": "I10", "kind": "primary" }),
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.body);
    let v = format!("{base}/visits/{visit}/note");
    doctor
        .send("PUT", &v, Some(json!({ "assessment": "Hipertensi" })), true)
        .await;
    let res = doctor
        .post(&format!("{v}/sign"), json!({ "finish": true }))
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    let res = doctor.get(&overview).await;
    let row = &res.body["visits"][0];
    assert_eq!(row["inpatient"], false, "{}", res.body);
    assert!(
        row["diagnoses"][0].as_str().unwrap().starts_with("I10 "),
        "{row}"
    );
}

#[sqlx::test(migrator = "rosela_db::MIGRATOR")]
async fn beds_are_counted_by_ward_and_class(pool: PgPool) {
    let (_app, router) = app(pool.clone()).await;
    let mut admin = Client::new(router);
    let f = setup_and_login(&mut admin).await;
    let base = format!("/api/v1/facilities/{f}");
    let res = admin
        .post(
            &format!("{base}/units"),
            json!({ "code": "RI", "name": "Bangsal Mawar", "kind": "inpatient" }),
        )
        .await;
    let ward = id(&res);
    for (code, class, beds) in [
        ("M1", "class_1", vec!["A"]),
        ("M2", "class_3", vec!["A", "B"]),
        ("M3", "class_3", vec!["A"]),
    ] {
        let res = admin
            .post(
                &format!("{base}/inpatient/rooms"),
                json!({ "unit_id": ward, "code": code, "name": code, "care_class": class,
                        "sex": "mixed", "beds": beds }),
            )
            .await;
        assert_eq!(res.status, StatusCode::CREATED, "{}", res.body);
    }
    let res = admin.get(&format!("{base}/reports/beds")).await;
    let rows = res.body["items"].as_array().unwrap();
    assert_eq!(rows.len(), 2, "{}", res.body);
    assert_eq!(rows[1]["care_class"], "class_3");
    assert_eq!(rows[1]["beds"], 3);
    assert_eq!(rows[1]["occupied"], 0);
}
