// SPDX-License-Identifier: AGPL-3.0-or-later
//! Medical service fees: tariffs shared between the facility and the people
//! who do the work, prices per payer, what is earned when an invoice is
//! paid, and paying it out. All patient data here is made up.
#![allow(clippy::unwrap_used)]

mod common;

use common::*;
use http::StatusCode;
use serde_json::{Value, json};
use sqlx::PgPool;

fn code(res: &Res) -> &str {
    res.body["error"]["code"].as_str().unwrap_or_default()
}

/// The balance of an account on the trial balance, debit less credit.
async fn net(client: &mut Client, base: &str, code: &str) -> f64 {
    let num = |v: &Value| v.as_str().unwrap().parse::<f64>().unwrap();
    let res = client
        .get(&format!("{base}/finance/reports/trial-balance"))
        .await;
    res.body["rows"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["code"] == code)
        .map_or(0.0, |r| num(&r["debit"]) - num(&r["credit"]))
}

struct Place {
    base: String,
    unit: String,
    schedule: String,
    procedure: String,
}

/// A visit with one procedure recorded by `worker`, or the doctor, and paid
/// at the cashier; returns the invoice.
async fn paid_visit(
    admin: &mut Client,
    doctor: &mut Client,
    worker: Option<&mut Client>,
    at: &Place,
    nik: &str,
    procedure: Value,
    total: &str,
) -> String {
    let base = &at.base;
    let patient = id(&admin
        .post(
            &format!("{base}/patients"),
            patient_body(nik, "Rina Contoh"),
        )
        .await);
    let visit = id(&admin
        .post(
            &format!("{base}/visits"),
            json!({ "patient_id": patient, "unit_id": at.unit, "schedule_id": at.schedule }),
        )
        .await);
    let v = |path: &str| format!("{base}/visits/{visit}/{path}");
    let recorder = match worker {
        Some(w) => w,
        None => &mut *doctor,
    };
    let res = recorder.post(&v("procedures"), procedure).await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.body);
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
    let res = admin.post(&v("invoice"), json!({})).await;
    assert_eq!(res.body["total"], total, "{}", res.body);
    let invoice = id(&res);
    let res = admin
        .post(
            &format!("{base}/invoices/{invoice}/pay"),
            json!({ "method": "cash", "tendered": total, "expected_total": total }),
        )
        .await;
    assert_eq!(res.body["status"], "paid", "{}", res.body);
    invoice
}

fn row<'a>(res: &'a Res, part: &str) -> &'a Value {
    res.body["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["part"] == part)
        .unwrap()
}

