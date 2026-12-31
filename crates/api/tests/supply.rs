// SPDX-License-Identifier: AGPL-3.0-or-later
//! Supplies: a unit's request until it is issued, a purchase from proposal
//! to receipt, average cost, counts and who may do what.
#![allow(clippy::unwrap_used)]

mod common;

use common::*;
use http::StatusCode;
use serde_json::{Value, json};
use sqlx::PgPool;

async fn item(admin: &mut Client, base: &str, code: &str, name: &str) -> String {
    let res = admin
        .post(
            &format!("{base}/items"),
            json!({ "domain": "general", "code": code, "name": name, "unit": "rim",
                    "kind": "ATK", "min_stock": "5", "is_active": true }),
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.body);
    id(&res)
}

fn document(kind: &str, lines: Value, more: Value) -> Value {
    let mut d = json!({ "domain": "general", "kind": kind, "lines": lines });
    d.as_object_mut()
        .unwrap()
        .extend(more.as_object().unwrap().clone());
    d
}

#[sqlx::test(migrator = "rosela_db::MIGRATOR")]
async fn goods_are_bought_asked_for_issued_and_counted(pool: PgPool) {
    let (_app, router) = app(pool.clone()).await;
    let mut admin = Client::new(router);
    let f = setup_and_login(&mut admin).await;
    let (unit, _, _) = clinic(&mut admin, &pool, &f, 5).await;
    let mut store = user_with_role(&mut admin, &f, "logistik", "logistics_officer").await;
    let mut nurse = user_with_role(&mut admin, &f, "perawat", "nurse").await;
    let base = format!("/api/v1/facilities/{f}/supplies");
    let documents = format!("{base}/documents");
    let paper = item(&mut store, &base, "atk-001", "Kertas HVS A4").await;
    let supplier = id(&admin
        .post(
            &format!("/api/v1/facilities/{f}/pharmacy/suppliers"),
            json!({ "code": "SUP-1", "name": "Toko Contoh", "is_active": true }),
        )
        .await);

    // Bought: proposal, decision, order, two receipts.
    let line = |q: i32, cost: i32| json!([{ "item_id": paper, "quantity": q.to_string(), "unit_cost": cost.to_string() }]);
    let proposal = store
        .post(&documents, document("proposal", line(20, 50000), json!({})))
        .await;
    assert_eq!(proposal.status, StatusCode::CREATED, "{}", proposal.body);
    assert_eq!(proposal.body["status"], "submitted");
    assert_eq!(proposal.body["total"], "1000000.00");
    let proposal_path = format!("{documents}/{}", id(&proposal));
    let order_of = |source: &str| json!({ "supplier_id": supplier, "source_id": source });
    let early = store
        .post(
            &documents,
            document("order", line(20, 50000), order_of(&id(&proposal))),
        )
        .await;
    assert_eq!(early.body["error"]["code"], "supply.source_invalid");
    let decide = format!("{proposal_path}/decide");
    let refused = store.post(&decide, json!({ "approve": true })).await;
    assert_eq!(refused.status, StatusCode::FORBIDDEN);
    let granted = admin
        .post(
            &decide,
            json!({ "approve": true, "lines": [
                { "line_id": proposal.body["lines"][0]["id"], "approved": "15" }] }),
        )
        .await;
    assert_eq!(granted.body["status"], "approved", "{}", granted.body);
    assert_eq!(granted.body["total"], "750000.00");
    let again = admin
        .post(&decide, json!({ "approve": false, "note": "x" }))
        .await;
    assert_eq!(again.body["error"]["code"], "supply.already_decided");

    let order = store
        .post(
            &documents,
            document("order", line(15, 50000), order_of(&id(&proposal))),
        )
        .await;
    assert_eq!(order.body["status"], "open", "{}", order.body);
    assert_eq!(admin.get(&proposal_path).await.body["status"], "done");
    let order_path = format!("{documents}/{}", id(&order));
    for (quantity, cost, status) in [(10, 50000, "open"), (5, 56000, "done")] {
        let mut more = order_of(&id(&order));
        more["reference_no"] = json!("INV-1");
        let res = store
            .post(&documents, document("receipt", line(quantity, cost), more))
            .await;
        assert_eq!(res.status, StatusCode::CREATED, "{}", res.body);
        assert_eq!(store.get(&order_path).await.body["status"], status);
        // Someone else checks what came in, once.
        let check = format!("{documents}/{}/check", id(&res));
        let own = store.post(&check, json!({})).await;
        assert_ne!(own.status, StatusCode::OK);
        let checked = admin.post(&check, json!({ "note": "Sesuai" })).await;
        assert_eq!(checked.status, StatusCode::OK, "{}", checked.body);
        assert_eq!(checked.body["status"], "done");
        assert_eq!(checked.body["decision_note"], "Sesuai");
        let again = admin.post(&check, json!({})).await;
        assert_eq!(again.body["error"]["code"], "supply.already_decided");
    }
    let stock = store.get(&format!("{base}/items?domain=general")).await;
    assert_eq!(stock.body["items"][0]["quantity"], "15.00");
    assert_eq!(stock.body["items"][0]["unit_cost"], "52000.00");

    // Asked for by a unit and handed out.
    let request = nurse
        .post(
            &documents,
            document(
                "request",
                json!([{ "item_id": paper, "quantity": "4" }]),
                json!({ "unit_id": unit, "urgent": true }),
            ),
        )
        .await;
    assert_eq!(request.status, StatusCode::CREATED, "{}", request.body);
    let taken = nurse
        .post(
            &documents,
            document(
                "issue",
                json!([{ "item_id": paper, "quantity": "4" }]),
                json!({ "unit_id": unit }),
            ),
        )
        .await;
    assert_eq!(taken.status, StatusCode::FORBIDDEN);
    admin
        .post(
            &format!("{documents}/{}/decide", id(&request)),
            json!({ "approve": true }),
        )
        .await;
    let issue = |quantity: i32| {
        document(
            "issue",
            json!([{ "item_id": paper, "quantity": quantity.to_string() }]),
            json!({ "unit_id": unit, "source_id": id(&request) }),
        )
    };
    let too_much = store.post(&documents, issue(16)).await;
    assert_eq!(too_much.body["error"]["code"], "stock.insufficient");
    let res = store.post(&documents, issue(4)).await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.body);
    assert_eq!(res.body["total"], "208000.00");

    // The nurse sees the own request, now done, and nothing else.
    let own = nurse.get(&documents).await;
    assert_eq!(own.body["items"].as_array().unwrap().len(), 1);
    assert_eq!(own.body["items"][0]["status"], "done");
    assert_eq!(nurse.get(&order_path).await.status, StatusCode::NOT_FOUND);

    // Counted: one is missing.
    let counted = store
        .post(
            &documents,
            document(
                "count",
                json!([{ "item_id": paper, "quantity": "10" }]),
                json!({ "note": "Opname akhir tahun" }),
            ),
        )
        .await;
    assert_eq!(counted.body["lines"][0]["before"], "11.00");
    let card = store.get(&format!("{base}/items/{paper}/movements")).await;
    let balances: Vec<_> = card.body["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| m["balance_after"].clone())
        .collect();
    assert_eq!(balances, ["10.00", "11.00", "15.00", "10.00"]);
    assert_eq!(card.body["items"][0]["quantity"], "-1.00");
}

