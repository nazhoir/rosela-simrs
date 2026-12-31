// SPDX-License-Identifier: AGPL-3.0-or-later
//! Extra charges and discounts, deposits, guarantors, what stays owed, bills
//! to guarantors and cashier shifts, with their journals. All patient data
//! here is made up.
#![allow(clippy::unwrap_used)]

mod common;

use common::*;
use http::StatusCode;
use serde_json::{Value, json};
use sqlx::PgPool;

/// A finished visit of a new patient at 100.000. Returns the visit, the
/// patient and the number of the invoice prepared for it.
async fn finished_visit(
    admin: &mut Client,
    doctor: &mut Client,
    f: &str,
    place: (&str, &str),
    nik: &str,
    name: &str,
) -> (String, String) {
    let res = admin
        .post(
            &format!("/api/v1/facilities/{f}/patients"),
            patient_body(nik, name),
        )
        .await;
    let patient = id(&res);
    let res = admin
        .post(
            &format!("/api/v1/facilities/{f}/visits"),
            json!({ "patient_id": patient, "unit_id": place.0, "schedule_id": place.1 }),
        )
        .await;
    let visit = id(&res);
    let v = |path: &str| format!("/api/v1/facilities/{f}/visits/{visit}/{path}");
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
            Some(json!({ "subjective": "Batuk" })),
            true,
        )
        .await;
    let res = doctor
        .post(&v("note/sign"), json!({ "finish": true }))
        .await;
    assert_eq!(res.body["status"], "finished", "{}", res.body);
    (visit, patient)
}

/// The balance of an account on the trial balance, debit less credit.
fn net(trial: &Value, code: &str) -> f64 {
    let num = |v: &Value| v.as_str().unwrap().parse::<f64>().unwrap();
    trial["rows"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["code"] == code)
        .map_or(0.0, |r| num(&r["debit"]) - num(&r["credit"]))
}

