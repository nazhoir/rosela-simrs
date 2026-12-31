// SPDX-License-Identifier: AGPL-3.0-or-later
//! The work of the pharmacy store: requests for stock, goods given, handed
//! to units, destroyed or returned, the check of receipts, stock on an
//! earlier day, what to buy, and a store that serves its own units. All data
//! here is made up.
#![allow(clippy::unwrap_used)]

mod common;

use common::*;
use http::StatusCode;
use serde_json::{Value, json};
use sqlx::PgPool;

fn code(res: &Res) -> &str {
    res.body["error"]["code"].as_str().unwrap_or("")
}

/// Takes in one batch of a drug and returns the receipt.
async fn receive(
    client: &mut Client,
    base: &str,
    (store, supplier, drug): (&str, &str, &str),
    (batch, expiry, quantity): (&str, &str, &str),
) -> Value {
    let res = client
        .post(
            &format!("{base}/receipts"),
            json!({ "store_id": store, "supplier_id": supplier, "invoice_no": format!("INV-{batch}"),
                    "invoice_date": "2026-01-02",
                    "items": [{ "drug_id": drug, "batch_no": batch, "expiry_date": expiry,
                                "quantity": quantity, "unit_cost": "200.00" }] }),
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.body);
    res.body
}

async fn unit(client: &mut Client, f: &str, code: &str, kind: &str) -> String {
    let res = client
        .post(
            &format!("/api/v1/facilities/{f}/units"),
            json!({ "code": code, "name": code, "kind": kind }),
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.body);
    id(&res)
}

/// The number as it reads, without trailing zeros.
fn num(v: &Value) -> f64 {
    v.as_str().unwrap().parse().unwrap()
}

