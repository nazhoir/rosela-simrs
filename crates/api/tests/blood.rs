// SPDX-License-Identifier: AGPL-3.0-or-later
//! The blood bank from donor to patient: criteria, tests, separation,
//! stock, matching groups and the charge. All data here is made up.
#![allow(clippy::unwrap_used)]

mod common;

use common::*;
use http::StatusCode;
use serde_json::{Value, json};
use sqlx::PgPool;

async fn day(pool: &PgPool, back: i32) -> String {
    sqlx::query_scalar(
        "SELECT to_char((now() AT TIME ZONE 'Asia/Jakarta')::date - $1, 'YYYY-MM-DD')",
    )
    .bind(back)
    .fetch_one(pool)
    .await
    .unwrap()
}

fn donation(donor: &str, on: &str) -> Value {
    json!({ "donor_id": donor, "donated_on": on, "kind": "voluntary", "bag_kind": "double",
            "volume_ml": 350, "weight_kg": "60", "haemoglobin": "14.2",
            "systolic": 120, "diastolic": 80 })
}

fn tests(hiv: &str) -> Value {
    json!({ "hiv": hiv, "hbsag": "negative", "hcv": "negative", "syphilis": "negative",
            "malaria": "pending" })
}

fn error(res: &Res) -> &Value {
    &res.body["error"]["code"]
}

/// Red cells and plasma, and their ids.
async fn components(c: &mut Client, blood: &str) -> (String, String) {
    let mut ids = Vec::new();
    for (code, name, kind, days, price) in [
        ("PRC", "Packed Red Cell", "red_cells", 35, "360000"),
        ("FFP", "Fresh Frozen Plasma", "plasma", 365, "300000"),
    ] {
        let body = json!({ "code": code, "name": name, "kind": kind, "shelf_days": days,
                           "price": price, "is_active": true });
        let made = post_ok(c, &format!("{blood}/components"), body.clone()).await;
        ids.push(made["id"].as_str().unwrap().to_owned());
        let res = c.post(&format!("{blood}/components"), body).await;
        assert_eq!(error(&res), "blood.component_exists");
    }
    (ids[0].clone(), ids[1].clone())
}