#[sqlx::test(migrator = "rosela_db::MIGRATOR")]
async fn deposits_discounts_and_what_stays_owed(pool: PgPool) {
    let (_app, router) = app(pool.clone()).await;
    let mut admin = Client::new(router);
    let f = setup_and_login(&mut admin).await;
    seed_codes(&pool).await;
    let (unit, _, schedule) = clinic(&mut admin, &pool, &f, 10).await;
    let mut doctor = user_with_role(&mut admin, &f, "dokter", "doctor").await;
    let mut cashier = user_with_role(&mut admin, &f, "kasir", "cashier").await;
    let mut accountant = user_with_role(&mut admin, &f, "akuntan", "accountant").await;
    let base = format!("/api/v1/facilities/{f}");
    let reg = tariff(&mut admin, &f, "DAFTAR", "Pendaftaran", "100000").await;
    admin
        .send(
            "PUT",
            &format!("{base}/billing/unit-tariffs/{unit}"),
            Some(json!({ "registration_tariff_id": reg })),
            true,
        )
        .await;
    let place = (unit.as_str(), schedule.as_str());

    // The cashier starts a shift with cash in the drawer.
    let res = cashier
        .post(
            &format!("{base}/cashier-shifts/open"),
            json!({ "opening_cash": "50000" }),
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    let res = cashier
        .post(
            &format!("{base}/cashier-shifts/open"),
            json!({ "opening_cash": "50000" }),
        )
        .await;
    assert_eq!(res.body["error"]["code"], "billing.shift_open");

    let (visit, patient) = finished_visit(
        &mut admin,
        &mut doctor,
        &f,
        place,
        "3301010101010003",
        "Rina Contoh",
    )
    .await;

    // A deposit goes up and down but never below zero.
    let deposit = format!("{base}/patients/{patient}/deposit");
    let res = cashier
        .post(&deposit, json!({ "amount": "80000", "method": "cash" }))
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    assert_eq!(res.body["balance"], "80000.00");
    let res = cashier
        .post(
            &deposit,
            json!({ "amount": "90000", "method": "cash", "refund": true }),
        )
        .await;
    assert_eq!(res.body["error"]["code"], "billing.deposit_too_small");
    let res = cashier
        .post(
            &deposit,
            json!({ "amount": "20000", "method": "cash", "refund": true }),
        )
        .await;
    assert_eq!(res.body["balance"], "60000.00");
    let res = cashier
        .post(&deposit, json!({ "amount": "10000", "method": "transfer" }))
        .await;
    assert_eq!(res.body["error"]["code"], "common.required");
    // No rules yet: the journals of the deposit wait.
    let res = accountant.get(&format!("{base}/finance/status")).await;
    assert_eq!(res.body["pending"].as_array().unwrap().len(), 2);
    admin
        .post(&format!("{base}/finance/accounts/basic"), json!({}))
        .await;
    let res = accountant
        .post(&format!("{base}/finance/catch-up"), json!({}))
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    assert!(res.body["pending"].as_array().unwrap().is_empty());

    // Extra charges and discounts need their own right and change the total.
    let adjustments = format!("{base}/visits/{visit}/adjustments");
    let extra = json!({ "kind": "extra", "description": "Sewa kursi roda", "amount": "15000" });
    let res = cashier.post(&adjustments, extra.clone()).await;
    assert_eq!(res.status, StatusCode::FORBIDDEN);
    accountant.post(&adjustments, extra).await;
    let res = accountant
        .post(
            &adjustments,
            json!({ "kind": "discount", "description": "Karyawan", "amount": "5000" }),
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    let res = accountant
        .post(
            &adjustments,
            json!({ "kind": "discount", "description": "Salah", "amount": "900000" }),
        )
        .await;
    let wrong = res.body["items"][2]["id"].as_str().unwrap().to_owned();
    let invoice = format!("{base}/visits/{visit}/invoice");
    let res = cashier.post(&invoice, json!({})).await;
    // A discount never takes the total below zero.
    assert_eq!(res.body["total"], "0", "{}", res.body);
    accountant
        .send("DELETE", &format!("{adjustments}/{wrong}"), None, true)
        .await;
    let res = cashier.post(&invoice, json!({})).await;
    assert_eq!(res.body["total"], "110000.00", "{}", res.body);
    assert_eq!(res.body["lines"][2]["amount"], "-5000.00");
    let inv = id(&res);

    // 60.000 from the deposit, 30.000 stays owed by the office, 20.000 cash.
    let res = admin
        .post(
            &format!("{base}/guarantors"),
            json!({ "kind": "company", "code": "MAJU", "name": "PT Maju Contoh",
                    "payment_days": 14, "is_active": true }),
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.body);
    let office = id(&res);
    let pay = format!("{base}/invoices/{inv}/pay");
    let parts = |deposit: &str| {
        json!({ "method": "cash", "expected_total": "110000.00", "tendered": "20000",
                "deposit_amount": deposit,
                "receivable": { "guarantor_id": office, "amount": "30000" } })
    };
    let res = cashier.post(&pay, parts("90000")).await;
    assert_eq!(res.body["error"]["code"], "billing.parts_exceed_total");
    let res = cashier.post(&pay, parts("70000")).await;
    assert_eq!(res.body["error"]["code"], "billing.deposit_too_small");
    let res = cashier.post(&pay, parts("60000")).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    assert_eq!(res.body["status"], "paid");
    assert_eq!(res.body["payment"]["deposit_amount"], "60000.00");
    assert_eq!(res.body["payment"]["receivable_amount"], "30000.00");
    let res = cashier.get(&deposit).await;
    assert_eq!(res.body["balance"], "0");
    assert_eq!(res.body["entries"][0]["kind"], "applied");
    let res = accountant
        .post(
            &adjustments,
            json!({ "kind": "extra", "description": "Terlambat", "amount": "1000" }),
        )
        .await;
    assert_eq!(res.body["error"]["code"], "billing.invoice_paid");

    // A second patient owes everything, then the invoice is voided.
    let (visit2, patient2) = finished_visit(
        &mut admin,
        &mut doctor,
        &f,
        place,
        "3301010101010004",
        "Budi Contoh",
    )
    .await;
    let res = cashier
        .post(&format!("{base}/visits/{visit2}/invoice"), json!({}))
        .await;
    let inv2 = id(&res);
    let res = cashier
        .post(
            &format!("{base}/invoices/{inv2}/pay"),
            json!({ "method": "cash", "expected_total": "100000.00",
                    "receivable": { "amount": "100000" } }),
        )
        .await;
    assert_eq!(res.body["payment"]["method"], "receivable", "{}", res.body);
    let res = cashier
        .get(&format!("{base}/receivables?patient_id={patient2}"))
        .await;
    assert_eq!(res.body["items"][0]["debtor"], "patient");
    let owed = res.body["items"][0]["id"].as_str().unwrap().to_owned();
    admin
        .post(
            &format!("{base}/invoices/{inv2}/void"),
            json!({ "reason": "Salah pasien" }),
        )
        .await;
    let res = cashier.get(&format!("{base}/receivables/{owed}")).await;
    assert_eq!(res.body["receivable"]["status"], "void");

    // The office gets a bill, which someone else approves, and pays it.
    let res = accountant
        .get(&format!("{base}/receivables?debtor=guarantor&status=open"))
        .await;
    assert_eq!(res.body["items"].as_array().unwrap().len(), 1);
    assert_eq!(res.body["items"][0]["outstanding"], "30000.00");
    let owed = res.body["items"][0]["id"].as_str().unwrap().to_owned();
    let res = accountant
        .post(
            &format!("{base}/collections"),
            json!({ "guarantor_id": office, "receivable_ids": [owed] }),
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.body);
    let bill = format!(
        "{base}/collections/{}",
        res.body["collection"]["id"].as_str().unwrap()
    );
    let res = accountant
        .post(
            &format!("{base}/collections"),
            json!({ "guarantor_id": office, "receivable_ids": [owed] }),
        )
        .await;
    assert_eq!(res.body["error"]["code"], "billing.receivable_not_billable");
    let money = json!({ "method": "transfer", "reference": "TRX-1", "amount": "30000" });
    let res = accountant
        .post(&format!("{bill}/payments"), money.clone())
        .await;
    assert_eq!(res.body["error"]["code"], "billing.collection_not_approved");
    let res = accountant
        .post(&format!("{bill}/decision"), json!({}))
        .await;
    assert_eq!(res.status, StatusCode::FORBIDDEN);
    let res = admin.post(&format!("{bill}/decision"), json!({})).await;
    assert_eq!(res.body["collection"]["status"], "approved", "{}", res.body);
    let res = accountant.post(&format!("{bill}/payments"), money).await;
    assert_eq!(
        res.body["receivables"][0]["status"], "settled",
        "{}",
        res.body
    );
    // Once it is paid, the invoice cannot be voided any more.
    let res = admin
        .post(
            &format!("{base}/invoices/{inv}/void"),
            json!({ "reason": "Terlambat" }),
        )
        .await;
    assert_eq!(res.body["error"]["code"], "billing.receivable_paid");

    // A loan is paid back in part; writing off the rest needs approval.
    let res = accountant
        .post(
            &format!("{base}/receivables"),
            json!({ "kind": "loan", "person_name": "Sari Contoh", "description": "Pinjaman staf",
                    "amount": "40000", "method": "cash" }),
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.body);
    let loan = format!(
        "{base}/receivables/{}/payments",
        res.body["receivable"]["id"].as_str().unwrap()
    );
    let res = accountant
        .post(&loan, json!({ "amount": "50000", "method": "cash" }))
        .await;
    assert_eq!(res.body["error"]["code"], "billing.more_than_owed");
    let res = accountant
        .post(&loan, json!({ "amount": "0", "difference": "10000" }))
        .await;
    assert_eq!(res.status, StatusCode::FORBIDDEN);
    accountant
        .post(&loan, json!({ "amount": "30000", "method": "cash" }))
        .await;
    let res = admin
        .post(&loan, json!({ "amount": "0", "difference": "10000" }))
        .await;
    assert_eq!(res.body["receivable"]["status"], "settled", "{}", res.body);

    // The drawer: 50.000 + 80.000 - 20.000 + 20.000 cash.
    let res = cashier.get(&format!("{base}/cashier-shifts/current")).await;
    assert_eq!(
        res.body["shift"]["expected_cash"], "130000.00",
        "{}",
        res.body
    );
    let res = cashier
        .post(
            &format!("{base}/cashier-shifts/close"),
            json!({ "counted_cash": "129000", "note": "Kurang seribu" }),
        )
        .await;
    assert_eq!(res.body["counted_cash"], "129000", "{}", res.body);
    let res = admin.get(&format!("{base}/cashier-shifts")).await;
    assert_eq!(res.body["items"][0]["expected_cash"], "130000.00");
    let res = accountant.get(&format!("{base}/billing/day")).await;
    assert_eq!(res.body["received"][0]["method"], "cash");
    // The loan went out of the books, not through a counter's invoice.
    assert_eq!(res.body["received"][0]["amount"], "110000.00");

    // Journals: paid and voided invoices are caught up, and all balances.
    accountant
        .post(&format!("{base}/finance/catch-up"), json!({}))
        .await;
    let res = accountant
        .get(&format!("{base}/finance/reports/trial-balance"))
        .await;
    let trial = &res.body;
    assert_eq!(trial["debit_total"], trial["credit_total"], "{trial}");
    // Cash: 80.000 - 20.000 + 20.000 - 40.000 + 30.000.
    assert_eq!(net(trial, "1.1.01"), 70_000.0, "{trial}");
    assert_eq!(net(trial, "1.1.02"), 30_000.0);
    assert_eq!(net(trial, "2.1.03"), 0.0);
    assert_eq!(net(trial, "1.1.06"), 0.0);
    assert_eq!(net(trial, "1.1.07"), 0.0);
    // Discount 5.000 and the 10.000 written off.
    assert_eq!(net(trial, "4.9.01"), 15_000.0);
    assert_eq!(net(trial, "4.1.08"), -15_000.0);
}
