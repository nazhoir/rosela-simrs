// SPDX-License-Identifier: AGPL-3.0-or-later
//! The pharmacy store: receipts, transfers, stock counts, the stock card
//! and taking stock out at handover. All data here is made up.
#![allow(clippy::unwrap_used)]

mod common;

use common::*;
use http::StatusCode;
use serde_json::{Value, json};
use sqlx::PgPool;

fn id(res: &Res) -> String {
    res.body["id"].as_str().unwrap().to_owned()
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

#[sqlx::test(migrator = "rosela_db::MIGRATOR")]
async fn stock_moves_through_the_stores(pool: PgPool) {
    let (_app, router) = app(pool.clone()).await;
    let mut admin = Client::new(router);
    let f = setup_and_login(&mut admin).await;
    let (warehouse, depot, supplier, drug) = store_setup(&mut admin, &f).await;
    let base = format!("/api/v1/facilities/{f}/pharmacy");
    let mut doctor = user_with_role(&mut admin, &f, "dokter", "doctor").await;
    let mut pharmacist = user_with_role(&mut admin, &f, "apoteker", "pharmacist").await;

    // Only one store serves the outpatient pharmacy.
    let res = pharmacist
        .post(
            &format!("{base}/stores"),
            json!({ "code": "DEPO-2", "name": "Depo Kedua", "kind": "dispensary",
                    "serves_outpatient": true }),
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.body);
    let second = id(&res);
    let res = pharmacist.get(&format!("{base}/stores")).await;
    let serving: Vec<&Value> = res.body["items"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|s| s["serves_outpatient"] == true)
        .collect();
    assert_eq!(serving.len(), 1);
    assert_eq!(serving[0]["id"], second);
    let res = pharmacist
        .send(
            "PUT",
            &format!("{base}/stores/{depot}"),
            Some(
                json!({ "code": "x", "name": "Depo Rawat Jalan", "kind": "dispensary",
                         "serves_outpatient": true }),
            ),
            true,
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);

    // A doctor sees stock but does not receive goods.
    let receipt = |items: Value| {
        json!({ "store_id": warehouse, "supplier_id": supplier, "invoice_no": "INV/2026/001",
                "invoice_date": "2026-01-02", "items": items })
    };
    let res = doctor
        .post(
            &format!("{base}/receipts"),
            receipt(
                json!([{ "drug_id": drug, "batch_no": "a1", "expiry_date": "2099-06-30",
                             "quantity": "100", "unit_cost": "200.00" }]),
            ),
        )
        .await;
    assert_eq!(res.status, StatusCode::FORBIDDEN);
    assert_eq!(
        doctor.get(&format!("{base}/stock")).await.status,
        StatusCode::OK
    );

    // Receiving: an expired batch is refused, the rest is booked by batch.
    let res = pharmacist
        .post(
            &format!("{base}/receipts"),
            receipt(
                json!([{ "drug_id": drug, "batch_no": "old", "expiry_date": "2020-01-01",
                             "quantity": "5", "unit_cost": "200.00" }]),
            ),
        )
        .await;
    assert_eq!(res.body["error"]["code"], "stock.expiry_passed");
    let res = pharmacist
        .post(
            &format!("{base}/receipts"),
            receipt(json!([
                { "drug_id": drug, "batch_no": "a1", "expiry_date": "2099-06-30",
                  "quantity": "100", "unit_cost": "200.00" },
                { "drug_id": drug, "batch_no": "b2", "expiry_date": "2098-01-31",
                  "quantity": "30", "unit_cost": "210.00" }
            ])),
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.body);
    let number = res.body["document"]["number"].as_str().unwrap().to_owned();
    assert!(number.starts_with("PB-"), "{number}");
    assert_eq!(res.body["lines"].as_array().unwrap().len(), 2);
    assert_eq!(res.body["document"]["other_name"], "PBF Contoh Sejahtera");

    let res = pharmacist
        .get(&format!("{base}/stock/{drug}/lots?store_id={warehouse}"))
        .await;
    let lots = res.body["items"].as_array().unwrap().clone();
    assert_eq!(lots[0]["batch_no"], "B2");
    assert_eq!(lots[1]["batch_no"], "A1");
    let (b2, a1) = (
        lots[0]["batch_id"].as_str().unwrap().to_owned(),
        lots[1]["batch_id"].as_str().unwrap().to_owned(),
    );

    // Transfers: no more than the store holds.
    let res = pharmacist
        .post(
            &format!("{base}/transfers"),
            json!({ "from_store_id": warehouse, "to_store_id": depot,
                    "items": [{ "batch_id": b2, "quantity": "31" }] }),
        )
        .await;
    assert_eq!(res.body["error"]["code"], "stock.insufficient");
    let res = pharmacist
        .post(
            &format!("{base}/transfers"),
            json!({ "from_store_id": warehouse, "to_store_id": warehouse,
                    "items": [{ "batch_id": b2, "quantity": "1" }] }),
        )
        .await;
    assert_eq!(res.body["error"]["code"], "stock.same_store");
    let res = pharmacist
        .post(
            &format!("{base}/transfers"),
            json!({ "from_store_id": warehouse, "to_store_id": depot,
                    "items": [{ "batch_id": b2, "quantity": "30" }, { "batch_id": a1, "quantity": "20" }] }),
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.body);
    let res = pharmacist
        .get(&format!("{base}/stock?store_id={depot}"))
        .await;
    assert_eq!(res.body["items"][0]["quantity"], "50.00");
    assert_eq!(res.body["items"][0]["low"], false);
    let res = pharmacist.get(&format!("{base}/stock")).await;
    assert_eq!(res.body["items"][0]["quantity"], "130.00");

    // A prescription of 40 is taken from the depot, earliest expiry first.
    seed_codes(&pool).await;
    let (unit, _doc, schedule) = clinic(&mut admin, &pool, &f, 10).await;
    let res = admin
        .post(
            &format!("/api/v1/facilities/{f}/patients"),
            patient_body("3301010101010003", "Sari Contoh"),
        )
        .await;
    let patient = id(&res);
    let res = admin
        .post(
            &format!("/api/v1/facilities/{f}/visits"),
            json!({ "patient_id": patient, "unit_id": unit, "schedule_id": schedule }),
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
    let res = doctor
        .send(
            "PUT",
            &v("prescription"),
            Some(
                json!({ "items": [{ "drug_id": drug, "dose": "1 tablet", "frequency": "3 x 1",
                                     "route": "oral", "quantity": "60" }] }),
            ),
            true,
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    doctor
        .send(
            "PUT",
            &v("note"),
            Some(json!({ "subjective": "Demam" })),
            true,
        )
        .await;
    let res = doctor
        .post(&v("note/sign"), json!({ "finish": true }))
        .await;
    assert_eq!(res.body["status"], "finished", "{}", res.body);
    let res = pharmacist.get(&format!("{base}/prescriptions")).await;
    let rx = res.body["items"][0]["prescription_id"]
        .as_str()
        .unwrap()
        .to_owned();
    let one = format!("{base}/prescriptions/{rx}");
    let res = pharmacist.get(&one).await;
    assert_eq!(res.body["prices"][0]["available"], "50.00");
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
    let handover = |q: &str| {
        json!({ "items": [{ "prescription_item_id": item, "quantity": q, "short_reason": "Stok depo kurang" }],
                "received_by": "Sari Contoh", "receiver_relation": "patient", "counselled": true })
    };
    let res = pharmacist
        .post(&format!("{one}/dispense"), handover("60"))
        .await;
    assert_eq!(
        res.body["error"]["code"], "stock.insufficient",
        "{}",
        res.body
    );
    let res = pharmacist
        .post(&format!("{one}/dispense"), handover("40"))
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    let batches = &res.body["dispense"]["items"][0]["batches"];
    assert_eq!(batches[0]["batch_no"], "B2");
    assert_eq!(batches[0]["quantity"], "30.00");
    assert_eq!(batches[1]["batch_no"], "A1");
    assert_eq!(batches[1]["quantity"], "10.00");
    let res = pharmacist
        .get(&format!("{base}/stock?store_id={depot}"))
        .await;
    assert_eq!(res.body["items"][0]["quantity"], "10.00");
    assert_eq!(res.body["items"][0]["low"], true);
    let res = pharmacist
        .get(&format!("{base}/stock?store_id={depot}&low=true"))
        .await;
    assert_eq!(res.body["items"].as_array().unwrap().len(), 1);

    // A stock count sets the shelf quantity; a difference needs a reason.
    let count = |reason: Value| json!({ "store_id": depot, "items": [{ "batch_id": a1, "counted_qty": "8", "reason": reason }] });
    let res = pharmacist
        .post(&format!("{base}/stock-counts"), count(Value::Null))
        .await;
    assert_eq!(res.body["error"]["code"], "stock.reason_required");
    let res = pharmacist
        .post(
            &format!("{base}/stock-counts"),
            count(json!("Dua tablet rusak")),
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.body);
    assert_eq!(res.body["lines"][0]["system_qty"], "10.00");

    // The stock card adds up to the balance.
    let res = pharmacist
        .get(&format!("{base}/stock/{drug}/ledger?store_id={depot}"))
        .await;
    let card = res.body["items"].as_array().unwrap();
    let kinds: Vec<&str> = card.iter().map(|l| l["kind"].as_str().unwrap()).collect();
    assert_eq!(
        kinds,
        [
            "adjustment",
            "dispense",
            "dispense",
            "transfer_in",
            "transfer_in"
        ]
    );
    assert_eq!(card[0]["quantity"], "-2.00");
    assert_eq!(card[0]["balance_after"], "8.00");
    let res = pharmacist.get(&format!("{base}/stock-documents")).await;
    assert_eq!(res.body["items"].as_array().unwrap().len(), 3);
    let doc = res.body["items"][2]["id"].as_str().unwrap().to_owned();
    let res = pharmacist
        .get(&format!("{base}/stock-documents/{doc}"))
        .await;
    assert_eq!(res.body["document"]["kind"], "receipt");

    // The ledger cannot be changed, even by the runtime role.
    let rt = runtime_pool(&pool).await;
    let err = sqlx::query("UPDATE pharmacy.stock_movement SET quantity = 1")
        .execute(&rt)
        .await;
    assert!(err.is_err());
}

#[sqlx::test(migrator = "rosela_db::MIGRATOR")]
async fn without_a_store_handover_keeps_phase_one_behaviour(pool: PgPool) {
    let (_app, router) = app(pool.clone()).await;
    let mut admin = Client::new(router);
    let f = setup_and_login(&mut admin).await;
    let res = admin
        .post(
            &format!("/api/v1/facilities/{f}/drugs"),
            json!({ "code": "AMOX", "name": "Amoxicillin", "form": "capsule", "unit": "kapsul",
                    "price": "1500.00" }),
        )
        .await;
    let drug = id(&res);
    let res = admin
        .get(&format!("/api/v1/facilities/{f}/pharmacy/stock"))
        .await;
    assert_eq!(res.body["items"][0]["drug_id"], drug);
    assert_eq!(res.body["items"][0]["quantity"], "0");
}
