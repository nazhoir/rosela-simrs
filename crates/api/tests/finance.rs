// SPDX-License-Identifier: AGPL-3.0-or-later
//! Finance: an invoice paid before the chart of accounts exists waits, the
//! basic chart and catch-up journalise it, a manual journal and its
//! reversal, a voided invoice reversed, closing the books, and the reports
//! adding up. All data here is made up.
#![allow(clippy::unwrap_used)]

mod common;

use common::*;
use http::StatusCode;
use serde_json::{Value, json};
use sqlx::PgPool;

async fn paid_invoice(
    admin: &mut Client,
    doctor: &mut Client,
    cashier: &mut Client,
    f: &str,
    unit: &str,
    schedule: &str,
    nik: &str,
) -> Value {
    let res = admin
        .post(
            &format!("/api/v1/facilities/{f}/patients"),
            patient_body(nik, "Sinta Contoh"),
        )
        .await;
    let patient = res.body["id"].as_str().unwrap().to_owned();
    let res = admin
        .post(
            &format!("/api/v1/facilities/{f}/visits"),
            json!({ "patient_id": patient, "unit_id": unit, "schedule_id": schedule }),
        )
        .await;
    let visit = res.body["id"].as_str().unwrap().to_owned();
    let v = |p: &str| format!("/api/v1/facilities/{f}/visits/{visit}/{p}");
    doctor
        .post(
            &v("diagnoses"),
            json!({ "code": "J06.9", "kind": "primary" }),
        )
        .await;
    doctor
        .send(
            "PUT",
            &v("note"),
            Some(json!({ "subjective": "Demam" })),
            true,
        )
        .await;
    doctor
        .post(&v("note/sign"), json!({ "finish": true }))
        .await;
    let inv = cashier.post(&v("invoice"), json!({})).await.body;
    let res = cashier
        .post(
            &format!(
                "/api/v1/facilities/{f}/invoices/{}/pay",
                inv["id"].as_str().unwrap()
            ),
            json!({ "method": "cash", "expected_total": inv["total"], "tendered": "500000" }),
        )
        .await;
    assert_eq!(res.body["status"], "paid", "{}", res.body);
    res.body
}

fn account<'a>(accounts: &'a [Value], code: &str) -> &'a str {
    accounts.iter().find(|a| a["code"] == code).unwrap()["id"]
        .as_str()
        .unwrap()
}

