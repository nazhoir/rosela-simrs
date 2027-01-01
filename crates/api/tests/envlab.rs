// SPDX-License-Identifier: AGPL-3.0-or-later
//! The environmental laboratory from sample to certificate and payment. All
//! data here is made up.
#![allow(clippy::unwrap_used)]

mod common;

use common::*;
use http::StatusCode;
use serde_json::{Value, json};
use sqlx::PgPool;

fn error(res: &Res) -> &Value {
    &res.body["error"]["code"]
}

async fn parameter(c: &mut Client, lab: &str, name: &str, category: &str, price: &str) -> String {
    let made = post_ok(
        c,
        &format!("{lab}/parameters"),
        json!({ "name": name, "category": category, "method": "Contoh", "price": price }),
    )
    .await;
    made["id"].as_str().unwrap().to_owned()
}

/// Net amount of the journals per account code.
async fn booked(pool: &PgPool) -> Vec<(String, i64)> {
    sqlx::query_as(
        "SELECT a.code, sum(l.debit - l.credit)::bigint FROM finance.journal_line l
         JOIN finance.account a ON a.id = l.account_id GROUP BY 1 ORDER BY 1",
    )
    .fetch_all(pool)
    .await
    .unwrap()
}

#[sqlx::test(migrator = "rosela_db::MIGRATOR")]
async fn a_sample_is_tested_checked_released_and_paid(pool: PgPool) {
    let (_app, router) = app(pool.clone()).await;
    let mut admin = Client::new(router);
    let f = setup_and_login(&mut admin).await;
    let mut analyst = user_with_role(&mut admin, &f, "analis", "lab_analyst").await;
    let mut cashier = user_with_role(&mut admin, &f, "kasir", "cashier").await;
    let mut nurse = user_with_role(&mut admin, &f, "perawat", "nurse").await;
    let base = format!("/api/v1/facilities/{f}");
    let lab = format!("{base}/env-lab");
    let res = admin
        .post(&format!("{base}/finance/accounts/basic"), json!({}))
        .await;
    assert!(res.status.is_success(), "{}", res.body);

    let ph = parameter(&mut analyst, &lab, "pH", "chemistry", "50000").await;
    let smell = parameter(&mut analyst, &lab, "Bau", "physics", "20000").await;
    let lead = parameter(&mut analyst, &lab, "Timbal", "chemistry", "80000").await;
    let res = analyst
        .post(
            &format!("{lab}/parameters"),
            json!({ "name": "PH", "category": "chemistry", "price": "1" }),
        )
        .await;
    assert_eq!(error(&res), "envlab.name_exists");

    let kinds = format!("{lab}/sample-kinds");
    let mut kind = json!({ "name": "Air minum contoh", "standard": "Standar contoh", "limits": [
        { "parameter_id": ph, "lower_limit": "8.5", "upper_limit": "6.5" }
    ] });
    let res = analyst.post(&kinds, kind.clone()).await;
    assert_eq!(error(&res), "envlab.limit_invalid");
    kind["limits"] = json!([
        { "parameter_id": ph, "lower_limit": "6.5", "upper_limit": "8.5" },
        { "parameter_id": smell, "expected": "Tidak berbau" },
        { "parameter_id": lead, "upper_limit": "0.01" }
    ]);
    let made = post_ok(&mut analyst, &kinds, kind.clone()).await;
    let customer = post_ok(
        &mut analyst,
        &format!("{lab}/customers"),
        json!({ "name": "Depot Air Contoh", "business": "Isi ulang air" }),
    )
    .await;

    let samples = format!("{lab}/samples");
    let mut body = json!({ "customer_id": customer["id"], "sample_kind_id": made["id"],
                           "location": "Kran 1", "sampled_on": "2999-01-01" });
    let res = analyst.post(&samples, body.clone()).await;
    assert_eq!(error(&res), "envlab.sampled_after");
    body["sampled_on"] = Value::Null;
    let res = nurse.get(&samples).await;
    assert_eq!(res.status, StatusCode::FORBIDDEN);

    // One cannot be tested, the other can.
    let other = post_ok(&mut analyst, &samples, body.clone()).await;
    let at =
        |d: &Value, what: &str| format!("{samples}/{}/{what}", d["sample"]["id"].as_str().unwrap());
    let res = analyst
        .post(&at(&other, "refuse"), json!({ "reason": "Botol bocor" }))
        .await;
    assert_eq!(res.body["sample"]["status"], "refused", "{}", res.body);
    let taken = post_ok(&mut analyst, &samples, body).await;
    let res = analyst
        .post(&at(&taken, "accept"), json!({ "parameter_ids": [ph, ph] }))
        .await;
    assert_eq!(error(&res), "envlab.parameters_invalid");
    let accept = json!({ "parameter_ids": [ph, smell, lead] });
    let res = analyst.post(&at(&other, "accept"), accept.clone()).await;
    assert_eq!(error(&res), "envlab.sample_moved_on");
    let res = analyst.post(&at(&taken, "accept"), accept).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    assert_eq!(res.body["sample"]["total"], "150000.00");
    assert_eq!(res.body["tests"][0]["name"], "Bau", "physics comes first");

    // A later change of the limits does not touch this sample.
    kind["limits"] = json!([]);
    let res = analyst
        .send(
            "PUT",
            &format!("{kinds}/{}", made["id"].as_str().unwrap()),
            Some(kind),
            true,
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    let results = at(&taken, "results");
    let enter = |list: Vec<(&String, &str)>| {
        let list: Vec<_> = list
            .iter()
            .map(|(p, r)| json!({ "parameter_id": p, "result": r }))
            .collect();
        Some(json!({ "results": list }))
    };
    let res = analyst
        .send(
            "PUT",
            &results,
            enter(vec![(&ph, "7,2"), (&smell, "tidak berbau")]),
            true,
        )
        .await;
    assert_eq!(res.body["sample"]["tested"], 2, "{}", res.body);
    let res = admin.post(&at(&taken, "verify"), json!({})).await;
    assert_eq!(error(&res), "envlab.results_incomplete");
    let res = analyst
        .send("PUT", &results, enter(vec![(&lead, "0,02")]), true)
        .await;
    assert_eq!(res.body["sample"]["failed"], 1, "{}", res.body);

    // Not by who entered them; and back to the analyst once.
    let res = analyst.post(&at(&taken, "verify"), json!({})).await;
    assert_eq!(res.status, StatusCode::FORBIDDEN);
    let res = admin
        .post(&at(&taken, "return"), json!({ "reason": "Ulangi timbal" }))
        .await;
    assert_eq!(
        res.body["sample"]["return_reason"], "Ulangi timbal",
        "{}",
        res.body
    );
    let res = admin
        .send("PUT", &results, enter(vec![(&lead, "< 0,005")]), true)
        .await;
    assert_eq!(res.body["sample"]["failed"], 0, "{}", res.body);
    let res = admin.post(&at(&taken, "verify"), json!({})).await;
    assert_eq!(error(&res), "envlab.own_results");
    analyst
        .send("PUT", &results, enter(vec![(&lead, "<0,005")]), true)
        .await;
    let release = at(&taken, "release");
    let res = admin.post(&release, json!({})).await;
    assert_eq!(error(&res), "envlab.sample_moved_on");
    let res = admin.post(&at(&taken, "verify"), json!({})).await;
    assert_eq!(res.body["sample"]["status"], "verified", "{}", res.body);
    let res = admin
        .post(&release, json!({ "conclusion": "Memenuhi" }))
        .await;
    assert_eq!(res.body["sample"]["status"], "released", "{}", res.body);
    assert_eq!(res.body["sample"]["conclusion"], "Memenuhi");
    let res = analyst
        .send("PUT", &results, enter(vec![(&ph, "9")]), true)
        .await;
    assert_eq!(error(&res), "envlab.sample_moved_on");

    // Paid once; voiding reverses the journal.
    let pay = at(&taken, "pay");
    let res = analyst.post(&pay, json!({ "method": "cash" })).await;
    assert_eq!(res.status, StatusCode::FORBIDDEN);
    let res = cashier
        .post(&at(&other, "pay"), json!({ "method": "cash" }))
        .await;
    assert_eq!(error(&res), "envlab.nothing_to_pay");
    let res = cashier.get(&format!("{samples}?unpaid=true")).await;
    assert_eq!(res.body["items"].as_array().unwrap().len(), 1);
    let res = cashier.post(&pay, json!({ "method": "cash" })).await;
    assert!(
        res.body["sample"]["payment_number"].is_string(),
        "{}",
        res.body
    );
    let res = cashier.post(&pay, json!({ "method": "cash" })).await;
    assert_eq!(error(&res), "envlab.already_paid");
    let net = booked(&pool).await;
    assert_eq!(net.len(), 2, "{net:?}");
    assert!(net.contains(&("1.1.01".to_owned(), 150_000)), "{net:?}");
    let res = cashier
        .post(&format!("{pay}/void"), json!({ "reason": "Salah sampel" }))
        .await;
    assert_eq!(
        res.body["sample"]["payment_number"],
        Value::Null,
        "{}",
        res.body
    );
    assert!(booked(&pool).await.iter().all(|(_, n)| *n == 0));
    let res = cashier
        .post(&format!("{pay}/void"), json!({ "reason": "Lagi" }))
        .await;
    assert_eq!(error(&res), "envlab.not_paid");
    let res = cashier.get(&format!("{samples}?unpaid=true")).await;
    assert_eq!(res.body["items"].as_array().unwrap().len(), 1);
}