#[sqlx::test(migrator = "rosela_db::MIGRATOR")]
async fn wrong_documents_are_refused(pool: PgPool) {
    let (_app, router) = app(pool.clone()).await;
    let mut admin = Client::new(router);
    let f = setup_and_login(&mut admin).await;
    let base = format!("/api/v1/facilities/{f}/supplies");
    let documents = format!("{base}/documents");
    let paper = item(&mut admin, &base, "ATK-001", "Kertas HVS A4").await;
    let one = json!([{ "item_id": paper, "quantity": "1" }]);
    for (body, code) in [
        (
            document("request", one.clone(), json!({})),
            "common.required",
        ),
        (
            document("receipt", one.clone(), json!({})),
            "common.required",
        ),
        (
            document("grant", json!([]), json!({})),
            "stock.items_required",
        ),
        (
            document(
                "grant",
                json!([{ "item_id": paper, "quantity": "0" }]),
                json!({}),
            ),
            "stock.quantity_invalid",
        ),
        (
            document(
                "grant",
                json!([{ "item_id": paper, "quantity": "1" }, { "item_id": paper, "quantity": "1" }]),
                json!({}),
            ),
            "stock.duplicate_line",
        ),
        (
            document("grant", one.clone(), json!({ "domain": "pharmacy" })),
            "supply.drugs_elsewhere",
        ),
        (
            document("grant", one.clone(), json!({ "domain": "kitchen" })),
            "supply.item_not_found",
        ),
    ] {
        let res = admin.post(&documents, body.clone()).await;
        assert_eq!(res.body["error"]["code"], code, "{body}: {}", res.body);
    }
    // A cancelled proposal cannot be decided on any more.
    let proposal = admin
        .post(&documents, document("proposal", one, json!({})))
        .await;
    let path = format!("{documents}/{}", id(&proposal));
    let res = admin
        .post(&format!("{path}/close"), json!({ "cancel": true }))
        .await;
    assert_eq!(res.body["status"], "cancelled");
    let res = admin
        .post(&format!("{path}/decide"), json!({ "approve": true }))
        .await;
    assert_eq!(res.body["error"]["code"], "supply.already_decided");
}
