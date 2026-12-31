// SPDX-License-Identifier: AGPL-3.0-or-later
//! Bank payments against a mock SNAP bank: settings, a virtual account and
//! a dynamic QRIS for an invoice, the bank's notification confirmed by a
//! status inquiry, cancelling, and reconciliation with the account
//! statement. The RSA key is made for each run and used with the mock bank
//! only. All data here is made up.
#![allow(clippy::unwrap_used)]

mod common;

use axum::body::Bytes;
use axum::extract::{Path, State};
use axum::response::{IntoResponse, Response};
use axum::routing::post;
use axum::{Json, Router};
use base64::Engine;
use common::*;
use http::{HeaderMap, StatusCode, Uri};
use ring::signature::{RSA_PKCS1_2048_8192_SHA256, RsaKeyPair, UnparsedPublicKey};
use rosela_payments_snap as snap;
use serde_json::{Value, json};
use sqlx::PgPool;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

/// A throwaway RSA key, made once per test run.
fn key() -> &'static str {
    use rsa::pkcs8::EncodePrivateKey;
    static KEY: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    KEY.get_or_init(|| {
        rsa::RsaPrivateKey::new(&mut rsa::rand_core::OsRng, 2048)
            .unwrap()
            .to_pkcs8_pem(rsa::pkcs8::LineEnding::LF)
            .unwrap()
            .to_string()
    })
}
const CLIENT_KEY: &str = "rs-contoh-client";
const CLIENT_SECRET: &str = "rahasia-klien-contoh";
const NOTIFY_SECRET: &str = "rahasia-notifikasi-contoh";
const TOKEN: &str = "token-contoh";

#[derive(Default)]
struct Bank {
    /// Reference → (method, amount, paid, number shown in the statement).
    payments: HashMap<String, (String, String, bool, String)>,
    calls: Vec<String>,
}

type Shared = Arc<Mutex<Bank>>;

fn public_key() -> Vec<u8> {
    let der = snap::pem_to_der(key()).unwrap();
    RsaKeyPair::from_pkcs8(&der)
        .unwrap()
        .public()
        .as_ref()
        .to_vec()
}

fn answer(code: &str, extra: Value) -> Response {
    let mut v = json!({ "responseCode": code, "responseMessage": "Successful" });
    if let (Some(o), Some(e)) = (v.as_object_mut(), extra.as_object()) {
        o.extend(e.clone());
    }
    Json(v).into_response()
}

async fn token(headers: HeaderMap) -> Response {
    let ts = headers["X-TIMESTAMP"].to_str().unwrap();
    let sig = base64::engine::general_purpose::STANDARD
        .decode(headers["X-SIGNATURE"].to_str().unwrap())
        .unwrap();
    let ok = headers["X-CLIENT-KEY"] == CLIENT_KEY
        && UnparsedPublicKey::new(&RSA_PKCS1_2048_8192_SHA256, public_key())
            .verify(format!("{CLIENT_KEY}|{ts}").as_bytes(), &sig)
            .is_ok();
    if !ok {
        return (
            StatusCode::UNAUTHORIZED,
            Json(json!({ "responseCode": "4017300" })),
        )
            .into_response();
    }
    answer(
        "2007300",
        json!({ "accessToken": TOKEN, "tokenType": "Bearer", "expiresIn": "900" }),
    )
}

