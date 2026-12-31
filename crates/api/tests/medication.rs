// SPDX-License-Identifier: AGPL-3.0-or-later
//! Drugs of an inpatient from the prescription to the patient: compounded
//! drugs, prices per payer and care with the fees of the pharmacy, doses
//! given, goods used without a prescription and returns from the ward. All
//! data here is made up.
#![allow(clippy::unwrap_used)]

mod common;

use common::*;
use http::StatusCode;
use serde_json::{Value, json};
use sqlx::PgPool;

fn code(res: &Res) -> &str {
    res.body["error"]["code"].as_str().unwrap_or("")
}

fn num(v: &Value) -> f64 {
    v.as_str().unwrap().parse().unwrap()
}

/// Two stores (a warehouse and the outpatient depot), a supplier and a drug.
async fn store_setup(admin: &mut Client, f: &str) -> (String, String, String, String) {
    let base = format!("/api/v1/facilities/{f}/pharmacy");
    let res = admin
        .post(
            &format!("{base}/stores"),
            json!({ "code": "GDG", "name": "Gudang Farmasi", "kind": "warehouse" }),
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.body);
    let warehouse = id(&res);
    let res = admin
        .post(
            &format!("{base}/stores"),
            json!({ "code": "DEPO-RJ", "name": "Depo Rawat Jalan", "kind": "dispensary",
                    "serves_outpatient": true }),
        )
        .await;
    let depot = id(&res);
    let res = admin
        .post(
            &format!("{base}/suppliers"),
            json!({ "code": "PBF-01", "name": "PBF Contoh Sejahtera", "phone": "0271-000000" }),
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.body);
    let supplier = id(&res);
    let res = admin
        .post(
            &format!("/api/v1/facilities/{f}/drugs"),
            json!({ "code": "PARA-500", "name": "Paracetamol", "form": "tablet", "strength": "500 mg",
                    "unit": "tablet", "price": "350.00", "min_stock": "30" }),
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.body);
    assert_eq!(res.body["min_stock"], "30");
    (warehouse, depot, supplier, id(&res))
}

/// Admits a patient straight to a ward and returns the visit and the ward.
async fn admitted(admin: &mut Client, f: &str, doctor: &str) -> (String, String) {
    let res = post_ok(
        admin,
        &format!("/api/v1/facilities/{f}/units"),
        json!({ "code": "MELATI", "name": "Bangsal Melati", "kind": "inpatient" }),
    )
    .await;
    let ward = res["id"].as_str().unwrap().to_owned();
    let room = post_ok(
        admin,
        &format!("/api/v1/facilities/{f}/inpatient/rooms"),
        json!({ "unit_id": ward, "code": "M1", "name": "Kamar M1", "care_class": "class_3",
                "sex": "mixed", "beds": ["A"] }),
    )
    .await;
    let patient = post_ok(
        admin,
        &format!("/api/v1/facilities/{f}/patients"),
        patient_body("3301010101010007", "Lina Contoh"),
    )
    .await;
    let stay = post_ok(
        admin,
        &format!("/api/v1/facilities/{f}/inpatient/admissions"),
        json!({ "patient_id": patient["id"], "bed_id": room["beds"][0]["id"],
                "attending_id": doctor, "origin": "direct",
                "admission_diagnosis": "Pneumonia" }),
    )
    .await;
    (stay["visit"]["id"].as_str().unwrap().to_owned(), ward)
}