#[sqlx::test(migrator = "rosela_db::MIGRATOR")]
async fn books_follow_the_cashier(pool: PgPool) {
    let (app, router) = app(pool.clone()).await;
    let mut admin = Client::new(router);
    let f = setup_and_login(&mut admin).await;
    seed_codes(&pool).await;
    let (unit, _doctor, schedule) = clinic(&mut admin, &pool, &f, 10).await;
    let mut doctor = user_with_role(&mut admin, &f, "dokter", "doctor").await;
    let mut cashier = user_with_role(&mut admin, &f, "kasir", "cashier").await;
    let mut accountant = user_with_role(&mut admin, &f, "akuntan", "accountant").await;
    let handlers = rosela_worker::outbox::Handlers::builtin();
    let reg = tariff(&mut admin, &f, "DAFTAR", "Tarif DAFTAR", "25000").await;
    admin
        .send(
            "PUT",
            &format!("/api/v1/facilities/{f}/billing/unit-tariffs/{unit}"),
            Some(json!({ "registration_tariff_id": reg })),
            true,
        )
        .await;
    let base = format!("/api/v1/facilities/{f}/finance");

    // Paid before there are accounts: it waits.
    let first = paid_invoice(
        &mut admin,
        &mut doctor,
        &mut cashier,
        &f,
        &unit,
        &schedule,
        "3301010101010081",
    )
    .await;
    rosela_worker::outbox::drain(&app, &handlers).await.unwrap();
    let res = accountant.get(&format!("{base}/status")).await;
    assert_eq!(res.body["has_accounts"], false);
    assert_eq!(
        res.body["pending"][0]["reason"], "payment.cash",
        "{}",
        res.body
    );
    let res = cashier.get(&format!("{base}/journals")).await;
    assert_eq!(res.status, StatusCode::FORBIDDEN);

    // The basic chart, once; the catch-up journalises the invoice.
    let res = accountant
        .post(&format!("{base}/accounts/basic"), json!({}))
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    let accounts = res.body["items"].as_array().unwrap().clone();
    let res = accountant
        .post(&format!("{base}/accounts/basic"), json!({}))
        .await;
    assert_eq!(res.body["error"]["code"], "finance.chart_exists");
    let res = accountant
        .post(&format!("{base}/catch-up"), json!({}))
        .await;
    assert!(
        res.body["pending"].as_array().unwrap().is_empty(),
        "{}",
        res.body
    );
    let res = accountant.get(&format!("{base}/journals")).await;
    let journals = res.body["items"].as_array().unwrap().clone();
    assert_eq!(journals.len(), 1, "{}", res.body);
    let j = &journals[0];
    assert_eq!(j["source"], "invoice");
    assert_eq!(j["source_id"], first["id"]);
    assert_eq!(j["total"], first["total"]);
    assert_eq!(j["lines"][0]["account_code"], "1.1.01");
    assert_eq!(j["lines"][0]["debit"], first["total"]);
    assert_eq!(j["lines"][1]["account_code"], "4.1.01");
    // Running it again adds nothing.
    accountant
        .post(&format!("{base}/catch-up"), json!({}))
        .await;
    let res = accountant.get(&format!("{base}/journals")).await;
    assert_eq!(res.body["items"].as_array().unwrap().len(), 1);

    // Later payments are journalised through the outbox.
    let second = paid_invoice(
        &mut admin,
        &mut doctor,
        &mut cashier,
        &f,
        &unit,
        &schedule,
        "3301010101010099",
    )
    .await;
    rosela_worker::outbox::drain(&app, &handlers).await.unwrap();
    let res = accountant.get(&format!("{base}/journals")).await;
    assert_eq!(res.body["items"].as_array().unwrap().len(), 2);

    // A manual journal: an electricity bill paid in cash.
    let today: String = sqlx::query_scalar(
        "SELECT ((now() AT TIME ZONE time_zone)::date)::text FROM core.facility LIMIT 1",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    let kas = account(&accounts, "1.1.01").to_owned();
    let listrik = account(&accounts, "5.1.03").to_owned();
    let entry = |debit: &str, credit: &str| {
        json!({ "entry_date": today, "description": "Bayar listrik Desember",
                "lines": [{ "account_id": listrik, "debit": debit },
                          { "account_id": kas, "credit": credit }] })
    };
    let res = accountant
        .post(&format!("{base}/journals"), entry("10000", "9000"))
        .await;
    assert_eq!(res.body["error"]["code"], "finance.unbalanced");
    let res = accountant
        .post(&format!("{base}/journals"), entry("10000", "10000"))
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.body);
    let manual = res.body["id"].as_str().unwrap().to_owned();
    assert!(res.body["number"].as_str().unwrap().starts_with("JU-"));
    // Rosela's own journals are not reversed by hand.
    let res = accountant
        .post(
            &format!("{base}/journals/{}/reverse", j["id"].as_str().unwrap()),
            json!({ "reason": "Salah" }),
        )
        .await;
    assert_eq!(res.body["error"]["code"], "finance.not_manual");
    let res = accountant
        .post(
            &format!("{base}/journals/{manual}/reverse"),
            json!({ "reason": "Salah nominal" }),
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    assert_eq!(res.body["source"], "reversal");
    assert_eq!(res.body["lines"][0]["credit"], "10000.00");
    let res = accountant
        .post(
            &format!("{base}/journals/{manual}/reverse"),
            json!({ "reason": "Lagi" }),
        )
        .await;
    assert_eq!(res.body["error"]["code"], "finance.already_reversed");
    accountant
        .post(&format!("{base}/journals"), entry("8000", "8000"))
        .await;

    // Voiding the second invoice reverses its journal.
    let res = admin
        .post(
            &format!(
                "/api/v1/facilities/{f}/invoices/{}/void",
                second["id"].as_str().unwrap()
            ),
            json!({ "reason": "Salah pasien" }),
        )
        .await;
    assert_eq!(res.body["status"], "void", "{}", res.body);
    rosela_worker::outbox::drain(&app, &handlers).await.unwrap();
    let res = accountant.get(&format!("{base}/journals")).await;
    let items = res.body["items"].as_array().unwrap();
    assert!(
        items.iter().any(|j| j["source"] == "invoice_void"),
        "{}",
        res.body
    );

    // Voided before its payment was posted: the void finds nothing to
    // reverse, so posting the payment reverses it at once.
    let third = paid_invoice(
        &mut admin,
        &mut doctor,
        &mut cashier,
        &f,
        &unit,
        &schedule,
        "3301010101010073",
    )
    .await;
    let third = third["id"].as_str().unwrap();
    let res = admin
        .post(
            &format!("/api/v1/facilities/{f}/invoices/{third}/void"),
            json!({ "reason": "Salah pasien" }),
        )
        .await;
    assert_eq!(res.body["status"], "void", "{}", res.body);
    for event in ["void", "paid"] {
        rosela_app::usecase::finance::post_invoice(
            &app,
            f.parse().unwrap(),
            third.parse().unwrap(),
            event,
        )
        .await
        .unwrap();
    }
    rosela_worker::outbox::drain(&app, &handlers).await.unwrap();
    let journals: Vec<String> = sqlx::query_scalar(
        "SELECT source FROM finance.journal WHERE source_id = $1::uuid ORDER BY source",
    )
    .bind(third)
    .fetch_all(&pool)
    .await
    .unwrap();
    assert_eq!(journals, ["invoice", "invoice_void"]);

    // Reports: revenue is the first invoice, expense the bill of 8000.
    let total: f64 = first["total"].as_str().unwrap().parse().unwrap();
    let res = accountant
        .get(&format!("{base}/reports/income-statement"))
        .await;
    assert_eq!(
        res.body["revenue_total"],
        format!("{total:.2}"),
        "{}",
        res.body
    );
    assert_eq!(res.body["expense_total"], "8000.00");
    assert_eq!(res.body["net"], format!("{:.2}", total - 8000.0));
    let res = accountant
        .get(&format!("{base}/reports/trial-balance"))
        .await;
    assert_eq!(
        res.body["debit_total"], res.body["credit_total"],
        "{}",
        res.body
    );
    let res = accountant
        .get(&format!("{base}/reports/balance-sheet"))
        .await;
    assert_eq!(
        res.body["assets_total"], res.body["liabilities_and_equity_total"],
        "{}",
        res.body
    );
    assert_eq!(res.body["assets_total"], format!("{:.2}", total - 8000.0));
    let res = accountant
        .get(&format!("{base}/reports/ledger?account_id={kas}"))
        .await;
    let entries = res.body["entries"].as_array().unwrap();
    assert!(entries.len() >= 5, "{}", res.body);
    assert_eq!(res.body["closing"], format!("{:.2}", total - 8000.0));

    // Closing: not today or later, never backwards, and nothing dated in it.
    let res = accountant
        .post(&format!("{base}/close"), json!({ "closed_to": today }))
        .await;
    assert_eq!(res.body["error"]["code"], "finance.close_future");
    let res = accountant
        .post(
            &format!("{base}/close"),
            json!({ "closed_to": "2026-01-31" }),
        )
        .await;
    assert_eq!(res.body["closed_to"], "2026-01-31", "{}", res.body);
    let res = accountant
        .post(
            &format!("{base}/close"),
            json!({ "closed_to": "2026-01-01" }),
        )
        .await;
    assert_eq!(res.body["error"]["code"], "finance.close_backwards");
    let mut old = entry("100", "100");
    old["entry_date"] = json!("2026-01-15");
    let res = accountant.post(&format!("{base}/journals"), old).await;
    assert_eq!(res.body["error"]["code"], "finance.period_closed");

    // Posting rules must point at the right kind of account.
    let res = accountant
        .send(
            "PUT",
            &format!("{base}/posting-rules"),
            Some(json!({ "rules": [{ "key": "payment.cash", "account_id": listrik }] })),
            true,
        )
        .await;
    assert_eq!(res.body["error"]["code"], "finance.rule_kind_mismatch");
}
