// SPDX-License-Identifier: AGPL-3.0-or-later
//! Files of employees and the monthly payroll. All staff here are made up.
#![allow(clippy::unwrap_used)]

mod common;

use axum::body::Body;
use common::*;
use http::StatusCode;
use serde_json::{Value, json};
use sqlx::PgPool;
use tower::ServiceExt;

/// A PNG of one pixel.
const PNG: &str = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNkYPhfDwAChwGA60e6kgAAAABJRU5ErkJggg==";

async fn employee(admin: &mut Client, f: &str, number: &str, name: &str) -> String {
    let res = admin
        .post(
            &format!("/api/v1/facilities/{f}/employees"),
            json!({ "employee_number": number, "full_name": name, "profession": "Perawat" }),
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.body);
    id(&res)
}

async fn put(admin: &mut Client, uri: &str, body: Value) -> Res {
    admin.send("PUT", uri, Some(body), true).await
}

fn line(kind: &str, name: &str, amount: &str) -> Value {
    json!({ "kind": kind, "name": name, "amount": amount })
}

#[sqlx::test(migrator = "rosela_db::MIGRATOR")]
async fn an_employee_has_a_file(pool: PgPool) {
    let (_app, router) = app(pool).await;
    let mut admin = Client::new(router);
    let f = setup_and_login(&mut admin).await;
    let api = |p: &str| format!("/api/v1/facilities/{f}/hr/{p}");
    let sari = employee(&mut admin, &f, "P-001", "Sari Contoh").await;

    // Nothing was filled in yet, and the file still opens.
    let res = admin.get(&api(&format!("personnel/{sari}"))).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    assert_eq!(res.body["profile"]["position"], Value::Null);

    let profile = json!({
        "sex": "female", "education": "profession", "employment": "permanent",
        "tax_status": "k1", "position": "Kepala ruang", "position_group": "Keperawatan",
        "position_level": "Muda", "division": "Pelayanan", "risk_group": "Tinggi",
        "birth_date": "1990-02-03", "joined_on": "2020-01-01",
        "registration_no": "STR-1", "registration_until": "2028-01-01"
    });
    let res = put(&mut admin, &api(&format!("personnel/{sari}")), profile).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    assert_eq!(res.body["profile"]["tax_status"], "k1");
    let res = put(
        &mut admin,
        &api(&format!("personnel/{sari}")),
        json!({ "joined_on": "2020-01-01", "left_on": "2019-01-01" }),
    )
    .await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);

    // The career; an entry made by mistake can go, with a reason.
    let res = admin
        .post(
            &api(&format!("personnel/{sari}/career")),
            json!({ "kind": "training", "title": "Pelatihan BTCLS", "given_by": "Lembaga Contoh",
                    "starts_on": "2025-03-01", "ends_on": "2025-03-05" }),
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.body);
    let entry = res.body["career"][0]["id"].as_str().unwrap().to_owned();
    let gone = api(&format!("career/{entry}/remove"));
    let res = admin.post(&gone, json!({ "reason": "Salah orang" })).await;
    assert_eq!(res.status, StatusCode::NO_CONTENT, "{}", res.body);
    let res = admin.post(&gone, json!({ "reason": "Lagi" })).await;
    assert_eq!(res.status, StatusCode::NOT_FOUND);

    // Papers: a required one is missing until it is added.
    let kind = json!({ "name": "Ijazah", "is_required": true });
    let res = admin.post(&api("document-kinds"), kind.clone()).await;
    assert_eq!(res.status, StatusCode::NO_CONTENT, "{}", res.body);
    let res = admin.post(&api("document-kinds"), kind).await;
    assert_eq!(res.status, StatusCode::CONFLICT);
    let kinds = admin.get(&api("document-kinds")).await;
    let kind = kinds.body["items"][0]["id"].clone();
    let list = admin.get(&api("personnel")).await;
    assert_eq!(list.body["items"][0]["missing_documents"], 1);
    let scan = json!({ "kind_id": kind, "title": "Ijazah ners", "content": PNG });
    let docs = api(&format!("personnel/{sari}/documents"));
    let res = admin.post(&docs, scan.clone()).await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.body);
    assert_eq!(res.body["documents"][0]["kind_name"], "Ijazah");
    let doc = res.body["documents"][0]["id"].as_str().unwrap().to_owned();
    let res = admin.post(&docs, scan).await;
    assert_eq!(res.status, StatusCode::CONFLICT);
    let res = admin
        .post(&docs, json!({ "title": "Catatan", "content": "aGFsbw==" }))
        .await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
    let list = admin.get(&api("personnel")).await;
    assert_eq!(list.body["items"][0]["missing_documents"], 0);
    let req = admin.request("GET", &api(&format!("documents/{doc}")), false);
    let res = admin
        .router
        .clone()
        .oneshot(req.body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    assert_eq!(res.headers()["content-type"], "image/png");
    let res = admin
        .post(
            &api(&format!("documents/{doc}/remove")),
            json!({ "reason": "Buram" }),
        )
        .await;
    assert_eq!(res.status, StatusCode::NO_CONTENT, "{}", res.body);
    let res = admin.get(&api(&format!("documents/{doc}"))).await;
    assert_eq!(res.status, StatusCode::NOT_FOUND);
}