async fn transaction(
    State(bank): State<Shared>,
    uri: Uri,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let text = String::from_utf8(body.to_vec()).unwrap();
    let ts = headers["X-TIMESTAMP"].to_str().unwrap();
    let expected = snap::transaction_signature(CLIENT_SECRET, "POST", uri.path(), TOKEN, &text, ts);
    if headers["Authorization"] != format!("Bearer {TOKEN}").as_str()
        || headers["X-SIGNATURE"] != expected.as_str()
        || headers["X-PARTNER-ID"] != CLIENT_KEY
    {
        return (
            StatusCode::UNAUTHORIZED,
            Json(json!({ "responseCode": "4010001" })),
        )
            .into_response();
    }
    let b: Value = serde_json::from_str(&text).unwrap();
    let mut bank = bank.lock().unwrap();
    bank.calls.push(uri.path().to_owned());
    match uri.path() {
        "/snap/v1.0/transfer-va/create-va" => {
            let reference = b["trxId"].as_str().unwrap().to_owned();
            let va = b["virtualAccountNo"].as_str().unwrap().to_owned();
            bank.payments.insert(
                reference,
                (
                    "va".into(),
                    b["totalAmount"]["value"].as_str().unwrap().into(),
                    false,
                    va.trim().into(),
                ),
            );
            answer(
                "2002700",
                json!({ "virtualAccountData": { "virtualAccountNo": va, "trxId": b["trxId"] } }),
            )
        }
        "/snap/v1.0/transfer-va/status" => {
            let paid = bank
                .payments
                .get(b["customerNo"].as_str().unwrap())
                .is_some_and(|p| p.2);
            answer(
                "2002600",
                json!({ "virtualAccountData": { "paymentFlagStatus": if paid { "00" } else { "01" } } }),
            )
        }
        "/snap/v1.0/qr/qr-mpm-generate" => {
            let reference = b["partnerReferenceNo"].as_str().unwrap().to_owned();
            if b["amount"]["value"].as_str().unwrap() == "0.00" {
                return answer("4004700", json!({}));
            }
            bank.payments.insert(
                reference.clone(),
                (
                    "qris".into(),
                    b["amount"]["value"].as_str().unwrap().into(),
                    false,
                    reference.clone(),
                ),
            );
            answer(
                "2004700",
                json!({ "referenceNo": format!("QR{reference}"), "partnerReferenceNo": reference,
                        "qrContent": format!("00020101021226CONTOH{reference}6304ABCD") }),
            )
        }
        "/snap/v1.0/qr/qr-mpm-query" => {
            let paid = bank
                .payments
                .get(b["originalPartnerReferenceNo"].as_str().unwrap())
                .is_some_and(|p| p.2);
            answer(
                "2005100",
                json!({ "latestTransactionStatus": if paid { "00" } else { "03" } }),
            )
        }
        "/snap/v1.0/bank-statement" => {
            let mut lines: Vec<Value> = bank
                .payments
                .iter()
                .filter(|(_, p)| p.2)
                .map(|(reference, p)| {
                    json!({ "referenceNo": format!("BNK{reference}"),
                            "amount": { "value": p.1, "currency": "IDR" },
                            "transactionDate": b["fromDateTime"].as_str().unwrap().replace("00:00:00", "10:30:00"),
                            "remark": if p.0 == "va" { format!("TRF VA {}", p.3) } else { format!("QRIS {}", p.3) },
                            "type": "Credit" })
                })
                .collect();
            // Money from elsewhere and a bank fee.
            lines.push(json!({ "referenceNo": "BNK-LAIN", "amount": { "value": "75000.00" },
                               "transactionDate": b["fromDateTime"].as_str().unwrap().replace("00:00:00", "11:00:00"),
                               "remark": "SETORAN TUNAI", "type": "Credit" }));
            lines.push(json!({ "referenceNo": "BNK-FEE", "amount": { "value": "6500.00" },
                               "transactionDate": b["fromDateTime"].as_str().unwrap().replace("00:00:00", "23:00:00"),
                               "remark": "BIAYA ADMIN", "type": "Debit" }));
            answer("2001400", json!({ "detailData": lines }))
        }
        _ => (
            StatusCode::NOT_FOUND,
            Json(json!({ "responseCode": "4040000" })),
        )
            .into_response(),
    }
}

