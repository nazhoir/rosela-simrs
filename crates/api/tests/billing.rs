// SPDX-License-Identifier: AGPL-3.0-or-later
//! The outpatient cashier: polyclinic tariffs, invoices, cash and EDC
//! payments, voiding. All patient data here is made up.
#![allow(clippy::unwrap_used)]

mod common;

use common::*;
use http::StatusCode;
use serde_json::json;
use sqlx::PgPool;

async fn tariff(c: &mut Client, f: &str, code: &str, name: &str, amount: &str) -> String {
    let res = c
        .post(
            &format!("/api/v1/facilities/{f}/tariffs"),
            json!({ "code": code, "name": name, "amount": amount }),
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.body);
    res.body["id"].as_str().unwrap().to_owned()
}

#[sqlx::test(migrator = "rosela_db::MIGRATOR")]
async fn a_visit_is_charged_and_paid_once(pool: PgPool) {
    let (app, router) = app(pool.clone()).await;
    let mut admin = Client::new(router);
    let f = setup_and_login(&mut admin).await;
    seed_codes(&pool).await;
    let (unit, _doctor, schedule) = clinic(&mut admin, &pool, &f, 10).await;
    let mut doctor = user_with_role(&mut admin, &f, "dokter", "doctor").await;
    let mut pharmacist = user_with_role(&mut admin, &f, "apoteker", "pharmacist").await;
    let mut cashier = user_with_role(&mut admin, &f, "kasir", "cashier").await;
    let mut events = app
        .events
        .subscribe_facility(f.parse().unwrap(), rosela_app::events::Topic::Billing)
        .await
        .unwrap();

    // Tariffs: registration and consultation per polyclinic, one procedure.
    let reg = tariff(&mut admin, &f, "DAFTAR", "Pendaftaran rawat jalan", "25000").await;
    let kons = tariff(
        &mut admin,
        &f,
        "KONSUL-UMUM",
        "Konsultasi dokter umum",
        "50000",
    )
    .await;
    let neb = tariff(&mut admin, &f, "NEBU", "Nebulisasi", "35000").await;
    let res = cashier
        .send(
            "PUT",
            &format!("/api/v1/facilities/{f}/billing/unit-tariffs/{unit}"),
            Some(json!({ "registration_tariff_id": reg, "consultation_tariff_id": kons })),
            true,
        )
        .await;
    assert_eq!(res.status, StatusCode::FORBIDDEN);
    let res = admin
        .send(
            "PUT",
            &format!("/api/v1/facilities/{f}/billing/unit-tariffs/{unit}"),
            Some(json!({ "registration_tariff_id": reg, "consultation_tariff_id": kons })),
            true,
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    let res = cashier
        .get(&format!("/api/v1/facilities/{f}/billing/unit-tariffs"))
        .await;
    assert_eq!(
        res.body["items"][0]["consultation_tariff_id"],
        kons.as_str()
    );

    // A visit with a procedure and a prescription.
    let res = admin
        .post(
            &format!("/api/v1/facilities/{f}/patients"),
            patient_body("3301010101010003", "Rina Contoh"),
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
    let res = admin
        .post(
            &format!("/api/v1/facilities/{f}/drugs"),
            json!({ "code": "SALB-2", "name": "Salbutamol", "form": "tablet", "strength": "2 mg",
                    "unit": "tablet", "price": "300.00" }),
        )
        .await;
    let salb = res.body["id"].as_str().unwrap().to_owned();
    let v = |path: &str| format!("/api/v1/facilities/{f}/visits/{visit}/{path}");

    let res = cashier.post(&v("invoice"), json!({})).await;
    assert_eq!(res.body["error"]["code"], "billing.examination_open");

    doctor
        .post(
            &v("diagnoses"),
            json!({ "code": "J06.9", "kind": "primary" }),
        )
        .await;
    let res = doctor
        .post(
            &v("procedures"),
            json!({ "code": "96.04", "tariff_id": neb, "quantity": 2 }),
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.body);
    doctor
        .send(
            "PUT",
            &v("prescription"),
            Some(
                json!({ "items": [{ "drug_id": salb, "dose": "1 tablet", "frequency": "3 x 1",
                                     "route": "oral", "quantity": "10" }] }),
            ),
            true,
        )
        .await;
    doctor
        .send(
            "PUT",
            &v("note"),
            Some(json!({ "subjective": "Sesak" })),
            true,
        )
        .await;
    let res = doctor
        .post(&v("note/sign"), json!({ "finish": true }))
        .await;
    assert_eq!(res.body["status"], "finished", "{}", res.body);
    let event = tokio::time::timeout(std::time::Duration::from_secs(5), events.next())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(event.name, "billing.changed");

    // The cashier waits for the pharmacy.
    let day = format!("/api/v1/facilities/{f}/billing/day");
    let res = cashier.get(&day).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    assert_eq!(res.body["entries"][0]["waiting_for"], "pharmacy");
    let res = cashier.post(&v("invoice"), json!({})).await;
    assert_eq!(res.body["error"]["code"], "billing.pharmacy_pending");

    let res = pharmacist
        .get(&format!("/api/v1/facilities/{f}/pharmacy/prescriptions"))
        .await;
    let rx = res.body["items"][0]["prescription_id"]
        .as_str()
        .unwrap()
        .to_owned();
    let one = format!("/api/v1/facilities/{f}/pharmacy/prescriptions/{rx}");
    let res = pharmacist.get(&one).await;
    let item = res.body["prescription"]["items"][0]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    pharmacist
        .post(
            &format!("{one}/review"),
            json!({ "administrative": true, "pharmaceutical": true, "clinical": true }),
        )
        .await;
    let res = pharmacist
        .post(
            &format!("{one}/dispense"),
            json!({ "items": [{ "prescription_item_id": item, "quantity": "10" }],
                    "received_by": "Rina Contoh", "receiver_relation": "patient", "counselled": true }),
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);

    // The invoice: 25.000 + 50.000 + 2 x 35.000 + 10 x 300 = 148.000.
    let res = cashier.get(&day).await;
    assert!(res.body["entries"][0]["waiting_for"].is_null());
    let res = cashier.post(&v("invoice"), json!({})).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    let inv = res.body.clone();
    assert_eq!(inv["status"], "open");
    assert!(inv["number"].as_str().unwrap().starts_with("INV-"));
    assert!(inv["number"].as_str().unwrap().ends_with("-00001"));
    let kinds: Vec<&str> = inv["lines"]
        .as_array()
        .unwrap()
        .iter()
        .map(|l| l["kind"].as_str().unwrap())
        .collect();
    assert_eq!(kinds, ["registration", "consultation", "procedure", "drug"]);
    assert_eq!(inv["lines"][2]["amount"], "70000.00");
    assert_eq!(inv["lines"][3]["description"], "Salbutamol 2 mg (tablet)");
    assert_eq!(inv["total"], "148000.00");
    let id = inv["id"].as_str().unwrap().to_owned();
    // Preparing again keeps the same invoice and number.
    let res = cashier.post(&v("invoice"), json!({})).await;
    assert_eq!(res.body["id"], id.as_str());
    assert_eq!(res.body["number"], inv["number"]);

    let pay = format!("/api/v1/facilities/{f}/invoices/{id}/pay");
    // A tariff change before payment changes the total: payment stops.
    let res = admin
        .send(
            "PUT",
            &format!("/api/v1/facilities/{f}/billing/unit-tariffs/{unit}"),
            Some(json!({ "registration_tariff_id": reg })),
            true,
        )
        .await;
    assert_eq!(res.status, StatusCode::OK);
    let res = cashier
        .post(
            &pay,
            json!({ "method": "cash", "expected_total": "148000.00", "tendered": "150000" }),
        )
        .await;
    assert_eq!(res.body["error"]["code"], "billing.total_changed");
    let res = cashier
        .get(&format!("/api/v1/facilities/{f}/invoices/{id}"))
        .await;
    assert_eq!(res.body["total"], "98000.00");
    admin
        .send(
            "PUT",
            &format!("/api/v1/facilities/{f}/billing/unit-tariffs/{unit}"),
            Some(json!({ "registration_tariff_id": reg, "consultation_tariff_id": kons })),
            true,
        )
        .await;

    // Card data is refused; cash needs enough money.
    let res = cashier
        .post(
            &pay,
            json!({ "method": "edc", "expected_total": "148000.00",
                    "edc_reference": "4111111111111111" }),
        )
        .await;
    assert_eq!(res.body["error"]["code"], "billing.card_number_refused");
    let res = cashier
        .post(
            &pay,
            json!({ "method": "cash", "expected_total": "148000.00", "tendered": "100000" }),
        )
        .await;
    assert_eq!(res.body["error"]["code"], "billing.tendered_too_little");
    let res = cashier
        .post(
            &pay,
            json!({ "method": "cash", "expected_total": "148000.00", "tendered": "150000" }),
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    assert_eq!(res.body["status"], "paid");
    assert_eq!(res.body["payment"]["change"], "2000.00");
    assert_eq!(res.body["payment"]["receiver_name"], "kasir");
    let res = cashier
        .post(
            &pay,
            json!({ "method": "cash", "expected_total": "148000.00", "tendered": "150000" }),
        )
        .await;
    assert_eq!(res.body["error"]["code"], "billing.invoice_paid");

    let res = cashier.get(&day).await;
    assert_eq!(res.body["entries"][0]["invoice_status"], "paid");
    assert_eq!(res.body["received"][0]["method"], "cash");
    assert_eq!(res.body["received"][0]["amount"], "148000.00");

    // Voiding is for a supervisor, with a reason; then the visit can be
    // charged again under a new number.
    let void = format!("/api/v1/facilities/{f}/invoices/{id}/void");
    let res = cashier
        .post(&void, json!({ "reason": "Salah input" }))
        .await;
    assert_eq!(res.status, StatusCode::FORBIDDEN);
    let res = admin.post(&void, json!({ "reason": "" })).await;
    assert_eq!(res.body["error"]["code"], "common.required");
    let res = admin
        .post(
            &void,
            json!({ "reason": "Pasien ternyata peserta asuransi kantor" }),
        )
        .await;
    assert_eq!(res.body["status"], "void", "{}", res.body);
    let res = cashier.get(&day).await;
    assert!(res.body["received"].as_array().unwrap().is_empty());
    let res = cashier.post(&v("invoice"), json!({})).await;
    assert_eq!(res.body["status"], "open");
    assert!(res.body["number"].as_str().unwrap().ends_with("-00002"));
    let id2 = res.body["id"].as_str().unwrap().to_owned();
    let res = cashier
        .post(
            &format!("/api/v1/facilities/{f}/invoices/{id2}/pay"),
            json!({ "method": "edc", "expected_total": "148000.00", "edc_reference": "apv 123" }),
        )
        .await;
    assert_eq!(res.body["error"]["code"], "billing.edc_reference_invalid");
    let res = cashier
        .post(
            &format!("/api/v1/facilities/{f}/invoices/{id2}/pay"),
            json!({ "method": "edc", "expected_total": "148000.00", "edc_reference": "apv123" }),
        )
        .await;
    assert_eq!(
        res.body["payment"]["edc_reference"], "APV123",
        "{}",
        res.body
    );

    // The audit log holds every money step.
    let actions: Vec<String> = sqlx::query_scalar(
        "SELECT action FROM audit.event WHERE action LIKE 'billing.%' ORDER BY occurred_at",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    assert!(actions.contains(&"billing.payment.receive".to_owned()));
    assert!(actions.contains(&"billing.invoice.void".to_owned()));
}
