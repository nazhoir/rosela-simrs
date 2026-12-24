// SPDX-License-Identifier: AGPL-3.0-or-later
//! The mobile round list: a user linked to an employee record sees their
//! open visits with the CPPT state; a nurse sees a unit. All patient data
//! here is made up.
#![allow(clippy::unwrap_used)]

mod common;

use common::*;
use http::StatusCode;
use serde_json::{Value, json};
use sqlx::PgPool;

async fn user_id(admin: &mut Client, f: &str, username: &str) -> (String, Value) {
    let res = admin.get(&format!("/api/v1/facilities/{f}/users")).await;
    let u = res.body["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|u| u["username"] == username)
        .unwrap()
        .clone();
    (u["id"].as_str().unwrap().to_owned(), u["role_ids"].clone())
}

#[sqlx::test(migrator = "rosela_db::MIGRATOR")]
async fn a_doctor_sees_their_patients_and_the_cppt_state(pool: PgPool) {
    let (_app, router) = app(pool.clone()).await;
    let mut admin = Client::new(router);
    let f = setup_and_login(&mut admin).await;
    seed_codes(&pool).await;
    let (unit, employee, schedule) = clinic(&mut admin, &pool, &f, 10).await;
    let mut doctor = user_with_role(&mut admin, &f, "dokter", "doctor").await;
    let mut nurse = user_with_role(&mut admin, &f, "perawat", "nurse").await;
    let rounds = format!("/api/v1/facilities/{f}/rounds");

    // Not linked yet: nothing to show, and the app can say why.
    let res = doctor.get(&rounds).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    assert!(res.body["practitioner_name"].is_null());
    assert_eq!(res.body["patients"].as_array().unwrap().len(), 0);

    let (doctor_id, roles) = user_id(&mut admin, &f, "dokter").await;
    let res = admin
        .send(
            "PUT",
            &format!("/api/v1/facilities/{f}/users/{doctor_id}"),
            Some(json!({ "display_name": "dokter", "role_ids": roles, "employee_id": employee })),
            true,
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    assert_eq!(res.body["employee_id"], employee.as_str());

    // One employee is one account.
    let (nurse_id, nurse_roles) = user_id(&mut admin, &f, "perawat").await;
    let res = admin
        .send(
            "PUT",
            &format!("/api/v1/facilities/{f}/users/{nurse_id}"),
            Some(json!({ "display_name": "perawat", "role_ids": nurse_roles, "employee_id": employee })),
            true,
        )
        .await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", res.body);
    assert_eq!(res.body["error"]["code"], "iam.employee_taken");

    let res = admin
        .post(
            &format!("/api/v1/facilities/{f}/patients"),
            patient_body("3301010101010009", "Sari Contoh"),
        )
        .await;
    let patient = res.body["id"].as_str().unwrap().to_owned();
    let res = admin
        .post(
            &format!("/api/v1/facilities/{f}/visits"),
            json!({ "patient_id": patient, "unit_id": unit, "schedule_id": schedule }),
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.body);
    let visit = res.body["id"].as_str().unwrap().to_owned();

    let res = doctor.get(&rounds).await;
    assert_eq!(res.body["practitioner_name"], "dr. Contoh Dokter, Sp.PD");
    let list = res.body["patients"].as_array().unwrap();
    assert_eq!(list.len(), 1, "{}", res.body);
    assert_eq!(list[0]["visit"]["id"], visit.as_str());
    assert_eq!(list[0]["notes_signed"], 0);
    assert_eq!(list[0]["my_draft"], false);

    // A nurse records vitals for the unit; the doctor writes and signs CPPT.
    let res = nurse
        .post(
            &format!("/api/v1/facilities/{f}/visits/{visit}/vitals"),
            json!({ "systolic": 130, "diastolic": 85, "pulse": 88, "temperature": "36.8" }),
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.body);
    let note = format!("/api/v1/facilities/{f}/visits/{visit}/note");
    let res = doctor
        .send(
            "PUT",
            &note,
            Some(json!({ "subjective": "Pusing sejak pagi", "assessment": "Hipertensi" })),
            true,
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    let res = doctor.get(&rounds).await;
    let p = &res.body["patients"][0];
    assert_eq!(p["my_draft"], true);
    assert_eq!(p["vitals"]["systolic"], 130);
    let res = doctor.post(&format!("{note}/sign"), json!({})).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    let res = doctor.get(&rounds).await;
    let p = &res.body["patients"][0];
    assert_eq!(p["my_draft"], false);
    assert_eq!(p["notes_signed"], 1);
    assert!(p["last_note_at"].is_string());

    // A nurse without a link picks the unit.
    let res = nurse.get(&format!("{rounds}?unit_id={unit}")).await;
    assert_eq!(
        res.body["patients"].as_array().unwrap().len(),
        1,
        "{}",
        res.body
    );
    assert_eq!(res.body["patients"][0]["my_draft"], false);

    // Without a unit or a link there is no one to show.
    let res = nurse.get(&rounds).await;
    assert_eq!(res.body["patients"].as_array().unwrap().len(), 0);
}