async fn pay(State(bank): State<Shared>, Path(reference): Path<String>) -> StatusCode {
    match bank.lock().unwrap().payments.get_mut(&reference) {
        Some(p) => {
            p.2 = true;
            StatusCode::OK
        }
        None => StatusCode::NOT_FOUND,
    }
}

async fn mock_bank() -> (String, Shared) {
    let bank: Shared = Arc::default();
    let app = Router::new()
        .route("/snap/v1.0/access-token/b2b", post(token))
        .route("/mock/pay/{reference}", post(pay))
        .fallback(post(transaction))
        .with_state(bank.clone());
    let addr = serve(app).await;
    (addr, bank)
}

/// A finished visit with an invoice prepared; returns the invoice.
async fn invoice(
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
            patient_body(nik, "Wati Contoh"),
        )
        .await;
    let patient = res.body["id"].as_str().unwrap().to_owned();
    let res = admin
        .post(
            &format!("/api/v1/facilities/{f}/visits"),
            json!({ "patient_id": patient, "unit_id": unit, "schedule_id": schedule }),
        )
        .await;
    assert!(res.status.is_success(), "{}", res.body);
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
            Some(json!({ "subjective": "Batuk" })),
            true,
        )
        .await;
    let res = doctor
        .post(&v("note/sign"), json!({ "finish": true }))
        .await;
    assert_eq!(res.body["status"], "finished", "{}", res.body);
    let res = cashier.post(&v("invoice"), json!({})).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    res.body
}

