// SPDX-License-Identifier: AGPL-3.0-or-later
//! The shop: prices, members, sales paid at once and owed, and goods brought
//! back.
#![allow(clippy::unwrap_used)]

mod common;

use common::*;
use http::StatusCode;
use serde_json::{Value, json};
use sqlx::PgPool;

fn num(v: &Value) -> f64 {
    v.as_str().unwrap().parse().unwrap()
}

#[sqlx::test(migrator = "rosela_db::MIGRATOR")]
async fn goods_are_priced_sold_and_brought_back(pool: PgPool) {
    let (_app, router) = app(pool.clone()).await;
    let mut admin = Client::new(router);
    let f = setup_and_login(&mut admin).await;
    let mut keeper = user_with_role(&mut admin, &f, "toko", "logistics_officer").await;
    let mut nurse = user_with_role(&mut admin, &f, "perawat", "nurse").await;
    let supplies = format!("/api/v1/facilities/{f}/supplies");
    let shop = format!("/api/v1/facilities/{f}/shop");

    // Goods come in like the other supplies.
    let mut made = Vec::new();
    for (code, name) in [("RT-1", "Roti"), ("AM-1", "Air mineral")] {
        let item = post_ok(
            &mut keeper,
            &format!("{supplies}/items"),
            json!({ "domain": "shop", "code": code, "name": name, "unit": "buah",
                    "min_stock": "0", "is_active": true }),
        )
        .await;
        made.push(item["id"].as_str().unwrap().to_owned());
    }
    let (bread, water) = (made[0].clone(), made[1].clone());
    let documents = format!("{supplies}/documents");
    let grant = keeper
        .post(
            &documents,
            json!({ "domain": "shop", "kind": "grant", "lines": [
                { "item_id": bread, "quantity": "10", "unit_cost": "5001" },
                { "item_id": water, "quantity": "24", "unit_cost": "2000" }] }),
        )
        .await;
    assert_eq!(grant.status, StatusCode::CREATED, "{}", grant.body);
    // The store page does not sell.
    let wrong = keeper
        .post(
            &documents,
            json!({ "domain": "shop", "kind": "sale",
                    "lines": [{ "item_id": bread, "quantity": "1" }] }),
        )
        .await;
    assert_eq!(wrong.body["error"]["code"], "shop.sell_in_shop");

    // Prices: the markup, rounded up, or a price of its own.
    let refused = nurse.get(&format!("{shop}/items")).await;
    assert_eq!(refused.status, StatusCode::FORBIDDEN);
    let markup = keeper
        .send(
            "PUT",
            &format!("{shop}/markup"),
            Some(json!({ "markup_percent": "25" })),
            true,
        )
        .await;
    assert_eq!(markup.status, StatusCode::OK, "{}", markup.body);
    let priced = keeper
        .send(
            "PUT",
            &format!("{shop}/items/{water}/price"),
            Some(json!({ "sell_price": "3000" })),
            true,
        )
        .await;
    let price = |body: &Value, id: &str| {
        let items = body["items"].as_array().unwrap();
        num(&items.iter().find(|i| i["id"] == *id).unwrap()["price"])
    };
    assert_eq!(price(&priced.body, &bread), 6252.0, "{}", priced.body);
    assert_eq!(price(&priced.body, &water), 3000.0);
    let bad = keeper
        .send(
            "PUT",
            &format!("{shop}/markup"),
            Some(json!({ "markup_percent": "-1" })),
            true,
        )
        .await;
    assert_eq!(bad.body["error"]["code"], "shop.percent_invalid");

    // Paid at once; the total is what the buyer was told.
    let sales = format!("{shop}/sales");
    let sale = |total: &str| {
        json!({ "lines": [{ "item_id": bread, "quantity": "2" },
                          { "item_id": water, "quantity": "1" }],
                "method": "cash", "expected_total": total })
    };
    let changed = keeper.post(&sales, sale("15000")).await;
    assert_eq!(changed.body["error"]["code"], "billing.total_changed");
    let paid = keeper.post(&sales, sale("15504")).await;
    assert_eq!(paid.status, StatusCode::CREATED, "{}", paid.body);
    assert!(
        paid.body["sale"]["number"]
            .as_str()
            .unwrap()
            .starts_with("TK-")
    );
    assert_eq!(paid.body["sale"]["buyer_name"], "Umum");
    let too_many = keeper
        .post(
            &sales,
            json!({ "lines": [{ "item_id": bread, "quantity": "9" }],
                    "method": "cash", "expected_total": "56268" }),
        )
        .await;
    assert_eq!(too_many.body["error"]["code"], "stock.insufficient");
    // Only some may give a discount of their own.
    let mut cheaper = sale("15004");
    cheaper["discount"] = json!("500");
    let refused = keeper.post(&sales, cheaper).await;
    assert_eq!(refused.status, StatusCode::FORBIDDEN);

    // A member pays less and owes it.
    let member = keeper
        .post(
            &format!("{shop}/members"),
            json!({ "code": "a-1", "name": "Pegawai Contoh", "discount_percent": "10",
                    "is_active": true }),
        )
        .await;
    assert_eq!(member.status, StatusCode::CREATED, "{}", member.body);
    assert_eq!(member.body["code"], "A-1");
    let owed = keeper
        .post(
            &sales,
            json!({ "member_id": member.body["id"],
                    "lines": [{ "item_id": water, "quantity": "4" }],
                    "expected_total": "10800" }),
        )
        .await;
    assert_eq!(owed.status, StatusCode::CREATED, "{}", owed.body);
    assert_eq!(num(&owed.body["sale"]["owed"]), 10800.0);
    let receivables = admin
        .get(&format!(
            "/api/v1/facilities/{f}/receivables?kind=shop_sale"
        ))
        .await;
    assert_eq!(receivables.body["items"].as_array().unwrap().len(), 1);

    // Brought back: off what is owed, or paid back.
    let back = |id: &Value| format!("{sales}/{}/returns", id.as_str().unwrap());
    let res = keeper
        .post(
            &back(&owed.body["sale"]["id"]),
            json!({ "reason": "Kemasan rusak",
                    "lines": [{ "item_id": water, "quantity": "1" }] }),
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    assert_eq!(num(&res.body["sale"]["owed"]), 8100.0);
    assert_eq!(num(&res.body["returns"][0]["refund"]), 0.0);
    let line = json!([{ "item_id": bread, "quantity": "1" }]);
    let path = back(&paid.body["sale"]["id"]);
    let how = keeper
        .post(&path, json!({ "reason": "Salah beli", "lines": line }))
        .await;
    assert_eq!(how.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", how.body);
    let res = keeper
        .post(
            &path,
            json!({ "reason": "Salah beli", "lines": line, "method": "cash" }),
        )
        .await;
    assert_eq!(
        num(&res.body["returns"][0]["refund"]),
        6252.0,
        "{}",
        res.body
    );
    let more = keeper
        .post(
            &path,
            json!({ "reason": "Salah beli", "method": "cash",
                    "lines": [{ "item_id": bread, "quantity": "2" }] }),
        )
        .await;
    assert_eq!(more.body["error"]["code"], "pharmacy.more_than_sold");

    // The stock, the list and the money agree.
    let shelf = keeper.get(&format!("{shop}/items")).await;
    let left = |id: &str| {
        let items = shelf.body["items"].as_array().unwrap();
        num(&items.iter().find(|i| i["id"] == *id).unwrap()["quantity"])
    };
    assert_eq!((left(&bread), left(&water)), (9.0, 20.0));
    let listed = keeper.get(&sales).await;
    assert_eq!(listed.body["items"].as_array().unwrap().len(), 2);
    let cash: Vec<(String,)> = sqlx::query_as(
        "SELECT sum(amount)::text FROM billing.cash_event WHERE source = 'shop_sale'",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    assert_eq!(cash[0].0, "9252.00");
}