#[sqlx::test(migrator = "rosela_db::MIGRATOR")]
async fn only_blood_that_passed_its_tests_reaches_the_stock(pool: PgPool) {
    let (_app, router) = app(pool.clone()).await;
    let mut admin = Client::new(router);
    let f = setup_and_login(&mut admin).await;
    let mut analyst = user_with_role(&mut admin, &f, "analis", "lab_analyst").await;
    let mut doctor = user_with_role(&mut admin, &f, "dokter", "doctor").await;
    let blood = format!("/api/v1/facilities/{f}/blood");
    let (red, plasma) = components(&mut analyst, &blood).await;

    let person = json!({ "full_name": "Donor Contoh", "nik": "3301010101010009", "sex": "male",
                         "birth_date": "1990-05-01", "blood_group": "a", "rhesus": "positive" });
    let donor = post_ok(&mut analyst, &format!("{blood}/donors"), person.clone()).await;
    let res = analyst.post(&format!("{blood}/donors"), person).await;
    assert_eq!(error(&res), "blood.donor_exists");
    let donor = donor["id"].as_str().unwrap().to_owned();
    // Who gives blood is for the blood bank alone.
    let res = doctor.get(&format!("{blood}/donors")).await;
    assert_eq!(res.status, StatusCode::FORBIDDEN);

    // Too little haemoglobin, unless a doctor allows it.
    let donations = format!("{blood}/donations");
    let from = day(&pool, 100).await;
    let mut low = donation(&donor, &day(&pool, 90).await);
    low["haemoglobin"] = json!("12.4");
    let res = analyst.post(&donations, low.clone()).await;
    assert_eq!(error(&res), "blood.haemoglobin_out_of_range");
    low["exception"] = json!("dr. Contoh: donor autologus");
    let first = post_ok(&mut analyst, &donations, low).await;
    assert_eq!(first["status"], "collected");
    assert_eq!(first["exception"], "dr. Contoh: donor autologus");
    let res = analyst
        .post(&donations, donation(&donor, &day(&pool, 40).await))
        .await;
    assert_eq!(error(&res), "blood.donated_recently");
    let mut second = donation(&donor, &day(&pool, 1).await);
    second["exception"] = json!("Tidak perlu");
    let second = post_ok(&mut analyst, &donations, second).await;
    assert_eq!(second["exception"], Value::Null, "nothing to except");

    // No bags before every required test is negative.
    let at = |d: &Value, what: &str| format!("{donations}/{}/{what}", d["id"].as_str().unwrap());
    let both = json!({ "component_ids": [red, plasma] });
    let res = analyst.post(&at(&first, "bags"), both.clone()).await;
    assert_eq!(error(&res), "blood.donation_not_cleared");
    let forced = sqlx::query("UPDATE blood.donation SET status = 'cleared'")
        .execute(&pool)
        .await;
    assert!(forced.is_err(), "untested blood was cleared");
    let res = analyst
        .send("PUT", &at(&first, "tests"), Some(tests("pending")), true)
        .await;
    assert_eq!(res.body["status"], "collected", "{}", res.body);
    let res = analyst
        .send("PUT", &at(&first, "tests"), Some(tests("negative")), true)
        .await;
    assert_eq!(res.body["status"], "cleared", "{}", res.body);
    let twice = json!({ "component_ids": [red, red] });
    let res = analyst.post(&at(&first, "bags"), twice).await;
    assert_eq!(error(&res), "blood.parts_invalid");
    let res = analyst.post(&at(&first, "bags"), both.clone()).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    let bags = res.body["items"].as_array().unwrap();
    assert_eq!(bags.len(), 2);
    // Red cells of 90 days ago keep 35 days, plasma a year.
    let expired = |kind: &str| bags.iter().find(|b| b["kind"] == kind).unwrap()["expired"].clone();
    assert_eq!(expired("red_cells"), true);
    assert_eq!(expired("plasma"), false);
    let res = analyst.post(&at(&first, "bags"), both.clone()).await;
    assert_eq!(error(&res), "blood.donation_not_cleared");

    // A reactive test rejects the donation and bars the donor; the list of
    // donors does not say which test.
    let res = analyst
        .send("PUT", &at(&second, "tests"), Some(tests("reactive")), true)
        .await;
    assert_eq!(res.body["status"], "rejected", "{}", res.body);
    let res = analyst.post(&at(&second, "bags"), both).await;
    assert_eq!(error(&res), "blood.donation_not_cleared");
    let res = analyst.get(&format!("{blood}/donors?deferred=true")).await;
    let d = &res.body["items"][0];
    assert_eq!(d["deferred"], true);
    assert_eq!(d["donations"], 2);
    assert!(!d.to_string().to_lowercase().contains("hiv"), "{d}");
    let res = analyst
        .post(&donations, donation(&donor, &day(&pool, 0).await))
        .await;
    assert_eq!(error(&res), "blood.donor_deferred");
    let deferral = format!("{blood}/donors/{donor}/deferral");
    let res = analyst.post(&deferral, json!({})).await;
    assert_eq!(res.body["deferred"], false, "{}", res.body);
    let ended = json!({ "reason": "Tato baru", "until": day(&pool, 1).await });
    let res = analyst.post(&deferral, ended).await;
    assert_eq!(res.body["deferred"], false, "a deferral ends by itself");

    let res = analyst
        .get(&format!("{donations}?from={from}&status=rejected"))
        .await;
    assert_eq!(res.body["items"].as_array().unwrap().len(), 1);
    let res = analyst.get(&format!("{donations}?donor_id={donor}")).await;
    assert_eq!(res.body["items"].as_array().unwrap().len(), 2);
}