/// Usable stock of the only drug in a store.
async fn stock(client: &mut Client, base: &str, store: &str) -> f64 {
    let res = client.get(&format!("{base}/stock?store_id={store}")).await;
    num(&res.body["items"][0]["quantity"])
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
async fn a_store_hands_over_what_was_asked(pool: PgPool) {
    let (_app, router) = app(pool.clone()).await;
    let mut admin = Client::new(router);
    let f = setup_and_login(&mut admin).await;
    let (warehouse, depot, supplier, drug) = store_setup(&mut admin, &f).await;
    let base = format!("/api/v1/facilities/{f}/pharmacy");
    let mut pharmacist = user_with_role(&mut admin, &f, "apoteker", "pharmacist").await;
    let mut nurse = user_with_role(&mut admin, &f, "perawat", "nurse").await;
    let ward = unit(&mut admin, &f, "MELATI", "inpatient").await;
    let batches = [("LATE", "2099-06-30", "50"), ("SOON", "2098-01-31", "30")];
    for batch in batches {
        receive(&mut admin, &base, (&warehouse, &supplier, &drug), batch).await;
    }

    // A ward asks for drugs it will use up. It is for one unit or one store.
    let ask = |to: Value, quantity: &str| {
        let mut body = json!({ "store_id": warehouse, "urgent": true,
                               "items": [{ "drug_id": drug, "quantity": quantity }] });
        body.as_object_mut()
            .unwrap()
            .extend(to.as_object().unwrap().clone());
        body
    };
    let requests = format!("{base}/stock-requests");
    let res = nurse.post(&requests, ask(json!({}), "40")).await;
    assert_eq!(code(&res), "stock.request_for_whom");
    let res = nurse
        .post(&requests, ask(json!({ "to_store_id": warehouse }), "40"))
        .await;
    assert_eq!(code(&res), "stock.same_store");
    let res = nurse
        .post(&requests, ask(json!({ "unit_id": ward }), "40"))
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.body);
    let request = res.body["request"].clone();
    assert!(request["number"].as_str().unwrap().starts_with("PO-"));
    assert_eq!(request["mine"], true);
    assert_eq!(num(&res.body["items"][0]["available"]), 80.0);
    let item = res.body["items"][0]["id"].clone();
    let one = format!("{requests}/{}", request["id"].as_str().unwrap());

    // The nurse cannot hand it over; the pharmacist gives 35 of the 40,
    // from the batch that expires first.
    let give = json!({ "items": [{ "item_id": item, "granted": "35" }] });
    let hand_over = format!("{one}/hand-over");
    let res = nurse.post(&hand_over, give.clone()).await;
    assert_eq!(res.status, StatusCode::FORBIDDEN);
    let more = json!({ "items": [{ "item_id": item, "granted": "41" }] });
    let res = pharmacist.post(&hand_over, more).await;
    assert_eq!(code(&res), "stock.more_than_asked");
    let none = json!({ "items": [{ "item_id": item, "granted": "0" }] });
    let res = pharmacist.post(&hand_over, none).await;
    assert_eq!(code(&res), "stock.nothing_granted");
    let res = pharmacist.post(&hand_over, give.clone()).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    assert_eq!(res.body["request"]["status"], "done");
    assert_eq!(num(&res.body["items"][0]["granted"]), 35.0);
    let issue = res.body["request"]["document_number"].clone();
    assert!(issue.as_str().unwrap().starts_with("PK-"), "{issue}");
    let res = pharmacist.post(&hand_over, give).await;
    assert_eq!(code(&res), "stock.request_closed");
    assert_eq!(stock(&mut admin, &base, &warehouse).await, 45.0);
    let res = admin
        .get(&format!("{base}/stock-documents?kind=issue"))
        .await;
    assert_eq!(res.body["items"].as_array().unwrap().len(), 1);
    assert_eq!(res.body["items"][0]["number"], issue);
    assert_eq!(res.body["items"][0]["reference"], request["number"]);
    let document = res.body["items"][0]["id"].as_str().unwrap().to_owned();
    let res = admin
        .get(&format!("{base}/stock-documents/{document}"))
        .await;
    let lines = res.body["lines"].as_array().unwrap();
    let soon = lines.iter().find(|l| l["batch_no"] == "SOON").unwrap();
    assert_eq!(num(&soon["quantity"]), 30.0);
    assert_eq!(num(&soon["unit_cost"]), 200.0);

    // The depot is filled by a transfer; a request larger than the stock
    // changes nothing.
    let to_depot = json!({ "to_store_id": depot });
    let res = pharmacist
        .post(&requests, ask(to_depot.clone(), "46"))
        .await;
    let too_much = id_of(&res);
    let res = pharmacist
        .post(
            &format!("{requests}/{too_much}/hand-over"),
            json!({ "items": [] }),
        )
        .await;
    assert_eq!(code(&res), "stock.insufficient");
    let res = pharmacist
        .post(&format!("{requests}/{too_much}/reject"), json!({}))
        .await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
    let res = pharmacist
        .post(
            &format!("{requests}/{too_much}/reject"),
            json!({ "note": "Stok tidak cukup" }),
        )
        .await;
    assert_eq!(res.body["request"]["status"], "rejected", "{}", res.body);
    let res = pharmacist.post(&requests, ask(to_depot, "20")).await;
    let filled = id_of(&res);
    let res = pharmacist
        .post(
            &format!("{requests}/{filled}/hand-over"),
            json!({ "items": [] }),
        )
        .await;
    let transfer = res.body["request"]["document_number"].as_str().unwrap();
    assert!(transfer.starts_with("MT-"), "{transfer}");
    assert_eq!(stock(&mut admin, &base, &warehouse).await, 25.0);
    assert_eq!(stock(&mut admin, &base, &depot).await, 20.0);

    // Someone without the right to see the stock follows only their own
    // requests, and withdraws no one else's.
    let mut cook = user_with_role(&mut admin, &f, "gizi", "nutritionist").await;
    let res = cook.get(&requests).await;
    if res.status == StatusCode::OK {
        assert_eq!(res.body["items"], json!([]));
        assert_eq!(cook.get(&one).await.status, StatusCode::NOT_FOUND);
    }
    let res = nurse
        .post(&requests, ask(json!({ "unit_id": ward }), "5"))
        .await;
    let mine = id_of(&res);
    let res = pharmacist
        .post(&format!("{requests}/{mine}/cancel"), json!({}))
        .await;
    assert_ne!(res.status, StatusCode::OK);
    let res = nurse
        .post(&format!("{requests}/{mine}/cancel"), json!({}))
        .await;
    assert_eq!(res.body["request"]["status"], "cancelled", "{}", res.body);
    let res = pharmacist
        .get(&format!("{requests}?status=submitted"))
        .await;
    assert_eq!(res.body["items"], json!([]));
}