#[sqlx::test(migrator = "rosela_db::MIGRATOR")]
async fn work_is_shared_earned_and_paid(pool: PgPool) {
    let (_app, router) = app(pool.clone()).await;
    let mut admin = Client::new(router);
    let f = setup_and_login(&mut admin).await;
    seed_codes(&pool).await;
    let (unit, doctor_id, schedule) = clinic(&mut admin, &pool, &f, 10).await;
    let mut doctor = user_with_role(&mut admin, &f, "dokter", "doctor").await;
    let mut accountant = user_with_role(&mut admin, &f, "akuntan", "accountant").await;
    let mut nurse = user_with_role(&mut admin, &f, "perawat", "nurse").await;
    let base = format!("/api/v1/facilities/{f}");
    let employee = id(&admin
        .post(
            &format!("{base}/employees"),
            json!({ "employee_number": "P-9", "full_name": "Ns. Contoh Perawat",
                    "profession": "Perawat", "practitioner_kind": "nurse" }),
        )
        .await);
    admin
        .post(&format!("{base}/finance/accounts/basic"), json!({}))
        .await;
    let consult = tariff(&mut admin, &f, "KONSUL", "Konsultasi", "100000").await;
    let dressing = tariff(&mut admin, &f, "GV", "Ganti verban", "50000").await;

    // The parts never get more than the tariff, and each only once.
    let consult_url = format!("{base}/tariffs/{consult}");
    let share = |doctor: &str| {
        json!({ "name": "Konsultasi", "amount": "100000",
                "shares": [{ "part": "doctor", "amount": doctor },
                           { "part": "consumables", "amount": "10000" }] })
    };
    let res = admin
        .send("PUT", &consult_url, Some(share("95000")), true)
        .await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(code(&res), "billing.shares_above_tariff");
    let res = admin
        .send("PUT", &consult_url, Some(share("60000")), true)
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    let res = nurse
        .send("PUT", &consult_url, Some(share("60000")), true)
        .await;
    assert_eq!(res.status, StatusCode::FORBIDDEN);
    // Self-paying patients pay less for a dressing; its shares shrink too.
    let dressing_url = format!("{base}/tariffs/{dressing}");
    let mut body = json!({ "name": "Ganti verban", "amount": "50000",
                           "shares": [{ "part": "nurse", "amount": "20000" },
                                      { "part": "partner", "amount": "5000" }],
                           "prices": [{ "amount": "40000" }] });
    let res = admin
        .send("PUT", &dressing_url, Some(body.clone()), true)
        .await;
    assert_eq!(code(&res), "billing.price_scope_invalid");
    body["prices"] = json!([
        { "payer": "self_pay", "amount": "40000" },
        { "payer": "bpjs", "amount": "45000" },
        { "care_class": "vip", "amount": "90000" },
    ]);
    let res = admin.send("PUT", &dressing_url, Some(body), true).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    assert_eq!(res.body["prices"].as_array().unwrap().len(), 3);
    admin
        .send(
            "PUT",
            &format!("{base}/billing/unit-tariffs/{unit}"),
            Some(json!({ "consultation_tariff_id": consult })),
            true,
        )
        .await;

    // Two visits: one names the nurse of the dressing, the other does not.
    let at = Place {
        base: base.clone(),
        unit,
        schedule,
        procedure: dressing,
    };
    let named = json!({ "code": "96.04", "tariff_id": at.procedure, "nurse_id": employee });
    let first = paid_visit(
        &mut admin,
        &mut doctor,
        None,
        &at,
        "3301010101010003",
        named,
        "140000.00",
    )
    .await;
    let nameless = json!({ "code": "96.04", "tariff_id": at.procedure });
    paid_visit(
        &mut admin,
        &mut doctor,
        Some(&mut nurse),
        &at,
        "3301010101010004",
        nameless,
        "140000.00",
    )
    .await;

    let fees = format!("{base}/fees");
    assert_eq!(nurse.get(&fees).await.status, StatusCode::FORBIDDEN);
    let res = accountant.get(&fees).await;
    assert_eq!(res.body["items"].as_array().unwrap().len(), 4);
    assert_eq!(row(&res, "doctor")["employee_id"], doctor_id);
    assert_eq!(row(&res, "doctor")["amount"], "60000.00");
    assert_eq!(row(&res, "nurse")["employee_name"], "Ns. Contoh Perawat");
    assert_eq!(row(&res, "nurse")["amount"], "16000.00");
    // Earned but not paid: 120.000 for the doctor, 32.000 for nurses; the
    // partner's 8.000 are kept apart.
    assert_eq!(net(&mut accountant, &base, "5.1.06").await, 160_000.0);
    assert_eq!(net(&mut accountant, &base, "2.1.02").await, -152_000.0);
    assert_eq!(net(&mut accountant, &base, "2.1.05").await, -8_000.0);

    // The share without a name gets one before it can be paid.
    let res = accountant.get(&format!("{fees}?nameless=true")).await;
    let items = res.body["items"].as_array().unwrap();
    assert_eq!(items.len(), 1);
    let share = items[0]["id"].as_str().unwrap().to_owned();
    let res = accountant
        .send(
            "PUT",
            &format!("{fees}/{share}/employee"),
            Some(json!({ "employee_id": employee })),
            true,
        )
        .await;
    assert_eq!(res.body["employee_name"], "Ns. Contoh Perawat");
    let res = accountant.get(&format!("{fees}/earned")).await;
    let people = res.body["items"].as_array().unwrap();
    assert_eq!(people.len(), 2);
    let ours = people
        .iter()
        .find(|p| p["employee_id"] == employee)
        .unwrap();
    assert_eq!(ours["nurse"], "32000.00");
    assert_eq!(ours["unpaid"], "32000.00");

    // Paying the doctor, with income tax kept back.
    let today = row(&accountant.get(&fees).await, "doctor")["fee_date"].clone();
    let pay = |gross: &str, tax: &str| {
        json!({ "employee_id": doctor_id, "period_from": today, "period_to": today,
                "expected_gross": gross, "tax": tax, "method": "transfer", "reference": "TRX-1" })
    };
    let payments = format!("{base}/fee-payments");
    let res = accountant.post(&payments, pay("60000", "0")).await;
    assert_eq!(code(&res), "finance.fees_changed");
    let res = accountant.post(&payments, pay("120000", "120000")).await;
    assert_eq!(code(&res), "finance.tax_above_fees");
    let res = accountant.post(&payments, pay("120000", "3000")).await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.body);
    assert_eq!(res.body["payment"]["net"], "117000.00");
    assert_eq!(res.body["fees"].as_array().unwrap().len(), 2);
    let payment = res.body["payment"]["id"].as_str().unwrap().to_owned();
    assert_eq!(net(&mut accountant, &base, "2.1.02").await, -32_000.0);
    assert_eq!(net(&mut accountant, &base, "2.1.06").await, -3_000.0);
    let res = accountant.post(&payments, pay("0", "0")).await;
    assert_eq!(code(&res), "finance.no_fees_to_pay");

    // A payment made by mistake is cancelled once and made again.
    let void = format!("{payments}/{payment}/void");
    let res = accountant.post(&void, json!({ "reason": "Salah" })).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    let res = accountant.post(&void, json!({ "reason": "Salah" })).await;
    assert_eq!(code(&res), "finance.fee_payment_voided");
    assert_eq!(net(&mut accountant, &base, "2.1.02").await, -152_000.0);
    assert_eq!(net(&mut accountant, &base, "2.1.06").await, 0.0);
    let res = accountant.post(&payments, pay("120000", "0")).await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.body);

    // The invoice is voided after the doctor was paid: that share is taken
    // back from the next payment, the nurse's unpaid one simply goes.
    let res = admin
        .post(
            &format!("{base}/invoices/{first}/void"),
            json!({ "reason": "Salah pasien" }),
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    let res = accountant.get(&format!("{fees}?unpaid=true")).await;
    let items = res.body["items"].as_array().unwrap();
    assert_eq!(items.len(), 2, "{}", res.body);
    assert_eq!(row(&res, "doctor")["amount"], "-60000.00");
    assert_eq!(row(&res, "nurse")["amount"], "16000.00");
    // The nurse is still owed 16.000 and the doctor owes 60.000.
    assert_eq!(net(&mut accountant, &base, "2.1.02").await, 44_000.0);
    let res = accountant.post(&payments, pay("-60000", "0")).await;
    assert_eq!(code(&res), "finance.no_fees_to_pay");

    // Every part of what is still in force, counted per part.
    let res = accountant
        .post(
            &format!("{base}/reports/pivot"),
            json!({ "dataset": "fees", "from": today, "to": today, "rows": ["fee_part"],
                    "measures": ["amount"] }),
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
}