#[sqlx::test(migrator = "rosela_db::MIGRATOR")]
async fn blood_is_matched_charged_and_taken_back(pool: PgPool) {
    let (_app, router) = app(pool.clone()).await;
    let mut admin = Client::new(router);
    let f = setup_and_login(&mut admin).await;
    let (unit, _, schedule) = clinic(&mut admin, &pool, &f, 5).await;
    let mut analyst = user_with_role(&mut admin, &f, "analis", "lab_analyst").await;
    let mut doctor = user_with_role(&mut admin, &f, "dokter", "doctor").await;
    let base = format!("/api/v1/facilities/{f}");
    let blood = format!("{base}/blood");
    let (red, plasma) = components(&mut analyst, &blood).await;
    let patient = post_ok(
        &mut admin,
        &format!("{base}/patients"),
        patient_body("3301010101010003", "Rina Contoh"),
    )
    .await;
    let visit = post_ok(
        &mut admin,
        &format!("{base}/visits"),
        json!({ "patient_id": patient["id"], "unit_id": unit, "schedule_id": schedule }),
    )
    .await;
    let visit = visit["id"].as_str().unwrap();

    let today = day(&pool, 0).await;
    let bag = |number: &str, component: &str, group: &str, collected: &str| {
        json!({ "number": number, "component_id": component, "blood_group": group,
                "rhesus": "positive", "collected_on": collected, "expires_on": today })
    };
    let bags = format!("{blood}/bags");
    let last_week = day(&pool, 7).await;
    let delivery = json!({ "source": "UDD Contoh", "bags": [
        bag("K-1", &red, "o", &last_week), bag("K-2", &red, "a", &last_week),
        bag("K-3", &plasma, "o", &last_week)
    ] });
    let res = analyst.post(&bags, delivery.clone()).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    let id = |number: &str| {
        let items = res.body["items"].as_array().unwrap();
        items.iter().find(|b| b["number"] == number).unwrap()["id"].clone()
    };
    let (o_red, a_red, o_plasma) = (id("K-1"), id("K-2"), id("K-3"));
    let res = analyst.post(&bags, delivery).await;
    assert_eq!(error(&res), "blood.bag_exists");
    let mut stale = bag("K-9", &red, "o", &last_week);
    stale["expires_on"] = json!(day(&pool, 1).await);
    let res = analyst
        .post(&bags, json!({ "source": "UDD Contoh", "bags": [stale] }))
        .await;
    assert_eq!(error(&res), "blood.bag_dates_invalid");

    // Red cells of group A do not go to group O, nor plasma of O to A.
    let issues = format!("{blood}/issues");
    let ask = |group: &str, list: Vec<&Value>| {
        json!({ "visit_id": visit, "blood_group": group, "rhesus": "positive",
                "crossmatch": "Kompatibel, Analis Contoh", "received_by": "Ns. Contoh",
                "bag_ids": list })
    };
    for (group, bag) in [("o", &a_red), ("a", &o_plasma)] {
        let res = analyst.post(&issues, ask(group, vec![bag])).await;
        assert_eq!(error(&res), "blood.group_mismatch", "{}", res.body);
    }
    let res = doctor.post(&issues, ask("a", vec![&a_red])).await;
    assert_eq!(res.status, StatusCode::FORBIDDEN);

    // O red cells fit everyone; the price goes on the invoice.
    let given = post_ok(&mut analyst, &issues, ask("a", vec![&o_red, &a_red])).await;
    assert_eq!(given["total"], "720000.00");
    assert_eq!(given["recipient"], "Rina Contoh");
    assert_eq!(given["exception"], Value::Null);
    let res = analyst.post(&issues, ask("a", vec![&a_red])).await;
    assert_eq!(error(&res), "blood.bag_not_available");
    let extra = |pool: PgPool| async move {
        sqlx::query_scalar::<_, i64>(
            "SELECT coalesce(sum(amount), 0)::bigint FROM billing.adjustment WHERE removed_at IS NULL",
        )
        .fetch_one(&pool)
        .await
        .unwrap()
    };
    assert_eq!(extra(pool.clone()).await, 720_000);
    // The doctor sees what the patient got.
    let res = doctor.get(&format!("{issues}?visit_id={visit}")).await;
    assert_eq!(res.body["items"][0]["bags"].as_array().unwrap().len(), 2);

    // Taking it back takes the charge off and returns the bags.
    let void = format!("{issues}/{}/void", given["id"].as_str().unwrap());
    let res = analyst
        .post(&void, json!({ "reason": "Batal transfusi" }))
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    assert_eq!(res.body["void_reason"], "Batal transfusi");
    let res = analyst.post(&void, json!({ "reason": "Dua kali" })).await;
    assert_eq!(error(&res), "blood.issue_voided");
    assert_eq!(extra(pool.clone()).await, 0);
    let res = analyst.get(&bags).await;
    assert_eq!(res.body["items"].as_array().unwrap().len(), 3);

    // Another group on a doctor's word, for someone elsewhere: no invoice.
    let mut outside = ask("a", vec![&o_plasma]);
    outside["visit_id"] = Value::Null;
    outside["exception"] = json!("dr. Contoh: gawat darurat");
    let res = analyst.post(&issues, outside.clone()).await;
    assert_eq!(
        res.status,
        StatusCode::UNPROCESSABLE_ENTITY,
        "a name is needed"
    );
    outside["recipient"] = json!("Pasien RS Lain");
    let given = post_ok(&mut analyst, &issues, outside).await;
    assert_eq!(given["exception"], "dr. Contoh: gawat darurat");
    assert_eq!(extra(pool.clone()).await, 0);
    let void = format!("{issues}/{}/void", given["id"].as_str().unwrap());
    let res = analyst
        .post(
            &void,
            json!({ "reason": "Rantai dingin putus", "discard": true }),
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    let res = analyst
        .get(&format!("{bags}?status=discarded&from={last_week}"))
        .await;
    assert_eq!(res.body["items"][0]["number"], "K-3");

    // Nothing expired leaves, and a bag is discarded once.
    sqlx::query("UPDATE blood.bag SET expires_on = expires_on - 1 WHERE number = 'K-1'")
        .execute(&pool)
        .await
        .unwrap();
    let res = analyst.post(&issues, ask("o", vec![&o_red])).await;
    assert_eq!(error(&res), "blood.bag_expired");
    let discard = format!("{bags}/{}/discard", o_red.as_str().unwrap());
    let reason = json!({ "reason": "Kedaluwarsa" });
    let res = analyst.post(&discard, reason.clone()).await;
    assert_eq!(res.status, StatusCode::NO_CONTENT, "{}", res.body);
    let res = analyst.post(&discard, reason).await;
    assert_eq!(error(&res), "blood.bag_not_available");
}