fn id_of(res: &Res) -> String {
    res.body["request"]["id"]
        .as_str()
        .unwrap_or_else(|| panic!("{}", res.body))
        .to_owned()
}

#[sqlx::test(migrator = "rosela_db::MIGRATOR")]
async fn goods_come_and_go_with_a_reason(pool: PgPool) {
    let (_app, router) = app(pool.clone()).await;
    let mut admin = Client::new(router);
    let f = setup_and_login(&mut admin).await;
    let (warehouse, _depot, supplier, drug) = store_setup(&mut admin, &f).await;
    let base = format!("/api/v1/facilities/{f}/pharmacy");
    let mut pharmacist = user_with_role(&mut admin, &f, "apoteker", "pharmacist").await;
    let goods = (warehouse.as_str(), supplier.as_str(), drug.as_str());
    let receipt = receive(&mut pharmacist, &base, goods, ("A1", "2099-06-30", "100")).await;
    let receipt_id = receipt["document"]["id"].as_str().unwrap().to_owned();
    let batch = receipt["lines"][0]["batch_id"].clone();

    // The receipt is checked once, by someone else.
    let check = format!("{base}/receipts/{receipt_id}/check");
    let res = pharmacist.post(&check, json!({})).await;
    assert_eq!(code(&res), "stock.own_receipt");
    let res = admin
        .post(&check, json!({ "note": "Satu dus penyok" }))
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    assert!(res.body["document"]["verified_by_name"].is_string());
    let res = admin.post(&check, json!({})).await;
    assert_eq!(code(&res), "stock.already_checked");

    // Goods that were given come in with a batch and a value.
    let res = pharmacist
        .post(
            &format!("{base}/grants"),
            json!({ "store_id": warehouse, "party": "Dinas Kesehatan Contoh",
                    "items": [{ "drug_id": drug, "batch_no": "G1", "expiry_date": "2097-01-31",
                                "quantity": "40", "unit_cost": "150.00" }] }),
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.body);
    assert_eq!(res.body["document"]["other_name"], "Dinas Kesehatan Contoh");
    let given = res.body["lines"][0]["batch_id"].clone();
    assert_eq!(stock(&mut admin, &base, &warehouse).await, 140.0);

    // Damaged goods go out for a reason.
    let out = |batch: &Value, quantity: &str| {
        json!({ "store_id": warehouse, "receipt_id": receipt_id, "reason": "Kemasan rusak",
                "items": [{ "batch_id": batch, "quantity": quantity }] })
    };
    let res = pharmacist
        .post(&format!("{base}/disposals"), out(&given, "10"))
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.body);
    assert_eq!(res.body["document"]["kind"], "disposal");
    assert_eq!(num(&res.body["lines"][0]["unit_cost"]), 150.0);
    let mut nothing = out(&given, "1");
    nothing["reason"] = json!(" ");
    let res = pharmacist.post(&format!("{base}/disposals"), nothing).await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);

    // Only what the receipt brought goes back, and the debt goes down.
    let owed = async |client: &mut Client| {
        let res = client
            .get(&format!("/api/v1/facilities/{f}/payables"))
            .await;
        num(&res.body["items"][0]["amount"])
    };
    let before = owed(&mut admin).await;
    let back = format!("{base}/supplier-returns");
    let res = pharmacist.post(&back, out(&given, "5")).await;
    assert_eq!(code(&res), "stock.not_on_receipt");
    let res = pharmacist.post(&back, out(&batch, "101")).await;
    assert_eq!(code(&res), "stock.insufficient");
    let res = pharmacist.post(&back, out(&batch, "25")).await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.body);
    assert_eq!(
        res.body["document"]["reference"],
        receipt["document"]["number"]
    );
    assert_eq!(owed(&mut admin).await, before - 5000.0);
    let res = pharmacist.post(&back, out(&batch, "75")).await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.body);
    let res = pharmacist.post(&back, out(&batch, "1")).await;
    assert_eq!(code(&res), "stock.insufficient");
    assert_eq!(stock(&mut admin, &base, &warehouse).await, 30.0);

    // The ledger names every step, and the books balance.
    let res = admin
        .get(&format!("{base}/stock/{drug}/ledger?store_id={warehouse}"))
        .await;
    let kinds: Vec<&str> = res.body["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|l| l["kind"].as_str().unwrap())
        .collect();
    for kind in ["receipt", "grant", "disposal", "supplier_return"] {
        assert!(kinds.contains(&kind), "{kinds:?}");
    }
}

