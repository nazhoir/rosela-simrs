// SPDX-License-Identifier: AGPL-3.0-or-later
//! Equipment: registering, moving, lending, and the work done on it.
#![allow(clippy::unwrap_used)]

mod common;

use common::*;
use http::StatusCode;
use serde_json::{Value, json};
use sqlx::PgPool;

fn piece(number: &str, more: Value) -> Value {
    let mut a = json!({
        "number": number, "name": "Infus pump", "kind": "medical", "source": "purchase",
        "condition": "good"
    });
    a.as_object_mut()
        .unwrap()
        .extend(more.as_object().unwrap().clone());
    a
}

#[sqlx::test(migrator = "rosela_db::MIGRATOR")]
async fn a_piece_is_moved_lent_and_retired(pool: PgPool) {
    let (_app, router) = app(pool.clone()).await;
    let mut admin = Client::new(router);
    let f = setup_and_login(&mut admin).await;
    let (unit, _, _) = clinic(&mut admin, &pool, &f, 5).await;
    let mut store = user_with_role(&mut admin, &f, "logistik", "logistics_officer").await;
    let assets = format!("/api/v1/facilities/{f}/assets");

    let made = store
        .post(
            &assets,
            piece(
                "INV-001",
                json!({ "price": "12500000", "acquired_on": "2025-06-01" }),
            ),
        )
        .await;
    assert_eq!(made.status, StatusCode::CREATED, "{}", made.body);
    let twice = store.post(&assets, piece("INV-001", json!({}))).await;
    assert_eq!(twice.status, StatusCode::CONFLICT);
    let one = format!("{assets}/{}", id(&made));
    let movements = format!("{one}/movements");

    let res = store
        .post(
            &movements,
            json!({ "kind": "move", "unit_id": unit, "place": "Ruang 2" }),
        )
        .await;
    assert_eq!(res.body["status"], "in_use", "{}", res.body);
    assert_eq!(res.body["place"], "Ruang 2");
    let nobody = store.post(&movements, json!({ "kind": "lend" })).await;
    assert_eq!(nobody.status, StatusCode::UNPROCESSABLE_ENTITY);
    let lent = json!({ "kind": "lend", "borrower": "Puskesmas Contoh", "due_back": "2027-01-15" });
    let res = store.post(&movements, lent.clone()).await;
    assert_eq!(res.body["status"], "lent");
    let again = store.post(&movements, lent).await;
    assert_eq!(again.body["error"]["code"], "asset.status_conflict");
    // Changing what is known does not touch its place or status.
    let res = store
        .send(
            "PUT",
            &one,
            Some(piece("INV-001", json!({ "brand": "Contoh" }))),
            true,
        )
        .await;
    assert_eq!(res.body["status"], "lent", "{}", res.body);
    assert_eq!(res.body["place"], "Ruang 2");
    let res = store.post(&movements, json!({ "kind": "return" })).await;
    assert_eq!(res.body["status"], "stored");
    let res = store
        .post(&movements, json!({ "kind": "retire", "note": "Dijual" }))
        .await;
    assert_eq!(res.body["status"], "retired");
    assert_eq!(res.body["movements"].as_array().unwrap().len(), 4);

    let changed = sqlx::query("UPDATE asset.movement SET note = 'x'")
        .execute(&pool)
        .await;
    // The owner may; the role of the server has no right to.
    assert!(changed.is_ok());
    let allowed: bool = sqlx::query_scalar(
        "SELECT has_table_privilege('rosela_runtime', 'asset.movement', 'UPDATE')",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert!(!allowed);
}

#[sqlx::test(migrator = "rosela_db::MIGRATOR")]
async fn work_is_asked_for_done_and_sets_the_next_round(pool: PgPool) {
    let (_app, router) = app(pool.clone()).await;
    let mut admin = Client::new(router);
    let f = setup_and_login(&mut admin).await;
    let mut nurse = user_with_role(&mut admin, &f, "perawat", "nurse").await;
    let mut cashier = user_with_role(&mut admin, &f, "kasir", "cashier").await;
    let mut technician = user_with_role(&mut admin, &f, "teknisi", "technician").await;
    let assets = format!("/api/v1/facilities/{f}/assets");
    let work = format!("/api/v1/facilities/{f}/asset-work");
    let pump = id(&admin
        .post(
            &assets,
            piece("INV-001", json!({ "maintenance_months": 6 })),
        )
        .await);
    let set = id(&admin
        .post(
            &assets,
            piece(
                "SET-01",
                json!({ "name": "Set bedah minor", "kind": "instrument_set", "sterile_days": 30 }),
            ),
        )
        .await);

    let roof = nurse
        .post(&work, json!({ "kind": "repair", "description": "Bocor" }))
        .await;
    assert_eq!(roof.status, StatusCode::UNPROCESSABLE_ENTITY);
    let roof = nurse
        .post(
            &work,
            json!({ "kind": "repair", "subject": "Atap ruang tunggu", "description": "Bocor", "urgent": true }),
        )
        .await;
    assert_eq!(roof.status, StatusCode::CREATED, "{}", roof.body);
    assert_eq!(roof.body["subject"], "Atap ruang tunggu");
    // Units follow their own reports; technicians see all.
    assert_eq!(cashier.get(&work).await.body["items"], json!([]));
    assert_eq!(
        nurse.get(&work).await.body["items"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    let step = format!("{work}/{}", id(&roof));
    assert_eq!(
        nurse
            .post(&step, json!({ "status": "in_progress" }))
            .await
            .status,
        StatusCode::FORBIDDEN
    );
    let res = technician
        .post(&step, json!({ "status": "in_progress" }))
        .await;
    assert_eq!(res.body["status"], "in_progress", "{}", res.body);
    let bare = technician.post(&step, json!({ "status": "done" })).await;
    assert_eq!(bare.status, StatusCode::UNPROCESSABLE_ENTITY);
    let res = technician
        .post(
            &step,
            json!({ "status": "done", "outside": true, "done_by": "CV Contoh", "cost": "750000",
                    "result": "Talang diganti" }),
        )
        .await;
    assert_eq!(res.body["status"], "done", "{}", res.body);
    let res = technician
        .post(&step, json!({ "status": "cancelled" }))
        .await;
    assert_eq!(res.body["error"]["code"], "asset.work_finished");

    // Maintenance sets the next date and the state of the piece.
    let round = technician
        .post(
            &work,
            json!({ "kind": "maintenance", "asset_id": pump, "description": "Rutin" }),
        )
        .await;
    let done = json!({ "status": "done", "done_by": "Teknisi", "result": "Baik",
                       "condition": "minor_damage" });
    technician
        .post(&format!("{work}/{}", id(&round)), done.clone())
        .await;
    let res = technician.get(&format!("{assets}/{pump}")).await;
    assert_eq!(res.body["condition"], "minor_damage");
    let due: bool = sqlx::query_scalar(
        "SELECT maintenance_due = ((now() AT TIME ZONE 'Asia/Jakarta')::date + interval '6 months')::date
         FROM asset.asset WHERE number = 'INV-001'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert!(due);

    // Only instrument sets are sterilized.
    let wrong = nurse
        .post(
            &work,
            json!({ "kind": "sterilization", "asset_id": pump, "description": "x" }),
        )
        .await;
    assert_eq!(wrong.body["error"]["code"], "asset.set_required");
    let sent = nurse
        .post(
            &work,
            json!({ "kind": "sterilization", "asset_id": set, "description": "Pasca tindakan" }),
        )
        .await;
    technician
        .post(&format!("{work}/{}", id(&sent)), done)
        .await;
    let res = technician.get(&format!("{assets}/{set}")).await;
    assert!(res.body["sterile_until"].is_string(), "{}", res.body);
    assert!(res.body["maintenance_due"].is_null());
}