#[sqlx::test(migrator = "rosela_db::MIGRATOR")]
async fn virtual_account_qris_and_reconciliation(pool: PgPool) {
    let (app, router) = app(pool.clone()).await;
    let mut admin = Client::new(router.clone());
    let f = setup_and_login(&mut admin).await;
    seed_codes(&pool).await;
    let (unit, _doctor, schedule) = clinic(&mut admin, &pool, &f, 10).await;
    let mut doctor = user_with_role(&mut admin, &f, "dokter", "doctor").await;
    let mut cashier = user_with_role(&mut admin, &f, "kasir", "cashier").await;
    let (url, bank) = mock_bank().await;
    let handlers = rosela_worker::outbox::Handlers::builtin();

    let reg = tariff(&mut admin, &f, "DAFTAR", "Tarif DAFTAR", "25000").await;
    let kons = tariff(&mut admin, &f, "KONSUL", "Tarif KONSUL", "50000").await;
    let res = admin
        .send(
            "PUT",
            &format!("/api/v1/facilities/{f}/billing/unit-tariffs/{unit}"),
            Some(json!({ "registration_tariff_id": reg, "consultation_tariff_id": kons })),
            true,
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);

    let first = invoice(
        &mut admin,
        &mut doctor,
        &mut cashier,
        &f,
        &unit,
        &schedule,
        "3301010101010057",
    )
    .await;
    let inv = first["id"].as_str().unwrap().to_owned();
    let total = first["total"].as_str().unwrap().to_owned();
    let issue = |inv: &str| format!("/api/v1/facilities/{f}/invoices/{inv}/bank-payments");

    // Not set up yet.
    let res = cashier
        .post(
            &issue(&inv),
            json!({ "method": "virtual_account", "expected_total": total }),
        )
        .await;
    assert_eq!(res.body["error"]["code"], "payments.not_configured");

    // Settings: the cashier may not; the key must be an RSA key.
    let gateway = format!("/api/v1/facilities/{f}/payments/gateway");
    let mut settings = json!({ "enabled": true, "bank_name": "Bank Contoh", "base_url": url,
        "client_key": CLIENT_KEY, "client_secret": CLIENT_SECRET, "private_key": "bukan kunci",
        "notify_secret": NOTIFY_SECRET, "channel_id": "95221", "partner_service_id": "12345",
        "merchant_id": "M-CONTOH-1", "account_no": "1234567890", "va_enabled": true,
        "qris_enabled": true, "valid_minutes": 60 });
    let res = cashier
        .send("PUT", &gateway, Some(settings.clone()), true)
        .await;
    assert_eq!(res.status, StatusCode::FORBIDDEN);
    let res = admin
        .send("PUT", &gateway, Some(settings.clone()), true)
        .await;
    assert_eq!(res.body["error"]["code"], "payments.private_key_invalid");
    settings["private_key"] = json!(key());
    let res = admin
        .send("PUT", &gateway, Some(settings.clone()), true)
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    assert_eq!(res.body["has_private_key"], true);
    assert!(res.body.get("client_secret").is_none());
    let notify = res.body["notify_path"].as_str().unwrap().to_owned();
    // Secrets left out are kept.
    settings["client_secret"] = Value::Null;
    settings["private_key"] = Value::Null;
    settings["notify_secret"] = Value::Null;
    let res = admin.send("PUT", &gateway, Some(settings), true).await;
    assert_eq!(res.body["has_client_secret"], true, "{}", res.body);

    // A virtual account for the invoice.
    let res = cashier
        .post(
            &issue(&inv),
            json!({ "method": "virtual_account", "expected_total": "1.00" }),
        )
        .await;
    assert_eq!(res.body["error"]["code"], "billing.total_changed");
    let res = cashier
        .post(
            &issue(&inv),
            json!({ "method": "virtual_account", "expected_total": total }),
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.body);
    let va = res.body.clone();
    assert_eq!(va["status"], "pending");
    let number = va["virtual_account_no"].as_str().unwrap().to_owned();
    assert!(number.starts_with("12345"), "{number}");
    let reference = va["reference"].as_str().unwrap().to_owned();
    let res = cashier
        .post(
            &issue(&inv),
            json!({ "method": "qris", "expected_total": total }),
        )
        .await;
    assert_eq!(res.body["error"]["code"], "payments.request_pending");

    // A check before the payment changes nothing.
    let bp = |id: &str, p: &str| format!("/api/v1/facilities/{f}/bank-payments/{id}{p}");
    let va_id = va["id"].as_str().unwrap().to_owned();
    let res = cashier.post(&bp(&va_id, "/check"), json!({})).await;
    assert_eq!(res.body["status"], "pending", "{}", res.body);

    // The patient pays; a forged notification is refused, a signed one
    // queues a status inquiry that settles the invoice.
    let mut bank_client = Client::new(router.clone());
    reqwest::Client::new()
        .post(format!("{url}/mock/pay/{reference}"))
        .send()
        .await
        .unwrap();
    let body = json!({ "partnerServiceId": "   12345", "customerNo": reference,
                       "virtualAccountNo": format!("   {number}"), "trxId": reference,
                       "paidAmount": { "value": total, "currency": "IDR" } })
    .to_string();
    let ts = "2026-12-24T10:30:00+07:00";
    let res = bank_client
        .send_with(
            "POST",
            &notify,
            Some(serde_json::from_str(&body).unwrap()),
            false,
            &[("X-TIMESTAMP", ts), ("X-SIGNATURE", "palsu")],
        )
        .await;
    assert_eq!(res.status, StatusCode::UNAUTHORIZED, "{}", res.body);
    let sent = serde_json::to_string(&serde_json::from_str::<Value>(&body).unwrap()).unwrap();
    let sig = snap::notification_signature(NOTIFY_SECRET, "POST", &notify, &sent, ts);
    let res = bank_client
        .send_with(
            "POST",
            &notify,
            Some(serde_json::from_str(&body).unwrap()),
            false,
            &[("X-TIMESTAMP", ts), ("X-SIGNATURE", &sig)],
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    assert_eq!(res.body["responseCode"], "2002500");
    rosela_worker::outbox::drain(&app, &handlers).await.unwrap();
    let res = cashier.get(&bp(&va_id, "")).await;
    assert_eq!(res.body["status"], "paid", "{}", res.body);
    assert_eq!(res.body["mismatch"], false);
    let res = cashier
        .get(&format!("/api/v1/facilities/{f}/invoices/{inv}"))
        .await;
    assert_eq!(res.body["status"], "paid", "{}", res.body);
    assert_eq!(res.body["payment"]["method"], "virtual_account");
    assert_eq!(res.body["payment"]["bank_reference"], number.as_str());

    // A dynamic QRIS for a second invoice, cancelled before payment, then a
    // new one that is paid and checked by the cashier.
    let second = invoice(
        &mut admin,
        &mut doctor,
        &mut cashier,
        &f,
        &unit,
        &schedule,
        "3301010101010065",
    )
    .await;
    let inv2 = second["id"].as_str().unwrap().to_owned();
    let res = cashier
        .post(
            &issue(&inv2),
            json!({ "method": "qris", "expected_total": total }),
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.body);
    assert!(
        res.body["qr_content"]
            .as_str()
            .unwrap()
            .starts_with("000201")
    );
    let qr1 = res.body["id"].as_str().unwrap().to_owned();
    let res = cashier.post(&bp(&qr1, "/cancel"), json!({})).await;
    assert_eq!(res.body["status"], "cancelled", "{}", res.body);
    let res = cashier
        .post(
            &issue(&inv2),
            json!({ "method": "qris", "expected_total": total }),
        )
        .await;
    let qr2 = res.body["id"].as_str().unwrap().to_owned();
    let qr_ref = res.body["reference"].as_str().unwrap().to_owned();
    reqwest::Client::new()
        .post(format!("{url}/mock/pay/{qr_ref}"))
        .send()
        .await
        .unwrap();
    let res = cashier.post(&bp(&qr2, "/check"), json!({})).await;
    assert_eq!(res.body["status"], "paid", "{}", res.body);
    let res = cashier
        .get(&format!(
            "/api/v1/facilities/{f}/bank-payments?invoice_id={inv2}"
        ))
        .await;
    assert_eq!(res.body["items"].as_array().unwrap().len(), 2);
    // A manual payment of a bank method is refused.
    let third = invoice(
        &mut admin,
        &mut doctor,
        &mut cashier,
        &f,
        &unit,
        &schedule,
        "3301010101010073",
    )
    .await;
    let res = cashier
        .post(
            &format!(
                "/api/v1/facilities/{f}/invoices/{}/pay",
                third["id"].as_str().unwrap()
            ),
            json!({ "method": "qris", "expected_total": total }),
        )
        .await;
    assert_eq!(
        res.body["error"]["code"], "billing.method_bank_only",
        "{}",
        res.body
    );

    // Reconciliation: the statement's two payments match, the cash deposit
    // stays unmatched, the fee is money out.
    let today: String = sqlx::query_scalar(
        "SELECT ((now() AT TIME ZONE time_zone)::date)::text FROM core.facility LIMIT 1",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    let rec = format!("/api/v1/facilities/{f}/payments");
    let res = cashier
        .post(&format!("{rec}/statement"), json!({ "date": today }))
        .await;
    assert_eq!(res.status, StatusCode::FORBIDDEN);
    let res = admin
        .post(&format!("{rec}/statement"), json!({ "date": today }))
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    let lines = res.body["lines"].as_array().unwrap().clone();
    assert_eq!(lines.len(), 4, "{}", res.body);
    assert_eq!(
        lines.iter().filter(|l| !l["request_id"].is_null()).count(),
        2,
        "{}",
        res.body
    );
    assert!(
        res.body["unmatched_payments"]
            .as_array()
            .unwrap()
            .is_empty()
    );
    // Reading the statement again adds nothing.
    let res = admin
        .post(&format!("{rec}/statement"), json!({ "date": today }))
        .await;
    assert_eq!(res.body["lines"].as_array().unwrap().len(), 4);
    // Undo a match by hand and redo it.
    let matched = lines.iter().find(|l| !l["request_id"].is_null()).unwrap();
    let line = matched["id"].as_str().unwrap();
    let res = admin
        .send(
            "PUT",
            &format!("{rec}/statement/{line}/match"),
            Some(json!({ "request_id": null })),
            true,
        )
        .await;
    assert_eq!(
        res.body["unmatched_payments"].as_array().unwrap().len(),
        1,
        "{}",
        res.body
    );
    let res = admin
        .send(
            "PUT",
            &format!("{rec}/statement/{line}/match"),
            Some(json!({ "request_id": matched["request_id"] })),
            true,
        )
        .await;
    assert!(
        res.body["unmatched_payments"]
            .as_array()
            .unwrap()
            .is_empty()
    );
    let paid: f64 = total.parse().unwrap();
    assert_eq!(
        res.body["money_in"],
        format!("{:.2}", 75_000.0 + 2.0 * paid),
        "{}",
        res.body
    );
    assert!(
        bank.lock()
            .unwrap()
            .calls
            .iter()
            .any(|c| c.ends_with("/status"))
    );

    // Three requests whose notification never came: one the patient paid,
    // one the patient paid after the cashier cancelled it, and one nobody
    // paid. The hourly check asks the bank when their time is up.
    let inv3 = third["id"].as_str().unwrap().to_owned();
    let mut late = vec![inv3];
    for nik in ["3301010101010081", "3301010101010099"] {
        let i = invoice(
            &mut admin,
            &mut doctor,
            &mut cashier,
            &f,
            &unit,
            &schedule,
            nik,
        )
        .await;
        late.push(i["id"].as_str().unwrap().to_owned());
    }
    let mut ids = Vec::new();
    for (n, inv) in late.iter().enumerate() {
        let res = cashier
            .post(
                &issue(inv),
                json!({ "method": "virtual_account", "expected_total": total }),
            )
            .await;
        assert_eq!(res.status, StatusCode::CREATED, "{}", res.body);
        let id = res.body["id"].as_str().unwrap().to_owned();
        if n == 1 {
            let res = cashier.post(&bp(&id, "/cancel"), json!({})).await;
            assert_eq!(res.body["status"], "cancelled", "{}", res.body);
        }
        if n < 2 {
            let reference = res.body["reference"].as_str().unwrap();
            bank.lock().unwrap().payments.get_mut(reference).unwrap().2 = true;
        }
        ids.push(id);
    }
    // Not due yet: the bank is not asked.
    use rosela_app::usecase::payments::confirm_overdue;
    assert_eq!(confirm_overdue(&app).await.unwrap(), 0);
    sqlx::query(
        "UPDATE billing.payment_request SET created_at = created_at - interval '2 hours',
                checked_at = checked_at - interval '2 hours',
                expires_at = now() - interval '20 minutes'
         WHERE id = ANY ($1::uuid[])",
    )
    .bind(&ids)
    .execute(&pool)
    .await
    .unwrap();
    // Looking at the reconciliation page closes nothing by itself.
    admin.get(&format!("{rec}/reconciliation")).await;
    let res = cashier.get(&bp(&ids[0], "")).await;
    assert_eq!(res.body["status"], "pending", "{}", res.body);
    assert_eq!(confirm_overdue(&app).await.unwrap(), 3);
    for (id, inv, status, invoice_status) in [
        (&ids[0], &late[0], "paid", "paid"),
        (&ids[1], &late[1], "paid", "paid"),
        (&ids[2], &late[2], "expired", "open"),
    ] {
        let res = cashier.get(&bp(id, "")).await;
        assert_eq!(res.body["status"], status, "{}", res.body);
        let res = cashier
            .get(&format!("/api/v1/facilities/{f}/invoices/{inv}"))
            .await;
        assert_eq!(res.body["status"], invoice_status, "{}", res.body);
    }
    assert_eq!(confirm_overdue(&app).await.unwrap(), 0);
}