/// Reviews a prescription and hands all of it over.
async fn hand_over(client: &mut Client, base: &str, rx: &str) -> Value {
    let one = format!("{base}/prescriptions/{rx}");
    let res = client
        .post(
            &format!("{one}/review"),
            json!({ "administrative": true, "pharmaceutical": true, "clinical": true }),
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    let items: Vec<Value> = res.body["prescription"]["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| json!({ "prescription_item_id": i["id"], "quantity": i["quantity"] }))
        .collect();
    let res = client
        .post(
            &format!("{one}/dispense"),
            json!({ "items": items, "received_by": "Perawat Melati", "receiver_relation": "other",
                    "counselled": true }),
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    res.body
}

#[sqlx::test(migrator = "rosela_db::MIGRATOR")]
async fn drugs_reach_the_patient_and_the_invoice(pool: PgPool) {
    let (_app, router) = app(pool.clone()).await;
    let mut admin = Client::new(router);
    let f = setup_and_login(&mut admin).await;
    let (_, employee, _) = clinic(&mut admin, &pool, &f, 5).await;
    let (_, depot, supplier, para) = store_setup(&mut admin, &f).await;
    let drugs = format!("/api/v1/facilities/{f}/drugs");
    let base = format!("/api/v1/facilities/{f}/pharmacy");
    let mut doctor = user_with_role(&mut admin, &f, "dokter", "doctor").await;
    let mut pharmacist = user_with_role(&mut admin, &f, "apoteker", "pharmacist").await;
    let mut nurse = user_with_role(&mut admin, &f, "perawat", "nurse").await;
    let mut cashier = user_with_role(&mut admin, &f, "kasir", "cashier").await;

    let kcl = post_ok(
        &mut admin,
        &drugs,
        json!({ "code": "KCL", "name": "KCl 7,46%", "form": "injection", "unit": "flakon",
                "price": "10000", "high_alert": true }),
    )
    .await["id"]
        .clone();
    let set = post_ok(
        &mut admin,
        &drugs,
        json!({ "code": "INFUS", "name": "Infus set", "form": "other", "unit": "set",
                "price": "15000", "kind": "supply" }),
    )
    .await["id"]
        .clone();
    let only_bpjs = post_ok(
        &mut admin,
        &drugs,
        json!({ "code": "BPJS-1", "name": "Obat program", "form": "tablet", "unit": "tablet",
                "price": "100", "payers": ["bpjs"] }),
    )
    .await["id"]
        .clone();
    post_ok(
        &mut admin,
        &format!("{base}/receipts"),
        json!({ "store_id": depot, "supplier_id": supplier, "invoice_no": "INV-1",
                "invoice_date": "2026-01-02",
                "items": [
                    { "drug_id": para, "batch_no": "P1", "expiry_date": "2099-06-30",
                      "quantity": "100", "unit_cost": "200" },
                    { "drug_id": kcl, "batch_no": "K1", "expiry_date": "2099-06-30",
                      "quantity": "10", "unit_cost": "8000" },
                    { "drug_id": set, "batch_no": "S1", "expiry_date": "2099-06-30",
                      "quantity": "10", "unit_cost": "9000" }] }),
    )
    .await;

    // Inpatients pay a quarter on top of the last price paid, rounded up to
    // the next hundred; goods and drugs for BPJS have their own rules.
    let pricing = format!("{base}/pricing");
    let rule = |care: Value, payer: Value, percent: &str| json!({ "care": care, "payer": payer, "basis": "cost", "percent": percent });
    let prices = |rules: Value| {
        json!({ "round_to": "100", "packaging_fee": "500", "service_fee": "300", "rules": rules,
                "methods": [{ "name": "Puyer", "unit": "bungkus", "fee": "5000" }] })
    };
    let twice = json!([
        rule(json!("inpatient"), Value::Null, "25"),
        rule(json!("inpatient"), Value::Null, "30")
    ]);
    let res = admin.send("PUT", &pricing, Some(prices(twice)), true).await;
    assert_eq!(code(&res), "pharmacy.rule_twice");
    let rules = json!([
        rule(json!("inpatient"), Value::Null, "25"),
        rule(json!("inpatient"), json!("bpjs"), "0"),
        rule(json!("outpatient"), Value::Null, "90")
    ]);
    let res = nurse
        .send("PUT", &pricing, Some(prices(rules.clone())), true)
        .await;
    assert_eq!(res.status, StatusCode::FORBIDDEN);
    let res = admin.send("PUT", &pricing, Some(prices(rules)), true).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    assert_eq!(res.body["rules"].as_array().unwrap().len(), 3);

    // A prescription with a plain drug and a compounded one.
    let (visit, _ward) = admitted(&mut admin, &f, &employee).await;
    let v = |p: &str| format!("/api/v1/facilities/{f}/visits/{visit}/{p}");
    let write = |items: Value, compounds: Value| json!({ "purpose": "ward_stock", "items": items, "compounds": compounds });
    let one = |drug: &Value, quantity: &str| {
        json!([{ "drug_id": drug, "dose": "1", "frequency": "3 x 1", "route": "oral",
                 "quantity": quantity }])
    };
    let res = doctor
        .send(
            "PUT",
            &v("prescription"),
            Some(write(one(&only_bpjs, "1"), json!([]))),
            true,
        )
        .await;
    assert_eq!(code(&res), "pharmacy.drug_not_for_payer");
    let compound = |items: Value| {
        json!([{ "name": "Puyer batuk", "method": "Puyer", "quantity": "12", "unit": "bungkus",
                 "dose": "1 bungkus", "frequency": "3 x 1", "route": "oral", "items": items }])
    };
    let res = doctor
        .send(
            "PUT",
            &v("prescription"),
            Some(write(json!([]), compound(json!([])))),
            true,
        )
        .await;
    assert_eq!(code(&res), "emr.compound_empty");
    let mixed = compound(json!([{ "drug_id": para, "per_unit": "1/2 tablet", "quantity": "6" }]));
    let res = doctor
        .send(
            "PUT",
            &v("prescription"),
            Some(write(one(&kcl, "4"), mixed)),
            true,
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    assert_eq!(res.body["purpose"], "ward_stock");
    assert_eq!(res.body["items"].as_array().unwrap().len(), 2);
    assert_eq!(
        res.body["items"][1]["compound_id"],
        res.body["compounds"][0]["id"]
    );
    let res = doctor.post(&v("prescription/submit"), json!({})).await;
    let rx = id(&res);

    // The pharmacist sees what it costs this patient: 8.000 + 25% for KCl,
    // 200 + 25% rounded up to 300 for paracetamol, and the fees.
    let res = pharmacist.get(&format!("{base}/prescriptions")).await;
    assert_eq!(res.body["items"][0]["purpose"], "ward_stock");
    let done = hand_over(&mut pharmacist, &base, &rx).await;
    let price = |drug: &Value| {
        num(&done["prices"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["drug_id"] == *drug)
            .unwrap()["price"])
    };
    assert_eq!(price(&kcl), 10000.0);
    assert_eq!(price(&json!(para)), 300.0);
    assert_eq!(num(&done["dispense"]["service_fee"]), 800.0 + 5800.0);

    // The ward gives the drugs. A high alert drug takes a second person.
    let res = nurse.get(&v("medication")).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    let handed = res.body["drugs"].as_array().unwrap();
    assert_eq!(handed.len(), 2);
    let powder = handed.iter().find(|d| d["method"] == "Puyer").unwrap();
    let drip = handed.iter().find(|d| d["high_alert"] == true).unwrap();
    assert_eq!(num(&powder["left"]), 12.0);
    let dose = |quantity: &str, checked: Value| {
        json!({ "dispense_item_id": drip["dispense_item_id"], "status": "given",
                "quantity": quantity, "checked_by": checked })
    };
    let doses = v("doses");
    let res = nurse.post(&doses, dose("1", Value::Null)).await;
    assert_eq!(code(&res), "emr.second_check_required");
    let res = nurse.post(&doses, dose("5", json!(employee))).await;
    assert_eq!(code(&res), "emr.dose_more_than_left");
    let res = nurse.post(&doses, dose("1", json!(employee))).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    let first = res.body["doses"][0]["id"].as_str().unwrap().to_owned();
    assert_eq!(
        res.body["doses"][0]["checked_by_name"],
        "dr. Contoh Dokter, Sp.PD"
    );
    let refused = json!({ "compound_id": powder["compound_id"], "status": "refused" });
    let res = nurse.post(&doses, refused).await;
    assert_eq!(code(&res), "common.required");
    let res = nurse
        .post(
            &doses,
            json!({ "compound_id": powder["compound_id"], "status": "refused",
                    "note": "Pasien mual" }),
        )
        .await;
    assert_eq!(num(&res.body["doses"][0]["quantity"]), 0.0, "{}", res.body);
    let cancel = format!("/api/v1/facilities/{f}/doses/{first}/cancel");
    let res = nurse
        .post(&cancel, json!({ "reason": "Salah catat" }))
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    let res = nurse
        .post(&cancel, json!({ "reason": "Salah catat" }))
        .await;
    assert_eq!(code(&res), "emr.already_removed");
    let res = nurse.post(&doses, dose("1", json!(employee))).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);

    // Goods used at the bedside leave the stock at the price of the visit.
    let used = json!({ "items": [{ "drug_id": set, "quantity": "2" }] });
    let res = nurse.post(&v("drugs-used"), used).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    assert_eq!(num(&res.body["used"][0]["unit_price"]), 11300.0);
    let res = nurse
        .post(
            &v("drugs-used"),
            json!({ "items": [{ "drug_id": set, "quantity": "1" }] }),
        )
        .await;
    let mistake = res.body["used"][0]["id"].as_str().unwrap().to_owned();
    let res = nurse
        .post(
            &format!("/api/v1/facilities/{f}/drugs-used/{mistake}/cancel"),
            json!({ "reason": "Tidak jadi dipakai" }),
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);

    // Two of the three flasks left go back to the pharmacy.
    let back = |quantity: &str| {
        json!({ "reason": "Terapi dihentikan",
                "items": [{ "dispense_item_id": drip["dispense_item_id"], "quantity": quantity }] })
    };
    let res = nurse.post(&v("drug-returns"), back("2")).await;
    assert_eq!(res.status, StatusCode::FORBIDDEN);
    let res = pharmacist.post(&v("drug-returns"), back("4")).await;
    assert_eq!(code(&res), "emr.dose_more_than_left");
    let res = pharmacist.post(&v("drug-returns"), back("2")).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    let number = res.body["returned"][0]["number"].as_str().unwrap();
    assert!(number.starts_with("RO-"), "{number}");
    let res = admin.get(&format!("{base}/stock?store_id={depot}")).await;
    let left = |code: &str| {
        num(&res.body["items"]
            .as_array()
            .unwrap()
            .iter()
            .find(|s| s["code"] == code)
            .unwrap()["quantity"])
    };
    assert_eq!(
        (left("KCL"), left("INFUS"), left("PARA-500")),
        (8.0, 8.0, 94.0)
    );

    // The invoice has what stayed with the patient: 2 KCl, 6 paracetamol,
    // the fees and 2 infusion sets.
    seed_codes(&pool).await;
    post_ok(
        &mut doctor,
        &v("diagnoses"),
        json!({ "code": "J06.9", "kind": "primary" }),
    )
    .await;
    let res = doctor
        .post(
            &format!("/api/v1/facilities/{f}/inpatient/admissions/{visit}/discharge"),
            json!({ "kind": "on_advice", "condition": "improved",
                    "hospital_course": "Membaik", "instructions": "Kontrol",
                    "follow_up": "Poli 1 minggu" }),
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    let res = cashier.post(&v("invoice"), json!({})).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    let drugs: f64 = res.body["lines"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|l| l["kind"] == "drug")
        .map(|l| num(&l["amount"]))
        .sum();
    assert_eq!(drugs, 20000.0 + 1800.0 + 6600.0 + 22600.0, "{}", res.body);
}
