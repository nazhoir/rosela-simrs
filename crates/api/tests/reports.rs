// SPDX-License-Identifier: AGPL-3.0-or-later
//! Hospital reports from a small made-up day of care: the inpatient census
//! and indicators of a ward, morbidity by ICD-10 code and age group, and
//! outpatient visits by new and returning patients.
#![allow(clippy::unwrap_used)]

mod common;

use common::*;
use http::StatusCode;
use serde_json::{Value, json};
use sqlx::PgPool;

fn id(res: &Res) -> String {
    res.body["id"].as_str().unwrap().to_owned()
}

#[sqlx::test(migrator = "rosela_db::MIGRATOR")]
async fn reports_of_a_period(pool: PgPool) {
    let (_app, router) = app(pool.clone()).await;
    let mut admin = Client::new(router);
    let f = setup_and_login(&mut admin).await;
    seed_codes(&pool).await;
    let (unit, doctor_employee, schedule) = clinic(&mut admin, &pool, &f, 10).await;
    let mut desk = user_with_role(&mut admin, &f, "loket", "registration_officer").await;
    let mut doctor = user_with_role(&mut admin, &f, "dokter", "doctor").await;
    let mut nurse = user_with_role(&mut admin, &f, "perawat", "nurse").await;
    let api = |p: &str| format!("/api/v1/facilities/{f}/{p}");
    let today: String = sqlx::query_scalar(
        "SELECT ((now() AT TIME ZONE time_zone)::date)::text FROM core.facility LIMIT 1",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    let yesterday: String = sqlx::query_scalar("SELECT ($1::date - 1)::text")
        .bind(&today)
        .fetch_one(&pool)
        .await
        .unwrap();

    // A ward with two beds.
    let res = admin
        .post(
            &api("units"),
            json!({ "code": "RI-MAWAR", "name": "Bangsal Mawar", "kind": "inpatient" }),
        )
        .await;
    let ward = id(&res);
    let res = admin
        .post(
            &api("inpatient/rooms"),
            json!({ "unit_id": ward, "code": "M1", "name": "Kamar M1", "care_class": "class_3",
                    "sex": "mixed", "beds": ["A", "B"] }),
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.body);
    let beds: Vec<String> = res.body["beds"]
        .as_array()
        .unwrap()
        .iter()
        .map(|b| b["id"].as_str().unwrap().to_owned())
        .collect();

    // Lina came to the polyclinic yesterday and again today.
    let res = admin
        .post(
            &api("patients"),
            patient_body("3301010101010007", "Lina Contoh"),
        )
        .await;
    let lina = id(&res);
    let mut body = patient_body("3301010101010015", "Sari Contoh");
    body["birth_date"] = json!("1950-02-01");
    let res = admin.post(&api("patients"), body).await;
    let sari = id(&res);
    let visit =
        |patient: &str| json!({ "patient_id": patient, "unit_id": unit, "schedule_id": schedule });
    let res = desk.post(&api("visits"), visit(&lina)).await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.body);
    let first = id(&res);
    doctor
        .post(
            &api(&format!("visits/{first}/diagnoses")),
            json!({ "code": "I10", "kind": "primary" }),
        )
        .await;
    sqlx::query(
        "UPDATE visit.visit SET visit_date = visit_date - 1,
                registered_at = registered_at - interval '1 day' WHERE id = $1::uuid",
    )
    .bind(&first)
    .execute(&pool)
    .await
    .unwrap();
    let res = desk.post(&api("visits"), visit(&lina)).await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.body);
    let res = desk.post(&api("visits"), visit(&sari)).await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.body);

    // Both are admitted directly and leave the same day; Sari dies.
    let admit = |patient: &str, bed: &str| {
        json!({ "patient_id": patient, "bed_id": bed, "attending_id": doctor_employee,
                "origin": "direct", "admission_diagnosis": "Observasi" })
    };
    let res = desk
        .post(&api("inpatient/admissions"), admit(&lina, &beds[0]))
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.body);
    let lina_stay = res.body["visit"]["id"].as_str().unwrap().to_owned();
    let res = desk
        .post(&api("inpatient/admissions"), admit(&sari, &beds[1]))
        .await;
    let sari_stay = res.body["visit"]["id"].as_str().unwrap().to_owned();
    for (stay, code) in [(&lina_stay, "J06.9"), (&sari_stay, "I10")] {
        doctor
            .post(
                &api(&format!("visits/{stay}/diagnoses")),
                json!({ "code": code, "kind": "primary" }),
            )
            .await;
    }
    let res = doctor
        .post(
            &api(&format!("inpatient/admissions/{lina_stay}/discharge")),
            json!({ "kind": "on_advice", "condition": "improved", "hospital_course": "Membaik" }),
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    let res = doctor
        .post(
            &api(&format!("inpatient/admissions/{sari_stay}/discharge")),
            json!({ "kind": "died", "condition": "died", "hospital_course": "Memburuk",
                    "time_of_death": time::OffsetDateTime::now_utc()
                        .format(&time::format_description::well_known::Rfc3339).unwrap() }),
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);

    // The census and indicators of yesterday and today.
    let period = format!("from={yesterday}&to={today}");
    let res = nurse
        .get(&api(&format!("reports/inpatient?{period}")))
        .await;
    assert_eq!(res.status, StatusCode::FORBIDDEN);
    let res = admin
        .get(&api(&format!("reports/inpatient?{period}")))
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    assert_eq!(res.body["days"], 2);
    let wards = res.body["wards"].as_array().unwrap();
    assert_eq!(wards.len(), 1, "{}", res.body);
    let w = &wards[0];
    assert_eq!(w["unit_name"], "Bangsal Mawar");
    assert_eq!(w["beds"], 2);
    assert_eq!(w["admitted"], 2);
    assert_eq!(w["discharged_alive"], 1);
    assert_eq!(w["died_before_48h"], 1);
    assert_eq!(w["patient_days"], 2);
    assert_eq!(w["patients_at_end"], 0);
    let t = &res.body["total"];
    assert_eq!(t["bor"], 50.0, "{}", res.body);
    assert_eq!(t["alos"], 1.0);
    assert_eq!(t["toi"], 1.0);
    assert_eq!(t["bto"], 1.0);
    assert_eq!(t["gdr"], 500.0);
    assert_eq!(t["ndr"], 0.0);
    let res = admin
        .get(&api(&format!(
            "reports/inpatient?from={today}&to={yesterday}"
        )))
        .await;
    assert_eq!(res.body["error"]["code"], "stats.range_reversed");
    let res = admin
        .get(&api("reports/inpatient?from=2024-01-01&to=2026-01-01"))
        .await;
    assert_eq!(res.body["error"]["code"], "stats.range_too_long");

    // Morbidity: discharged inpatients by primary diagnosis.
    let res = admin
        .get(&api(&format!("reports/morbidity?care=inpatient&{period}")))
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    let groups = res.body["age_groups"].as_array().unwrap().clone();
    assert_eq!(groups.len(), 9);
    let rows = res.body["rows"].as_array().unwrap();
    assert_eq!(rows.len(), 2, "{}", res.body);
    let i10 = rows.iter().find(|r| r["code"] == "I10").unwrap();
    assert_eq!(i10["died"], 1);
    assert_eq!(i10["total"], 1);
    let old = groups.iter().position(|g| g == "y65").unwrap();
    assert_eq!(i10["by_age"][old], 1);
    let by_sex = |r: &Value| r["male"].as_i64().unwrap() + r["female"].as_i64().unwrap();
    assert_eq!(by_sex(i10), 1);

    // Outpatients: new cases only, inpatient stays left out.
    let res = admin
        .get(&api(&format!("reports/morbidity?care=outpatient&{period}")))
        .await;
    let rows = res.body["rows"].as_array().unwrap();
    assert_eq!(rows.len(), 1, "{}", res.body);
    assert_eq!(rows[0]["code"], "I10");
    assert_eq!(rows[0]["died"], 0);

    // Visits: Lina's second visit is a returning patient.
    let res = admin
        .get(&api(&format!("reports/outpatient?{period}")))
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    assert_eq!(res.body["units"].as_array().unwrap().len(), 1);
    assert_eq!(res.body["new_patients"], 2, "{}", res.body);
    assert_eq!(res.body["returning"], 1);
    assert_eq!(res.body["total"], 3);
}