#[sqlx::test(migrator = "rosela_db::MIGRATOR")]
async fn a_payroll_is_made_paid_and_voided(pool: PgPool) {
    let (_app, router) = app(pool.clone()).await;
    let mut admin = Client::new(router);
    let f = setup_and_login(&mut admin).await;
    let api = |p: &str| format!("/api/v1/facilities/{f}/hr/{p}");
    let fin = |p: &str| format!("/api/v1/facilities/{f}/finance/{p}");
    let res = admin.post(&fin("accounts/basic"), json!({})).await;
    assert!(res.status.is_success(), "{}", res.body);
    let sari = employee(&mut admin, &f, "P-001", "Sari Contoh").await;
    let budi = employee(&mut admin, &f, "P-002", "Budi Contoh").await;

    let month = json!({ "month": "2026-12-17", "title": "Gaji bulanan" });
    let res = admin.post(&api("payrolls"), month.clone()).await;
    assert_eq!(res.status, StatusCode::CONFLICT, "{}", res.body);

    // Nobody can have more kept back than they earn.
    let items = |e: &str| api(&format!("personnel/{e}/pay-items"));
    let res = put(
        &mut admin,
        &items(&sari),
        json!({ "items": [line("deduction", "Koperasi", "10.00")] }),
    )
    .await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
    let res = put(
        &mut admin,
        &items(&sari),
        json!({ "items": [line("earning", "Gaji pokok", "5000000.00"),
                          line("earning", "Tunjangan jabatan", "500000.00"),
                          line("deduction", "PPh 21", "100000.00")] }),
    )
    .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    let res = put(
        &mut admin,
        &items(&budi),
        json!({ "items": [line("earning", "Gaji pokok", "3000000.00")] }),
    )
    .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);

    let res = admin.post(&api("payrolls"), month.clone()).await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.body);
    assert_eq!(res.body["payroll"]["month"], "2026-12-01");
    assert_eq!(res.body["payroll"]["employees"], 2);
    assert_eq!(res.body["payroll"]["net"], "8400000.00");
    let payroll = res.body["payroll"]["id"].as_str().unwrap().to_owned();
    let slips = res.body["payslips"].as_array().unwrap().clone();
    let slip = |name: &str| {
        slips.iter().find(|s| s["full_name"] == name).unwrap()["id"]
            .as_str()
            .unwrap()
            .to_owned()
    };
    let res = admin.post(&api("payrolls"), month.clone()).await;
    assert_eq!(res.status, StatusCode::CONFLICT);

    // A payslip changes only on this payroll, and only while it is a draft.
    let one = api(&format!(
        "payrolls/{payroll}/payslips/{}",
        slip("Budi Contoh")
    ));
    let res = put(
        &mut admin,
        &one,
        json!({ "lines": [line("earning", "Gaji pokok", "3000000.00"),
                          line("earning", "Lembur", "200000.00")], "note": "Lembur 4 hari" }),
    )
    .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    assert_eq!(res.body["payroll"]["net"], "8600000.00");

    let pay =
        |net: &str| json!({ "method": "transfer", "reference": "TRF-1", "expected_net": net });
    let to_pay = api(&format!("payrolls/{payroll}/pay"));
    let res = admin.post(&to_pay, pay("8400000.00")).await;
    assert_eq!(res.status, StatusCode::CONFLICT);
    let res = admin.post(&to_pay, pay("8600000.00")).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    assert_eq!(res.body["payroll"]["status"], "paid");
    let res = admin.post(&to_pay, pay("8600000.00")).await;
    assert_eq!(res.status, StatusCode::CONFLICT);
    let res = put(&mut admin, &one, json!({ "lines": [] })).await;
    assert_eq!(res.status, StatusCode::CONFLICT);
    let err = sqlx::query("UPDATE hr.payslip_line SET amount = amount + 1")
        .execute(&pool)
        .await;
    assert!(err.is_err(), "a closed payslip was changed");

    // Salaries against the bank, and what is still to be handed over.
    let lines: Vec<(String, String, String)> = sqlx::query_as(
        "SELECT a.code, l.debit::text, l.credit::text
         FROM finance.journal j
         JOIN finance.journal_line l ON l.journal_id = j.id
         JOIN finance.account a ON a.id = l.account_id
         WHERE j.source = 'payroll' ORDER BY a.code",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    assert_eq!(lines.len(), 3, "{lines:?}");
    assert!(lines.contains(&("5.1.01".into(), "8700000.00".into(), "0.00".into())));
    assert!(lines.contains(&("2.1.07".into(), "0.00".into(), "100000.00".into())));

    let undo = api(&format!("payrolls/{payroll}/void"));
    let res = admin.post(&undo, json!({ "reason": "Salah bulan" })).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    assert_eq!(res.body["payroll"]["status"], "voided");
    let reversed: i64 =
        sqlx::query_scalar("SELECT count(*) FROM finance.journal WHERE source = 'payroll_void'")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(reversed, 1);
    let res = admin.post(&undo, json!({ "reason": "Lagi" })).await;
    assert_eq!(res.status, StatusCode::CONFLICT);

    // The month is free again; someone can be taken out of the draft.
    let res = admin.post(&api("payrolls"), month).await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.body);
    let id = res.body["payroll"]["id"].as_str().unwrap().to_owned();
    let first = res.body["payslips"][0]["id"].as_str().unwrap().to_owned();
    let res = put(
        &mut admin,
        &api(&format!("payrolls/{id}/payslips/{first}")),
        json!({ "lines": [] }),
    )
    .await;
    assert_eq!(res.body["payroll"]["employees"], 1, "{}", res.body);
}

#[sqlx::test(migrator = "rosela_db::MIGRATOR")]
async fn pay_is_for_those_who_handle_it(pool: PgPool) {
    let (_app, router) = app(pool).await;
    let mut admin = Client::new(router);
    let f = setup_and_login(&mut admin).await;
    let api = |p: &str| format!("/api/v1/facilities/{f}/hr/{p}");
    let sari = employee(&mut admin, &f, "P-001", "Sari Contoh").await;
    let mut nurse = user_with_role(&mut admin, &f, "perawat", "nurse").await;
    for uri in [
        api("personnel"),
        api("payrolls"),
        api(&format!("personnel/{sari}")),
        api(&format!("personnel/{sari}/pay-items")),
    ] {
        let res = nurse.get(&uri).await;
        assert_eq!(res.status, StatusCode::FORBIDDEN, "{uri}");
    }
    // Their own payslips are theirs, once the account belongs to someone.
    let res = nurse.get(&api("me/payslips")).await;
    assert_eq!(res.status, StatusCode::CONFLICT, "{}", res.body);
}
