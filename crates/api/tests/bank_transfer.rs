// SPDX-License-Identifier: AGPL-3.0-or-later
//! Payments to suppliers through a mock SNAP bank: the account and its
//! holder, a request, its approval by a second person, the bank's answer,
//! and an answer that never came. All data here is made up.
#![allow(clippy::unwrap_used)]

mod common;

use axum::extract::State;
use axum::response::{IntoResponse, Response};
use axum::routing::post;
use axum::{Json, Router};
use common::*;
use http::{StatusCode, Uri};
use serde_json::{Value, json};
use sqlx::PgPool;
use std::sync::{Arc, Mutex};

/// A throwaway RSA key, made once per test run.
fn key() -> String {
    use rsa::pkcs8::EncodePrivateKey;
    rsa::RsaPrivateKey::new(&mut rsa::rand_core::OsRng, 2048)
        .unwrap()
        .to_pkcs8_pem(rsa::pkcs8::LineEnding::LF)
        .unwrap()
        .to_string()
}

#[derive(Default)]
struct Bank {
    /// Path and body of each request but those for a token.
    calls: Vec<(String, Value)>,
    /// What the next transfer is answered with; none for success.
    next: Option<(u16, &'static str)>,
    /// `latestTransactionStatus` of the inquiry.
    state: &'static str,
}
type Shared = Arc<Mutex<Bank>>;

async fn bank(State(b): State<Shared>, uri: Uri, Json(body): Json<Value>) -> Response {
    let mut b = b.lock().unwrap();
    let path = uri.path().trim_start_matches("/snap/v1.0/").to_owned();
    if path != "access-token/b2b" {
        b.calls.push((path.clone(), body));
    }
    let answer = match path.as_str() {
        "access-token/b2b" => {
            json!({ "responseCode": "2007300", "accessToken": "token-contoh", "expiresIn": "900" })
        }
        "account-inquiry-external" => {
            json!({ "responseCode": "2001600", "beneficiaryAccountName": "TOKO CONTOH" })
        }
        "transfer-interbank" => match b.next.take() {
            Some((status, code)) => {
                return (
                    StatusCode::from_u16(status).unwrap(),
                    Json(json!({ "responseCode": code, "responseMessage": "Insufficient Funds" })),
                )
                    .into_response();
            }
            None => json!({ "responseCode": "2001800", "referenceNo": "BNK-001" }),
        },
        "transfer/status" => json!({ "responseCode": "2003600",
            "latestTransactionStatus": b.state, "originalReferenceNo": "BNK-002" }),
        other => panic!("unexpected request {other}"),
    };
    Json(answer).into_response()
}

fn code(res: &Res) -> &str {
    res.body["error"]["code"].as_str().unwrap_or_default()
}

#[sqlx::test(migrator = "rosela_db::MIGRATOR")]
async fn a_debt_is_paid_through_the_bank_by_two_people(pool: PgPool) {
    let (app, router) = app(pool.clone()).await;
    let mut admin = Client::new(router);
    let f = setup_and_login(&mut admin).await;
    let base = format!("/api/v1/facilities/{f}");
    let mut accountant = user_with_role(&mut admin, &f, "akuntan", "accountant").await;
    let shared: Shared = Arc::default();
    let url = serve(
        Router::new()
            .fallback(post(bank))
            .with_state(shared.clone()),
    )
    .await;
    admin
        .post(&format!("{base}/finance/accounts/basic"), json!({}))
        .await;
    let accounts = accountant.get(&format!("{base}/finance/accounts")).await;
    let expense = accounts.body["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|a| a["kind"] == "expense" && a["is_active"] == true)
        .unwrap()["id"]
        .clone();
    let creditor = post_ok(
        &mut accountant,
        &format!("{base}/creditors"),
        json!({ "code": "KR-1", "name": "Toko Contoh", "is_active": true }),
    )
    .await["id"]
        .clone();
    let mut debts = Vec::new();
    for amount in ["500000", "250000", "100000"] {
        let res = accountant
            .post(
                &format!("{base}/payables"),
                json!({ "kind": "expense", "creditor_id": creditor, "account_id": expense,
                        "description": "Jasa kebersihan", "amount": amount }),
            )
            .await;
        assert!(res.status.is_success(), "{}", res.body);
        debts.push(
            res.body["payable"]["id"]
                .as_str()
                .or(res.body["id"].as_str())
                .unwrap()
                .to_owned(),
        );
    }

    // The bank and the account of the creditor.
    let transfers = format!("{base}/bank-transfers");
    let ask = |payable: &str, amount: &str, service: &str| {
        json!({ "service": service, "purpose": "purchase", "remark": "Jasa Des",
                "lines": [{ "payable_id": payable, "amount": amount }] })
    };
    let res = accountant
        .post(&transfers, ask(&debts[0], "500000", "online"))
        .await;
    assert_eq!(code(&res), "payments.not_configured");
    let gateway = format!("{base}/payments/gateway");
    let mut settings = json!({ "enabled": true, "bank_name": "Bank Contoh", "base_url": url,
        "client_key": "rs-contoh", "client_secret": "rahasia-contoh", "private_key": key(),
        "notify_secret": "notifikasi-contoh", "channel_id": "95221", "partner_service_id": "12345",
        "account_no": "1234567890", "va_enabled": true, "qris_enabled": false, "valid_minutes": 60 });
    let res = admin
        .send("PUT", &gateway, Some(settings.clone()), true)
        .await;
    assert_eq!(res.body["transfer_enabled"], false, "{}", res.body);
    let res = accountant
        .post(&transfers, ask(&debts[0], "500000", "online"))
        .await;
    assert_eq!(code(&res), "finance.transfer_off");
    settings["transfer_enabled"] = json!(true);
    admin.send("PUT", &gateway, Some(settings), true).await;
    let res = accountant
        .post(&transfers, ask(&debts[0], "500000", "online"))
        .await;
    assert_eq!(code(&res), "finance.payee_account_missing");
    let account = format!("{base}/payee-accounts");
    let mut payee = json!({ "creditor_id": creditor, "bank_code": "008", "bank_name": "Bank Lain",
        "account_no": "12-34", "same_bank": false, "holder_name": "Toko Contoh",
        "holder_kind": "business" });
    let res = accountant
        .send("PUT", &account, Some(payee.clone()), true)
        .await;
    assert_eq!(code(&res), "finance.account_no_invalid");
    payee["account_no"] = json!("700-100-2003");
    let res = accountant
        .send("PUT", &account, Some(payee.clone()), true)
        .await;
    assert_eq!(res.body["account_no"], "7001002003", "{}", res.body);
    let check = format!("{account}/{}/check", id(&res));
    let res = accountant.post(&check, json!({})).await;
    assert_eq!(res.body["checked_name"], "TOKO CONTOH", "{}", res.body);

    // Asked for: the debt is held until it is decided.
    let res = accountant
        .post(&transfers, ask(&debts[0], "500000", "internal"))
        .await;
    assert_eq!(code(&res), "finance.transfer_service");
    let res = accountant
        .post(&transfers, ask(&debts[0], "500001", "online"))
        .await;
    assert_eq!(code(&res), "billing.more_than_owed");
    let first = post_ok(
        &mut accountant,
        &transfers,
        ask(&debts[0], "500000", "online"),
    )
    .await;
    assert_eq!(first["status"], "requested");
    assert_eq!(first["checked_name"], "TOKO CONTOH");
    let decide = |t: &Value| format!("{transfers}/{}/decision", t["id"].as_str().unwrap());
    let payments = format!("{base}/payable-payments");
    let by_hand =
        json!({ "method": "cash", "lines": [{ "payable_id": debts[0], "amount": "1000" }] });
    let res = accountant.post(&payments, by_hand).await;
    assert_eq!(code(&res), "finance.transfer_pending");
    let res = accountant
        .post(&transfers, ask(&debts[0], "500000", "online"))
        .await;
    assert_eq!(code(&res), "finance.transfer_pending");
    let res = accountant
        .post(&decide(&first), json!({ "approve": true }))
        .await;
    assert_eq!(res.status, StatusCode::FORBIDDEN);
    assert!(
        shared
            .lock()
            .unwrap()
            .calls
            .iter()
            .all(|c| c.0 == "account-inquiry-external")
    );

    // Approved: sent once, paid and journalised.
    let res = admin
        .post(&decide(&first), json!({ "approve": true }))
        .await;
    assert_eq!(res.body["status"], "paid", "{}", res.body);
    assert_eq!(res.body["bank_reference"], "BNK-001");
    let sent = shared.lock().unwrap().calls.last().unwrap().clone();
    assert_eq!(sent.0, "transfer-interbank");
    assert_eq!(sent.1["amount"]["value"], "500000.00");
    assert_eq!(sent.1["beneficiaryAccountNo"], "7001002003");
    assert_eq!(sent.1["beneficiaryBankCode"], "008");
    assert_eq!(sent.1["sourceAccountNo"], "1234567890");
    assert_eq!(sent.1["additionalInfo"]["purposeCode"], "03");
    let res = accountant
        .get(&format!("{base}/payables/{}", debts[0]))
        .await;
    assert_eq!(res.body["payable"]["status"], "settled");
    assert_eq!(res.body["payments"][0]["reference"], "BNK-001");
    let res = admin
        .post(&decide(&first), json!({ "approve": true }))
        .await;
    assert_eq!(code(&res), "finance.transfer_decided");

    // Nobody approves their own, whatever their role.
    let own = post_ok(&mut admin, &transfers, ask(&debts[1], "250000", "online")).await;
    let res = admin.post(&decide(&own), json!({ "approve": true })).await;
    assert_eq!(code(&res), "finance.transfer_own");
    let res = admin.post(&decide(&own), json!({ "approve": false })).await;
    assert_eq!(code(&res), "common.required");
    let res = admin
        .post(
            &decide(&own),
            json!({ "approve": false, "note": "Salah pilih" }),
        )
        .await;
    assert_eq!(res.body["status"], "rejected", "{}", res.body);

    // Refused by the bank: the debt is free again.
    shared.lock().unwrap().next = Some((403, "4031814"));
    let refused = post_ok(
        &mut accountant,
        &transfers,
        ask(&debts[1], "250000", "online"),
    )
    .await;
    let res = admin
        .post(&decide(&refused), json!({ "approve": true }))
        .await;
    assert_eq!(res.body["status"], "failed", "{}", res.body);
    assert!(res.body["error"].as_str().unwrap().contains("4031814"));

    // No answer: it waits, is asked about, and is never sent again.
    shared.lock().unwrap().next = Some((504, "5041800"));
    let lost = post_ok(
        &mut accountant,
        &transfers,
        ask(&debts[1], "250000", "online"),
    )
    .await;
    let res = admin.post(&decide(&lost), json!({ "approve": true })).await;
    assert_eq!(res.body["status"], "sending", "{}", res.body);
    shared.lock().unwrap().state = "07";
    let ask_bank = format!("{transfers}/{}/check", lost["id"].as_str().unwrap());
    let res = accountant.post(&ask_bank, json!({})).await;
    assert_eq!(res.body["status"], "sending", "{}", res.body);
    let res = accountant
        .send(
            "PUT",
            &format!("{base}/payables/{}", debts[1]),
            Some(json!({ "amount": "1000", "due_on": "2030-01-01" })),
            true,
        )
        .await;
    assert_eq!(code(&res), "finance.transfer_pending");
    use rosela_app::usecase::bank_transfer::check_unsettled;
    assert_eq!(check_unsettled(&app).await.unwrap(), 0);
    sqlx::query("UPDATE finance.bank_transfer SET decided_at = now() - interval '10 minutes' WHERE status = 'sending'")
        .execute(&pool)
        .await
        .unwrap();
    shared.lock().unwrap().state = "00";
    assert_eq!(check_unsettled(&app).await.unwrap(), 1);
    let res = accountant.get(&format!("{transfers}?status=paid")).await;
    assert_eq!(res.body["items"].as_array().unwrap().len(), 2);
    assert_eq!(res.body["items"][0]["bank_reference"], "BNK-002");

    // The bank never heard of it, long after it was sent.
    shared.lock().unwrap().next = Some((500, "5001800"));
    let gone = post_ok(
        &mut accountant,
        &transfers,
        ask(&debts[2], "100000", "online"),
    )
    .await;
    admin.post(&decide(&gone), json!({ "approve": true })).await;
    sqlx::query("UPDATE finance.bank_transfer SET decided_at = now() - interval '20 minutes' WHERE status = 'sending'")
        .execute(&pool)
        .await
        .unwrap();
    shared.lock().unwrap().state = "07";
    let res = accountant
        .post(
            &format!("{transfers}/{}/check", gone["id"].as_str().unwrap()),
            json!({}),
        )
        .await;
    assert_eq!(res.body["status"], "failed", "{}", res.body);
    let asked = |b: &Bank| {
        b.calls
            .iter()
            .filter(|c| c.0 == "transfer-interbank")
            .count()
    };
    assert_eq!(asked(&shared.lock().unwrap()), 4);

    // Another account number forgets what the bank said of the old one.
    payee["account_no"] = json!("7001002004");
    let res = accountant.send("PUT", &account, Some(payee), true).await;
    assert!(res.body["checked_name"].is_null(), "{}", res.body);
}