#[sqlx::test(migrator = "rosela_db::MIGRATOR")]
async fn the_plan_follows_the_use(pool: PgPool) {
    let (_app, router) = app(pool.clone()).await;
    let mut admin = Client::new(router);
    let f = setup_and_login(&mut admin).await;
    let (warehouse, depot, supplier, drug) = store_setup(&mut admin, &f).await;
    let base = format!("/api/v1/facilities/{f}/pharmacy");
    let ward = unit(&mut admin, &f, "MELATI", "inpatient").await;

    // More about the drug: bought by the box of 100.
    let res = admin
        .send(
            "PUT",
            &format!("/api/v1/facilities/{f}/drugs/{drug}"),
            Some(
                json!({ "code": "PARA-500", "name": "Paracetamol", "form": "tablet",
                         "unit": "tablet", "price": "350.00", "min_stock": "30",
                         "drug_class": "otc", "category": "Analgesik", "purchase_unit": "dus",
                         "per_purchase": "100", "high_alert": false }),
            ),
            true,
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    assert_eq!(res.body["drug_class"], "otc");
    assert_eq!(res.body["kind"], "drug");

    let goods = (warehouse.as_str(), supplier.as_str(), drug.as_str());
    let receipt = receive(&mut admin, &base, goods, ("A1", "2099-06-30", "100")).await;
    let batch = &receipt["lines"][0]["batch_id"];
    let res = admin
        .post(
            &format!("{base}/issues"),
            json!({ "store_id": warehouse, "unit_id": ward,
                    "items": [{ "batch_id": batch, "quantity": "90" }] }),
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.body);
    assert_eq!(res.body["document"]["kind"], "issue");

    // 90 used in three months is 30 a month: with the minimum of 30 and 10
    // left, 50 are short, so one box.
    let res = admin.get(&format!("{base}/planning")).await;
    let line = &res.body["items"][0];
    assert_eq!(num(&line["monthly_use"]), 30.0, "{line}");
    assert_eq!(num(&line["to_buy"]), 100.0);
    assert_eq!(num(&line["cost"]), 20000.0);
    let res = admin.get(&format!("{base}/planning?months=0")).await;
    assert_eq!(code(&res), "stock.months_invalid");

    let res = admin.get(&format!("{base}/indicators")).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    assert_eq!(res.body["drugs"], 1);
    assert_eq!(res.body["below_minimum"], 1);
    assert_eq!(num(&res.body["stock_value"]), 2000.0);
    assert_eq!(num(&res.body["used_value"]), 18000.0);

    // Before any of it, there was nothing.
    let res = admin
        .get(&format!("{base}/stock?store_id={warehouse}&on=2020-01-01"))
        .await;
    assert_eq!(num(&res.body["items"][0]["quantity"]), 0.0, "{}", res.body);

    // A unit is served by one store at a time.
    let serve = |code: &str, name: &str, units: Value| {
        json!({ "code": code, "name": name, "kind": "dispensary", "serves_outpatient": code == "DEPO-RJ",
                "unit_ids": units })
    };
    let res = admin
        .post(
            &format!("{base}/stores"),
            serve("DEPO-RI", "Depo Rawat Inap", json!([ward])),
        )
        .await;
    assert_eq!(res.body["unit_ids"], json!([ward]), "{}", res.body);
    let res = admin
        .send(
            "PUT",
            &format!("{base}/stores/{depot}"),
            Some(serve("DEPO-RJ", "Depo Rawat Jalan", json!([ward]))),
            true,
        )
        .await;
    assert_eq!(res.body["unit_ids"], json!([ward]), "{}", res.body);
    let res = admin.get(&format!("{base}/stores")).await;
    let serving = res.body["items"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|s| s["unit_ids"] != json!([]))
        .count();
    assert_eq!(serving, 1);
}
