// SPDX-License-Identifier: AGPL-3.0-or-later
//! The letter archive and the car park. All data here is made up.
#![allow(clippy::unwrap_used)]

mod common;

use common::*;
use http::StatusCode;
use serde_json::{Value, json};
use sqlx::PgPool;

fn error(res: &Res) -> &Value {
    &res.body["error"]["code"]
}

fn letter(direction: &str, on: &str) -> Value {
    json!({ "direction": direction, "letter_no": "005/CTH/2026", "letter_on": on,
            "handled_on": on, "sender": "Dinas Contoh", "recipient": "Klinik Contoh",
            "subject": "Undangan rapat", "secrecy": "ordinary", "urgency": "soon",
            "status": "new", "room": "Tata usaha" })
}

#[sqlx::test(migrator = "rosela_db::MIGRATOR")]
async fn letters_are_filed_answered_and_kept_secret(pool: PgPool) {
    let (_app, router) = app(pool.clone()).await;
    let mut admin = Client::new(router);
    let f = setup_and_login(&mut admin).await;
    let mut reader = user_with_role(&mut admin, &f, "kasir", "cashier").await;
    let letters = format!("/api/v1/facilities/{f}/letters");
    let res = reader.get(&letters).await;
    assert_eq!(res.status, StatusCode::FORBIDDEN);
    sqlx::query(
        "INSERT INTO iam.role_permission (role_id, permission_code)
         SELECT id, 'office.letter.read' FROM iam.role WHERE code = 'cashier'",
    )
    .execute(&pool)
    .await
    .unwrap();

    let mut body = letter("incoming", "2020-03-02");
    body["reply_by"] = json!("2020-03-09");
    let came = post_ok(&mut admin, &letters, body.clone()).await;
    let mut late = body.clone();
    late["letter_on"] = json!("2020-03-03");
    let res = admin.post(&letters, late).await;
    assert_eq!(error(&res), "office.letter_after_handled");
    let mut secret = body.clone();
    secret["secrecy"] = json!("confidential");
    secret["room"] = json!("Ruang direktur");
    let secret = post_ok(&mut admin, &letters, secret).await;
    assert_ne!(came["number"], secret["number"]);

    // A word is looked for in all years; a secret letter shows nowhere.
    let count = |res: &Res| res.body["items"].as_array().unwrap().len();
    assert_eq!(count(&admin.get(&format!("{letters}?q=undangan")).await), 2);
    assert_eq!(
        count(&reader.get(&format!("{letters}?q=undangan")).await),
        1
    );
    assert_eq!(count(&admin.get(&letters).await), 0, "this month only");
    let words = reader.get(&format!("{letters}/words")).await;
    assert_eq!(words.body["room"], json!(["Tata usaha"]));

    // The answer is a letter the other way, and its day is the day of it.
    let owed = format!("{letters}?unanswered=true");
    assert_eq!(count(&reader.get(&owed).await), 1);
    let at = |l: &Value| format!("{letters}/{}", l["id"].as_str().unwrap());
    body["reply_id"] = secret["id"].clone();
    let res = admin
        .send("PUT", &at(&came), Some(body.clone()), true)
        .await;
    assert_eq!(error(&res), "office.reply_invalid");
    let sent = post_ok(&mut admin, &letters, letter("outgoing", "2020-03-05")).await;
    body["reply_id"] = sent["id"].clone();
    let res = admin
        .send("PUT", &at(&came), Some(body.clone()), true)
        .await;
    assert_eq!(res.body["replied_on"], "2020-03-05", "{}", res.body);
    assert_eq!(res.body["number"], came["number"]);
    assert_eq!(count(&reader.get(&owed).await), 0);
    let res = reader.send("PUT", &at(&came), Some(body), true).await;
    assert_eq!(res.status, StatusCode::FORBIDDEN);

    // A scan: a picture, not just anything, and secret with its letter.
    let scan = format!("{}/scan", at(&secret));
    let text = json!({ "content": "aGFsbw==" });
    let res = admin.send("PUT", &scan, Some(text), true).await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", res.body);
    let res = admin.get(&scan).await;
    assert_eq!(error(&res), "office.no_scan");
    let png = json!({ "content": "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==" });
    let res = admin.send("PUT", &scan, Some(png), true).await;
    assert_eq!(res.body["media_type"], "image/png", "{}", res.body);
    let res = reader.get(&scan).await;
    assert_eq!(error(&res), "office.letter_not_found");

    let res = admin
        .post(
            &format!("{}/remove", at(&came)),
            json!({ "reason": "Ganda" }),
        )
        .await;
    assert_eq!(res.status, StatusCode::NO_CONTENT, "{}", res.body);
    assert_eq!(
        count(&reader.get(&format!("{letters}?q=undangan")).await),
        1
    );
}

