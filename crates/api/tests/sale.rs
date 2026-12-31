// SPDX-License-Identifier: AGPL-3.0-or-later
//! Drugs sold without a visit: prices and fees, what may not be sold over
//! the counter, sales paid at once and owed, and what buyers bring back.
//! All data here is made up.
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

#[sqlx::test(migrator = "rosela_db::MIGRATOR")]
async fn drugs_are_sold_and_taken_back(pool: PgPool) {
    let (_app, router) = app(pool.clone()).await;
    let mut admin = Client::new(router);
    let f = setup_and_login(&mut admin).await;
    let (_, depot, supplier, para) = store_setup(&mut admin, &f).await;
    let base = format!("/api/v1/facilities/{f}/pharmacy");
    let mut pharmacist = user_with_role(&mut admin, &f, "apoteker", "pharmacist").await;
    let mut nurse = user_with_role(&mut admin, &f, "perawat", "nurse").await;
    let mut accountant = user_with_role(&mut admin, &f, "keuangan", "accountant").await;

    let mut drug = async |code: &str, class: &str| {
        post_ok(
            &mut admin,
            &format!("/api/v1/facilities/{f}/drugs"),
            json!({ "code": code, "name": code, "form": "tablet", "unit": "tablet",
                    "price": "1000", "drug_class": class }),
        )
        .await["id"]
            .clone()
    };
    let amox = drug("AMOX", "prescription").await;
    let morphine = drug("MORF", "narcotic").await;
    let stock = |drug: &Value, batch: &str, expiry: &str, quantity: &str| {
        json!({ "drug_id": drug, "batch_no": batch, "expiry_date": expiry, "quantity": quantity,
                "unit_cost": "200" })
    };
    let para = json!(para);
    post_ok(
        &mut admin,
        &format!("{base}/receipts"),
        json!({ "store_id": depot, "supplier_id": supplier, "invoice_no": "INV-1",
                "invoice_date": "2026-01-02",
                "items": [stock(&para, "P1", "2098-01-31", "10"),
                          stock(&para, "P2", "2099-01-31", "50"),
                          stock(&amox, "A1", "2099-01-31", "30"),
                          stock(&morphine, "M1", "2099-01-31", "10")] }),
    )
    .await;
    let res = admin
        .send(
            "PUT",
            &format!("{base}/pricing"),
            Some(
                json!({ "round_to": "0", "packaging_fee": "500", "service_fee": "1000",
                         "rules": [{ "care": "sale", "basis": "cost", "percent": "100" }] }),
            ),
            true,
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);

    let sales = format!("{base}/sales");
    let otc = |items: Value, total: &str| {
        json!({ "kind": "otc", "store_id": depot, "buyer_name": "Bu Contoh", "items": items,
                "expected_total": total, "method": "cash" })
    };
    let twelve = json!([{ "drug_id": para, "quantity": "12", "instructions": "3 x 1" }]);
    let res = nurse.post(&sales, otc(twelve.clone(), "4800")).await;
    assert_eq!(res.status, StatusCode::FORBIDDEN);

    // The price: what the facility paid, doubled. No fees over the counter.
    let ask =
        |kind: &str, items: &Value| json!({ "kind": kind, "store_id": depot, "items": items });
    let res = pharmacist
        .post(&format!("{sales}/quote"), ask("otc", &twelve))
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    assert_eq!(num(&res.body["items_total"]), 4800.0);
    assert_eq!(num(&res.body["service_fee"]), 0.0);
    assert_eq!(num(&res.body["items"][0]["available"]), 60.0);

    // Narcotics never go without a prescription, others with a reason.
    let one = |drug: &Value| json!([{ "drug_id": drug, "quantity": "1" }]);
    let res = pharmacist.post(&sales, otc(one(&morphine), "400")).await;
    assert_eq!(code(&res), "pharmacy.needs_prescription");
    let res = pharmacist.post(&sales, otc(one(&amox), "400")).await;
    assert_eq!(code(&res), "pharmacy.needs_reason");
    let res = pharmacist.post(&sales, otc(twelve.clone(), "4000")).await;
    assert_eq!(code(&res), "billing.total_changed");

    // The oldest batch goes first: 10 of P1 and 2 of P2.
    let res = pharmacist.post(&sales, otc(twelve, "4800")).await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.body);
    assert!(
        res.body["sale"]["number"]
            .as_str()
            .unwrap()
            .starts_with("JB-")
    );
    assert_eq!(res.body["items"][0]["batches"].as_array().unwrap().len(), 2);
    let first = res.body["sale"]["id"].as_str().unwrap().to_owned();
    let line = res.body["items"][0]["id"].clone();
    let back = |quantity: &str, method: Value| {
        json!({ "reason": "Salah beli", "method": method,
                "items": [{ "sale_item_id": line, "quantity": quantity }] })
    };
    let returns = format!("{sales}/{first}/returns");
    let res = pharmacist.post(&returns, back("13", json!("cash"))).await;
    assert_eq!(code(&res), "pharmacy.more_than_sold");
    let res = pharmacist.post(&returns, back("5", Value::Null)).await;
    assert_eq!(code(&res), "common.required");
    let res = pharmacist.post(&returns, back("5", json!("cash"))).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    assert_eq!(num(&res.body["returns"][0]["refund"]), 2000.0);
    assert_eq!(num(&res.body["items"][0]["returned"]), 5.0);

    // The cashier's shift counts both: 4.800 in, 2.000 out.
    let left: (String,) = sqlx::query_as(
        "SELECT sum(amount)::text FROM billing.cash_event WHERE source = 'drug_sale'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(left.0, "2800.00");

    // An outside prescription that stays owed: the mixed drugs are one
    // label, so two labels at 1.500, and 5.000 for compounding.
    let rx = |total: &str, discount: &str| {
        json!({ "kind": "outside_prescription", "store_id": depot, "buyer_name": "Pak Contoh",
                "prescriber": "dr. Luar Contoh", "prescription_no": "R/12",
                "items": [{ "drug_id": amox, "quantity": "10" },
                          { "drug_id": para, "quantity": "5", "compound": "Puyer" },
                          { "drug_id": morphine, "quantity": "1", "compound": "Puyer" }],
                "compounding_fee": "5000", "discount": discount, "expected_total": total })
    };
    let res = pharmacist.post(&sales, rx("13400", "1000")).await;
    assert_eq!(res.status, StatusCode::FORBIDDEN);
    let res = admin.post(&sales, rx("13400", "1000")).await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.body);
    let second = res.body["sale"]["id"].as_str().unwrap().to_owned();
    assert_eq!(num(&res.body["service_fee"]), 3000.0);
    assert_eq!(num(&res.body["sale"]["owed"]), 13400.0);
    let owed = res.body["receivable_number"].as_str().unwrap().to_owned();
    let items = res.body["items"].as_array().unwrap().clone();
    let returns = format!("{sales}/{second}/returns");
    let some = |item: &Value, quantity: &str| {
        json!({ "reason": "Tidak jadi", "items": [{ "sale_item_id": item["id"],
                "quantity": quantity }] })
    };
    let res = pharmacist.post(&returns, some(&items[1], "1")).await;
    assert_eq!(code(&res), "pharmacy.compound_not_returned");
    // 10 x 400 less its part of the discount (1.000 of 6.400) = 3.375.
    let res = pharmacist.post(&returns, some(&items[0], "10")).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    assert_eq!(num(&res.body["returns"][0]["refund"]), 0.0);
    assert_eq!(num(&res.body["sale"]["owed"]), 13400.0 - 3375.0);
    let res = admin
        .get(&format!(
            "/api/v1/facilities/{f}/receivables?kind=drug_sale"
        ))
        .await;
    assert_eq!(
        res.body["items"][0]["number"],
        owed.as_str(),
        "{}",
        res.body
    );
    assert_eq!(num(&res.body["items"][0]["amount"]), 10025.0);

    // The stock: 60 - 12 + 5 - 5 paracetamol, amoxicillin as before.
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
        (left("PARA-500"), left("AMOX"), left("MORF")),
        (48.0, 30.0, 9.0)
    );

    // Finance sees the sales, and what they earned.
    let res = accountant.get(&format!("{sales}?q=contoh")).await;
    assert_eq!(
        res.body["items"].as_array().unwrap().len(),
        2,
        "{}",
        res.body
    );
    let res = accountant
        .post(
            &sales,
            otc(json!([{ "drug_id": para, "quantity": "1" }]), "400"),
        )
        .await;
    assert_eq!(res.status, StatusCode::FORBIDDEN);
}
