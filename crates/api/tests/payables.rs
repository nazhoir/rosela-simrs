// SPDX-License-Identifier: AGPL-3.0-or-later
//! What the facility owes: goods received, invoices handed in, payments and
//! other debts; the cash book, requests for a budget and the cash flow.
#![allow(clippy::unwrap_used)]

mod common;

use common::*;
use http::StatusCode;
use serde_json::{Value, json};
use sqlx::PgPool;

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

fn code(res: &Res) -> &str {
    res.body["error"]["code"].as_str().unwrap_or_default()
}

/// The id of an account of the basic chart.
async fn account(client: &mut Client, base: &str, code: &str) -> String {
    let res = client.get(&format!("{base}/finance/accounts")).await;
    res.body["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|a| a["code"] == code)
        .unwrap()["id"]
        .as_str()
        .unwrap()
        .to_owned()
}

/// Goods for the office bought from a supplier; returns the debt.
async fn bought(
    admin: &mut Client,
    base: &str,
    item: &str,
    supplier: &str,
    quantity: &str,
    invoice: &str,
) -> String {
    let res = admin
        .post(
            &format!("{base}/supplies/documents"),
            json!({ "domain": "general", "kind": "receipt", "supplier_id": supplier,
                    "reference_no": invoice,
                    "lines": [{ "item_id": item, "quantity": quantity, "unit_cost": "50000" }] }),
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.body);
    let res = admin
        .get(&format!("{base}/payables?supplier_id={supplier}"))
        .await;
    res.body["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["invoice_no"] == invoice)
        .unwrap()["id"]
        .as_str()
        .unwrap()
        .to_owned()
}

#[sqlx::test(migrator = "rosela_db::MIGRATOR")]
async fn goods_are_owed_checked_and_paid(pool: PgPool) {
    let (_app, router) = app(pool.clone()).await;
    let mut admin = Client::new(router);
    let f = setup_and_login(&mut admin).await;
    let base = format!("/api/v1/facilities/{f}");
    let mut accountant = user_with_role(&mut admin, &f, "akuntan", "accountant").await;
    let mut nurse = user_with_role(&mut admin, &f, "perawat", "nurse").await;
    let supplier = id(&admin
        .post(
            &format!("{base}/pharmacy/suppliers"),
            json!({ "code": "SUP-1", "name": "Toko Contoh", "payment_days": 14 }),
        )
        .await);
    let other = id(&admin
        .post(
            &format!("{base}/pharmacy/suppliers"),
            json!({ "code": "SUP-2", "name": "Toko Lain" }),
        )
        .await);
    let paper = id(&admin
        .post(
            &format!("{base}/supplies/items"),
            json!({ "domain": "general", "code": "ATK-001", "name": "Kertas", "unit": "rim",
                    "kind": "ATK", "min_stock": "0", "is_active": true }),
        )
        .await);

    // Without an account for it, the journal of a purchase waits.
    let first = bought(&mut admin, &base, &paper, &supplier, "10", "F-1").await;
    let res = accountant.get(&format!("{base}/finance/status")).await;
    assert_eq!(res.body["pending"][0]["reason"], "purchase.general");
    admin
        .post(&format!("{base}/finance/accounts/basic"), json!({}))
        .await;
    let res = accountant
        .post(&format!("{base}/finance/catch-up"), json!({}))
        .await;
    assert!(res.body["pending"].as_array().unwrap().is_empty());
    let second = bought(&mut admin, &base, &paper, &supplier, "4", "F-2").await;
    let elsewhere = bought(&mut admin, &base, &paper, &other, "1", "F-3").await;
    let res = accountant.get(&format!("{base}/payables/{first}")).await;
    let debt = &res.body["payable"];
    assert_eq!(debt["amount"], "500000.00");
    assert_eq!(debt["owed_to"], "Toko Contoh");
    assert_eq!(debt["domain"], "general");
    assert_eq!(debt["overdue"], false);
    assert!(
        nurse
            .get(&format!("{base}/payables"))
            .await
            .status
            .is_client_error()
    );

    // The invoice came with tax.
    let change =
        |amount: &str| json!({ "amount": amount, "invoice_no": "F-1", "due_on": debt["due_on"] });
    let res = accountant
        .send(
            "PUT",
            &format!("{base}/payables/{first}"),
            Some(change("555000")),
            true,
        )
        .await;
    assert_eq!(res.body["payable"]["amount"], "555000.00", "{}", res.body);

    // Handed in: it waits for its check before it can be paid.
    let hand_in = |ids: Value| json!({ "supplier_id": supplier, "payable_ids": ids, "handed_by": "Joko Contoh" });
    let lodgings = format!("{base}/invoice-lodgings");
    let res = accountant
        .post(&lodgings, hand_in(json!([first, elsewhere])))
        .await;
    assert_eq!(code(&res), "finance.invoice_not_open");
    let res = accountant
        .post(&lodgings, hand_in(json!([first, second])))
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.body);
    assert_eq!(res.body["lodging"]["amount"], "755000.00");
    let lodging = format!("{lodgings}/{}", res.body["lodging"]["id"].as_str().unwrap());
    let payments = format!("{base}/payable-payments");
    let both = |a: &str, b: &str| {
        json!({ "method": "transfer", "reference": "TRX-9", "lines": [
            { "payable_id": first, "amount": a, "deduction": "5000" },
            { "payable_id": second, "amount": b }] })
    };
    let res = accountant.post(&payments, both("550000", "100000")).await;
    assert_eq!(code(&res), "finance.invoice_not_validated");
    let decision = format!("{lodging}/decision");
    let res = accountant
        .post(&decision, json!({ "validate": true }))
        .await;
    assert_eq!(res.status, StatusCode::FORBIDDEN);
    let res = admin.post(&decision, json!({ "validate": false })).await;
    assert_eq!(code(&res), "common.required");
    let res = admin.post(&decision, json!({ "validate": true })).await;
    assert_eq!(res.body["lodging"]["status"], "validated", "{}", res.body);
    let res = accountant
        .send(
            "PUT",
            &format!("{base}/payables/{first}"),
            Some(change("1")),
            true,
        )
        .await;
    assert_eq!(code(&res), "finance.invoice_validated");

    // One transfer for both invoices, the second in part.
    let res = accountant.post(&payments, both("560000", "100000")).await;
    assert_eq!(code(&res), "billing.more_than_owed");
    let mixed = json!({ "method": "cash", "lines": [
        { "payable_id": first, "amount": "1000" }, { "payable_id": elsewhere, "amount": "1000" }] });
    let res = accountant.post(&payments, mixed).await;
    assert_eq!(code(&res), "finance.one_creditor");
    let res = accountant.post(&payments, both("550000", "100000")).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    let paid = res.body["items"].as_array().unwrap();
    assert_eq!(paid.len(), 2);
    assert_eq!(paid[0]["number"], paid[1]["number"]);
    let res = accountant
        .get(&format!("{base}/payables?status=open"))
        .await;
    let open = res.body["items"].as_array().unwrap();
    assert_eq!(open.len(), 2);
    let res = accountant.get(&format!("{base}/payables/{second}")).await;
    assert_eq!(res.body["payable"]["outstanding"], "100000.00");
    assert_eq!(res.body["payments"].as_array().unwrap().len(), 1);

    // A debt that was not paid can be cancelled.
    let void = json!({ "reason": "Barang dikembalikan" });
    let res = accountant
        .post(&format!("{base}/payables/{second}/void"), void.clone())
        .await;
    assert_eq!(code(&res), "finance.invoice_validated");
    let res = accountant
        .post(&format!("{base}/payables/{elsewhere}/void"), void)
        .await;
    assert_eq!(res.body["payable"]["status"], "void", "{}", res.body);

    let trial = accountant
        .get(&format!("{base}/finance/reports/trial-balance"))
        .await
        .body;
    assert_eq!(trial["debit_total"], trial["credit_total"]);
    assert_eq!(net(&trial, "2.1.01"), -100_000.0);
    assert_eq!(net(&trial, "5.1.05"), 755_000.0);
    assert_eq!(net(&trial, "4.9.02"), -5000.0);
    assert_eq!(net(&trial, "1.1.02"), -650_000.0);
}

#[sqlx::test(migrator = "rosela_db::MIGRATOR")]
async fn loans_the_cash_book_and_budgets(pool: PgPool) {
    let (_app, router) = app(pool.clone()).await;
    let mut admin = Client::new(router);
    let f = setup_and_login(&mut admin).await;
    let base = format!("/api/v1/facilities/{f}");
    let mut accountant = user_with_role(&mut admin, &f, "akuntan", "accountant").await;
    let mut logistics = user_with_role(&mut admin, &f, "logistik", "logistics_officer").await;
    admin
        .post(&format!("{base}/finance/accounts/basic"), json!({}))
        .await;
    let bank = account(&mut accountant, &base, "1.1.02").await;
    let power = account(&mut accountant, &base, "5.1.03").await;

    // Money borrowed comes in on a cash account.
    let lender = id(&accountant
        .post(
            &format!("{base}/creditors"),
            json!({ "code": "BANK-1", "name": "Bank Contoh" }),
        )
        .await);
    let loan = |account: &str| {
        json!({ "kind": "loan", "creditor_id": lender, "account_id": account,
                "description": "Pinjaman modal kerja", "amount": "10000000" })
    };
    let payables = format!("{base}/payables");
    let res = accountant.post(&payables, loan(&power)).await;
    assert_eq!(code(&res), "finance.not_a_cash_account");
    let res = accountant.post(&payables, loan(&bank)).await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.body);
    let debt = res.body["payable"]["id"].as_str().unwrap().to_owned();
    let res = accountant
        .post(
            &format!("{base}/payable-payments"),
            json!({ "method": "transfer", "reference": "TRX-1", "account_id": bank,
                    "lines": [{ "payable_id": debt, "amount": "1000000" }] }),
        )
        .await;
    assert_eq!(res.body["items"][0]["account_name"], "Bank", "{}", res.body);

    // The cash book: a category points to an account that holds no cash.
    let categories = format!("{base}/cash-categories");
    let category = |account: &str| {
        json!({ "kind": "expense", "code": "LISTRIK", "name": "Listrik dan air",
                "account_id": account })
    };
    let res = accountant.post(&categories, category(&bank)).await;
    assert_eq!(code(&res), "finance.account_not_allowed");
    let power = id(&accountant.post(&categories, category(&power)).await);
    let entries = format!("{base}/cash-entries");
    let expense = json!({ "category_id": power, "amount": "250000", "method": "cash",
                          "party": "PLN", "description": "Token listrik" });
    let res = accountant.post(&entries, expense.clone()).await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.body);
    assert_eq!(res.body["kind"], "expense");
    let entry = id(&res);
    accountant.post(&entries, expense).await;
    let void = format!("{entries}/{entry}/void");
    let reason = json!({ "reason": "Tercatat dua kali" });
    let res = accountant.post(&void, reason.clone()).await;
    assert_eq!(res.body["void_reason"], "Tercatat dua kali", "{}", res.body);
    let res = accountant.post(&void, reason).await;
    assert_eq!(code(&res), "finance.already_voided");

    // A budget is asked for, granted in part and paid out.
    let requests = format!("{base}/cost-requests");
    let res = logistics
        .post(
            &requests,
            json!({ "urgency": "urgent", "purpose": "Perbaikan atap gudang", "lines": [
                { "description": "Seng", "quantity": "10", "unit": "lembar", "unit_price": "90000" },
                { "description": "Tukang", "quantity": "2", "unit": "hari", "unit_price": "200000" }] }),
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.body);
    assert_eq!(res.body["request"]["amount"], "1300000.00");
    let request = format!("{requests}/{}", res.body["request"]["id"].as_str().unwrap());
    let pay = json!({ "category_id": power, "method": "transfer", "reference": "TRX-2",
                      "account_id": bank });
    let res = accountant
        .post(&format!("{request}/payment"), pay.clone())
        .await;
    assert_eq!(code(&res), "finance.request_not_approved");
    let grant = |amount: &str| json!({ "approve": true, "amount": amount });
    let res = logistics
        .post(&format!("{request}/decision"), grant("1000000"))
        .await;
    assert_eq!(res.status, StatusCode::FORBIDDEN);
    let res = admin
        .post(&format!("{request}/decision"), grant("2000000"))
        .await;
    assert_eq!(code(&res), "finance.more_than_asked");
    admin
        .post(&format!("{request}/decision"), grant("1000000"))
        .await;
    let res = accountant.post(&format!("{request}/payment"), pay).await;
    assert_eq!(res.body["request"]["status"], "paid", "{}", res.body);
    assert_eq!(res.body["request"]["approved_amount"], "1000000.00");
    let res = logistics
        .post(&format!("{request}/cancel"), json!({}))
        .await;
    assert_eq!(code(&res), "finance.already_decided");
    // Cancelling the payment makes the request wait for it again.
    let res = accountant.get(&entries).await;
    let paid = res.body["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["request_id"].is_string())
        .unwrap()["id"]
        .as_str()
        .unwrap()
        .to_owned();
    accountant
        .post(
            &format!("{entries}/{paid}/void"),
            json!({ "reason": "Salah rekening" }),
        )
        .await;
    let res = logistics.get(&request).await;
    assert_eq!(res.body["request"]["status"], "approved");
    // Someone else's request is not theirs to see.
    let mut other = user_with_role(&mut admin, &f, "logistik2", "logistics_officer").await;
    assert_eq!(other.get(&request).await.status, StatusCode::NOT_FOUND);

    // Cash flow: what came in less what went out explains the balance.
    let flow = accountant
        .get(&format!("{base}/finance/reports/cash-flow"))
        .await
        .body;
    let num = |v: &Value| v.as_str().unwrap().parse::<f64>().unwrap();
    assert_eq!(num(&flow["opening"]), 0.0);
    assert_eq!(num(&flow["closing"]), 8_750_000.0, "{flow}");
    assert_eq!(
        num(&flow["money_in"]) - num(&flow["money_out"]),
        num(&flow["closing"])
    );
    let trial = accountant
        .get(&format!("{base}/finance/reports/trial-balance"))
        .await
        .body;
    assert_eq!(trial["debit_total"], trial["credit_total"]);
    assert_eq!(net(&trial, "2.1.04"), -9_000_000.0);
    assert_eq!(net(&trial, "5.1.03"), 250_000.0);
}