#[sqlx::test(migrator = "rosela_db::MIGRATOR")]
async fn vehicles_pay_for_every_hour_that_began(pool: PgPool) {
    let (_app, router) = app(pool.clone()).await;
    let mut admin = Client::new(router);
    let f = setup_and_login(&mut admin).await;
    let parking = format!("/api/v1/facilities/{f}/parking");
    let rate = json!({ "name": "Motor", "unit": "hour", "price": "2000" });
    let made = post_ok(&mut admin, &format!("{parking}/rates"), rate.clone()).await;
    let res = admin.post(&format!("{parking}/rates"), rate).await;
    assert_eq!(error(&res), "office.rate_exists");
    let card = json!({ "number": "01", "barcode": "X-0001" });
    post_ok(&mut admin, &format!("{parking}/cards"), card.clone()).await;
    let res = admin.post(&format!("{parking}/cards"), card).await;
    assert_eq!(error(&res), "office.card_exists");

    let stays = format!("{parking}/stays");
    let enter =
        |plate: &str, card: Value| json!({ "plate": plate, "rate_id": made["id"], "card": card });
    let res = admin.post(&stays, enter("ab 1", json!("99"))).await;
    assert_eq!(error(&res), "office.card_not_found");
    let stay = post_ok(&mut admin, &stays, enter("ab 1234 cd", json!("x-0001"))).await;
    assert_eq!(stay["plate"], "AB1234CD");
    assert_eq!(stay["amount"], "2000.00");
    // Neither the card nor the vehicle can be inside twice.
    for (plate, card) in [("AB9", json!("01")), ("AB 1234 CD", Value::Null)] {
        let res = admin.post(&stays, enter(plate, card)).await;
        assert_eq!(error(&res), "office.already_inside", "{plate}");
    }
    sqlx::query("UPDATE office.parking_stay SET entered_at = now() - interval '130 minutes'")
        .execute(&pool)
        .await
        .unwrap();
    // A new price is for who comes in from now on.
    let dearer = json!({ "name": "Motor", "unit": "hour", "price": "5000" });
    let res = admin
        .send(
            "PUT",
            &format!("{parking}/rates/{}", made["id"].as_str().unwrap()),
            Some(dearer),
            true,
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    for code in ["01", "X-0001", "ab1234cd", stay["number"].as_str().unwrap()] {
        let res = admin.get(&format!("{stays}?inside=true&code={code}")).await;
        assert_eq!(
            res.body["items"][0]["amount"], "6000.00",
            "{code}: {}",
            res.body
        );
    }
    let leave = format!("{stays}/{}/leave", stay["id"].as_str().unwrap());
    let res = admin.post(&leave, json!({})).await;
    assert_eq!(res.body["amount"], "6000.00", "{}", res.body);
    assert_eq!(res.body["units"], 3);
    let res = admin.post(&leave, json!({})).await;
    assert_eq!(error(&res), "office.left_already");
    let res = admin.get(&stays).await;
    assert_eq!(res.body["items"].as_array().unwrap().len(), 1);
    // The card is free again.
    post_ok(&mut admin, &stays, enter("AB 5", json!("01"))).await;
}
