// SPDX-License-Identifier: AGPL-3.0-or-later
//! Nutrition: diets, a diet order and its replacement, the kitchen's meal
//! list, trays and intake, nil by mouth, MST screening and a care note.
//! All patient data here is made up.
#![allow(clippy::unwrap_used)]

mod common;

use common::*;
use http::StatusCode;
use serde_json::{Value, json};
use sqlx::PgPool;

#[sqlx::test(migrator = "rosela_db::MIGRATOR")]
async fn diets_meals_and_screening(pool: PgPool) {
    let (_app, router) = app(pool.clone()).await;
    let mut admin = Client::new(router);
    let f = setup_and_login(&mut admin).await;
    let (_clinic, doctor_employee, _) = clinic(&mut admin, &pool, &f, 10).await;
    let mut doctor = user_with_role(&mut admin, &f, "dokter", "doctor").await;
    let mut nurse = user_with_role(&mut admin, &f, "perawat", "nurse").await;
    let mut dietitian = user_with_role(&mut admin, &f, "gizi", "nutritionist").await;
    let today: String = sqlx::query_scalar(
        "SELECT ((now() AT TIME ZONE time_zone)::date)::text FROM core.facility LIMIT 1",
    )
    .fetch_one(&pool)
    .await
    .unwrap();

    let ward = id(&admin
        .post(
            &format!("/api/v1/facilities/{f}/units"),
            json!({ "code": "RI-MAWAR", "name": "Bangsal Mawar", "kind": "inpatient" }),
        )
        .await);
    let room = post_ok(
        &mut admin,
        &format!("/api/v1/facilities/{f}/inpatient/rooms"),
        json!({ "unit_id": ward, "code": "M101", "name": "Kamar M101", "care_class": "class_3",
                "sex": "mixed", "beds": ["A", "B"] }),
    )
    .await;
    let bed = |code: &str| {
        room["beds"]
            .as_array()
            .unwrap()
            .iter()
            .find(|b| b["code"] == code)
            .unwrap()["id"]
            .as_str()
            .unwrap()
            .to_owned()
    };
    let mut stays = Vec::new();
    for (nik, name, b) in [
        ("3301010101010031", "Dewi Contoh", "A"),
        ("3301010101010049", "Tono Contoh", "B"),
    ] {
        let patient = id(&admin
            .post(
                &format!("/api/v1/facilities/{f}/patients"),
                patient_body(nik, name),
            )
            .await);
        let res = post_ok(
            &mut admin,
            &format!("/api/v1/facilities/{f}/inpatient/admissions"),
            json!({ "patient_id": patient, "bed_id": bed(b), "attending_id": doctor_employee,
                    "origin": "direct", "admission_diagnosis": "Diabetes melitus tipe 2" }),
        )
        .await;
        stays.push(res["visit"]["id"].as_str().unwrap().to_owned());
    }
    let (dewi, tono) = (stays[0].clone(), stays[1].clone());

    // Diets.
    let diets = format!("/api/v1/facilities/{f}/nutrition/diets");
    let diet =
        |code: &str, name: &str, kind: &str| json!({ "code": code, "name": name, "kind": kind });
    let res = nurse
        .post(&diets, diet("NB", "Nasi biasa", "regular"))
        .await;
    assert_eq!(res.status, StatusCode::FORBIDDEN);
    let mut bad = diet("DM", "Diet DM", "therapeutic");
    bad["energy_kcal"] = json!(9000);
    let res = dietitian.post(&diets, bad).await;
    assert_eq!(res.body["error"]["code"], "nutrition.energy_invalid");
    let mut dm = diet("dm1700", "Diet DM 1700 kkal", "therapeutic");
    dm["energy_kcal"] = json!(1700);
    let dm = id(&dietitian.post(&diets, dm).await);
    let soft = id(&dietitian.post(&diets, diet("BB", "Bubur", "soft")).await);
    let fast = id(&dietitian
        .post(&diets, diet("PUASA", "Puasa", "nil_by_mouth"))
        .await);
    let res = nurse.get(&diets).await;
    assert_eq!(res.body["items"].as_array().unwrap().len(), 3);

    // Orders: from a meal on; a later one replaces it from its first meal.
    let v = |visit: &str, p: &str| format!("/api/v1/facilities/{f}/visits/{visit}/nutrition{p}");
    let res = doctor
        .post(
            &v(&dewi, "/diet-orders"),
            json!({ "diet_id": dm, "starts_on": "2020-01-01", "starts_meal": "breakfast" }),
        )
        .await;
    assert_eq!(res.body["error"]["code"], "nutrition.start_in_past");
    let res = doctor
        .post(
            &v(&dewi, "/diet-orders"),
            json!({ "diet_id": dm, "starts_on": today, "starts_meal": "breakfast",
                    "restrictions": "Alergi udang" }),
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    let res = nurse
        .post(
            &v(&dewi, "/diet-orders"),
            json!({ "diet_id": soft, "starts_on": today, "starts_meal": "dinner" }),
        )
        .await;
    assert_eq!(res.body["orders"].as_array().unwrap().len(), 2);
    assert_eq!(res.body["orders"][0]["diet_name"], "Bubur");
    doctor
        .post(
            &v(&tono, "/diet-orders"),
            json!({ "diet_id": fast, "starts_on": today, "starts_meal": "breakfast",
                    "note": "Puasa untuk pemeriksaan" }),
        )
        .await;

    // The meal list follows the order in force for each meal.
    let list =
        |meal: &str| format!("/api/v1/facilities/{f}/nutrition/meal-list?date={today}&meal={meal}");
    let res = dietitian.get(&list("lunch")).await;
    let items = res.body["items"].as_array().unwrap().clone();
    assert_eq!(items.len(), 2, "{}", res.body);
    let row = |items: &[Value], visit: &str| {
        items
            .iter()
            .find(|i| i["visit_id"] == visit)
            .unwrap()
            .clone()
    };
    let d = row(&items, &dewi);
    assert_eq!(d["diet_name"], "Diet DM 1700 kkal");
    assert_eq!(d["restrictions"], "Alergi udang");
    assert_eq!(d["bed_code"], "A");
    assert!(d["status"].is_null());
    let res = dietitian.get(&list("dinner")).await;
    let items = res.body["items"].as_array().unwrap().clone();
    assert_eq!(row(&items, &dewi)["diet_name"], "Bubur");
    assert_eq!(row(&items, &tono)["diet_kind"], "nil_by_mouth");

    // Trays: nil by mouth gets none; intake only for a served tray.
    let serve = |meal: &str, status: &str| json!({ "day": today, "meal": meal, "status": status });
    let res = nurse
        .post(&v(&dewi, "/meals"), serve("lunch", "served"))
        .await;
    assert_eq!(res.status, StatusCode::FORBIDDEN);
    let res = dietitian
        .post(&v(&tono, "/meals"), serve("lunch", "served"))
        .await;
    assert_eq!(res.body["error"]["code"], "nutrition.nil_by_mouth");
    let res = dietitian
        .post(&v(&tono, "/meals"), serve("lunch", "not_served"))
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    let res = dietitian
        .post(
            &v(&tono, "/intake"),
            json!({ "day": today, "meal": "lunch", "intake": "all" }),
        )
        .await;
    assert_eq!(res.body["error"]["code"], "nutrition.not_served");
    let res = dietitian
        .post(&v(&dewi, "/meals"), serve("lunch", "served"))
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    let res = dietitian
        .post(
            &v(&dewi, "/intake"),
            json!({ "day": today, "meal": "lunch", "intake": "half" }),
        )
        .await;
    assert_eq!(res.body["meals"][0]["intake"], "half", "{}", res.body);
    let res = dietitian.get(&list("lunch")).await;
    let items = res.body["items"].as_array().unwrap().clone();
    assert_eq!(row(&items, &dewi)["status"], "served");
    assert_eq!(row(&items, &dewi)["intake"], "half");
    let res = dietitian
        .post(
            &v(&dewi, "/meals"),
            json!({ "day": "2999-01-01", "meal": "lunch", "status": "served" }),
        )
        .await;
    assert_eq!(res.body["error"]["code"], "nutrition.day_in_future");

    // Screening: MST 2 or more is a risk, shown on the meal list.
    let res = nurse
        .post(
            &v(&dewi, "/screenings"),
            json!({ "weight_loss": "kg_1_5", "poor_appetite": true }),
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    assert_eq!(res.body["screenings"][0]["score"], 2);
    assert_eq!(res.body["screenings"][0]["at_risk"], true);
    let res = dietitian.get(&list("lunch")).await;
    let items = res.body["items"].as_array().unwrap().clone();
    assert_eq!(row(&items, &dewi)["at_risk"], true);
    assert_eq!(row(&items, &tono)["at_risk"], false);

    // A dietitian's care note.
    let note = json!({ "assessment": "BB turun 4 kg dalam 1 bulan, asupan 50%",
                       "diagnosis": "Asupan oral tidak adekuat",
                       "intervention": "Diet DM 1700 kkal bentuk lunak, makanan selingan 2 kali",
                       "monitoring": "Asupan dan gula darah harian" });
    let res = nurse.post(&v(&dewi, "/care-notes"), note.clone()).await;
    assert_eq!(res.status, StatusCode::FORBIDDEN);
    let res = dietitian.post(&v(&dewi, "/care-notes"), note).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    assert_eq!(res.body["care_notes"].as_array().unwrap().len(), 1);
    let res = doctor.get(&v(&dewi, "")).await;
    assert_eq!(res.body["orders"].as_array().unwrap().len(), 2);
    assert_eq!(res.body["meals"].as_array().unwrap().len(), 1);
}

#[sqlx::test(migrator = "rosela_db::MIGRATOR")]
async fn the_kitchen_sets_when_it_serves(pool: PgPool) {
    let (_app, router) = app(pool.clone()).await;
    let mut admin = Client::new(router);
    let f = setup_and_login(&mut admin).await;
    let mut nurse = user_with_role(&mut admin, &f, "perawat", "nurse").await;
    let url = format!("/api/v1/facilities/{f}/nutrition/meal-times");
    let times = |at: &str| Some(json!({ "items": [{ "meal": "breakfast", "at": at }] }));
    let refused = nurse.send("PUT", &url, times("07:00"), true).await;
    assert_eq!(refused.status, StatusCode::FORBIDDEN);
    let wrong = admin.send("PUT", &url, times("25:00"), true).await;
    assert_eq!(wrong.body["error"]["code"], "nutrition.meal_time_invalid");
    admin.send("PUT", &url, times("06:30"), true).await;
    let set = admin.send("PUT", &url, times("07:00"), true).await;
    assert_eq!(set.status, StatusCode::OK, "{}", set.body);
    let seen = nurse.get(&url).await;
    assert_eq!(
        seen.body["items"],
        json!([{ "meal": "breakfast", "at": "07:00" }])
    );
}
