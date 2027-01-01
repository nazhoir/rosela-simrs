// SPDX-License-Identifier: AGPL-3.0-or-later
//! Paper medical record folders. All data here is made up.
#![allow(clippy::unwrap_used)]

mod common;

use common::*;
use http::StatusCode;
use serde_json::{Value, json};
use sqlx::PgPool;

fn error(res: &Res) -> &Value {
    &res.body["error"]["code"]
}

fn items(res: &Res) -> &Vec<Value> {
    res.body["items"]
        .as_array()
        .unwrap_or_else(|| panic!("{}", res.body))
}

/// A patient with a visit today; gives patient, visit and unit.
async fn visit(
    c: &mut Client,
    f: &str,
    nik: &str,
    name: &str,
    at: &(String, String, String),
) -> (String, String) {
    let base = format!("/api/v1/facilities/{f}");
    let patient = post_ok(c, &format!("{base}/patients"), patient_body(nik, name)).await;
    let patient = patient["id"].as_str().unwrap().to_owned();
    let v = post_ok(
        c,
        &format!("{base}/visits"),
        json!({ "patient_id": patient, "unit_id": at.0, "schedule_id": at.2, "payer": "self_pay" }),
    )
    .await;
    let id = v["id"].as_str().unwrap_or_else(|| panic!("{v}")).to_owned();
    (patient, id)
}

#[sqlx::test(migrator = "rosela_db::MIGRATOR")]
async fn a_folder_goes_to_the_clinic_and_back(pool: PgPool) {
    let (_app, router) = app(pool.clone()).await;
    let mut admin = Client::new(router);
    let f = setup_and_login(&mut admin).await;
    let at = clinic(&mut admin, &pool, &f, 20).await;
    let (patient, v) = visit(&mut admin, &f, "3174012345678901", "Pasien Berkas", &at).await;
    let mut cashier = user_with_role(&mut admin, &f, "kasir", "cashier").await;
    let mut desk = user_with_role(&mut admin, &f, "arsip", "records_officer").await;
    let base = format!("/api/v1/facilities/{f}/paper-records");
    let res = cashier.get(&format!("{base}/visits")).await;
    assert_eq!(res.status, StatusCode::FORBIDDEN);

    sqlx::query("UPDATE visit.visit SET registered_at = now() - interval '12 minutes'")
        .execute(&pool)
        .await
        .unwrap();
    let waiting = desk.get(&format!("{base}/visits?state=waiting")).await;
    assert_eq!(items(&waiting)[0]["next"], json!(["sent", "missing"]));
    let moves = format!("{base}/visits/{v}/moves");
    let res = desk.post(&moves, json!({ "kind": "received" })).await;
    assert_eq!(error(&res), "filing.move_not_possible");
    let sent = desk.post(&moves, json!({ "kind": "sent" })).await;
    assert_eq!(sent.body["prepare_minutes"], 12, "{}", sent.body);
    assert_eq!(
        sent.body["folder_status"], "active",
        "registered on the way"
    );

    // The wrong button: taken back, and the way goes on from before.
    desk.post(&moves, json!({ "kind": "missing" })).await;
    let back = desk.post(&format!("{moves}/undo"), json!({})).await;
    assert_eq!(back.body["last_move"], "sent", "{}", back.body);
    desk.post(&moves, json!({ "kind": "received" })).await;

    // Away for a visit, it cannot be lent.
    let today: String = sqlx::query_scalar("SELECT visit_date::text FROM visit.visit")
        .fetch_one(&pool)
        .await
        .unwrap();
    let loan = json!({ "patient_id": patient, "borrower": "dr. Contoh", "purpose": "Audit medis",
                       "unit_id": at.0, "due_on": today });
    let loans = format!("{base}/loans");
    let res = desk.post(&loans, loan.clone()).await;
    assert_eq!(error(&res), "filing.folder_out");
    let row = desk.get(&format!("{base}/folders?q=berkas")).await;
    assert_eq!(items(&row)[0]["away_to"], "Poli Penyakit Dalam");

    // A second visit: back on its shelf for one, it is back from both.
    let units = format!("/api/v1/facilities/{f}/units");
    let unit = json!({ "code": "POLI-GG", "name": "Poli Gigi", "kind": "outpatient", "queue_prefix": "GG" });
    let unit = post_ok(&mut admin, &units, unit).await;
    let second = uuid::Uuid::now_v7();
    sqlx::query(
        "INSERT INTO visit.visit (id, facility_id, patient_id, unit_id, visit_date, payer,
                queue_number, queue_code, source, status)
         SELECT $1, facility_id, patient_id, $2::uuid, visit_date, payer, 1, 'GG-001', source, 'finished'
         FROM visit.visit",
    )
    .bind(second)
    .bind(unit["id"].as_str().unwrap())
    .execute(&pool)
    .await
    .unwrap();
    let other = format!("{base}/visits/{second}/moves");
    assert_eq!(
        desk.post(&other, json!({ "kind": "sent" })).await.status,
        StatusCode::OK
    );
    desk.post(&other, json!({ "kind": "returned" })).await;
    let res = desk.get(&format!("{base}/visits?state=returned")).await;
    assert_eq!(items(&res).len(), 2);
    let sum = desk.get(&format!("{base}/summary")).await;
    assert_eq!(items(&sum).len(), 2);
    let row = items(&sum)
        .iter()
        .find(|r| r["unit"] == "Poli Penyakit Dalam")
        .unwrap();
    assert_eq!(
        (&row["visits"], &row["sent"], &row["returned"], &row["out"]),
        (&json!(1), &json!(1), &json!(1), &json!(0))
    );
    assert_eq!(row["prepare_average"].as_f64().unwrap().round(), 12.0);

    // Lent once; not sent off until it is back.
    let lent = post_ok(&mut desk, &loans, loan.clone()).await;
    let res = desk.post(&loans, loan).await;
    assert_eq!(error(&res), "filing.on_loan");
    let res = desk.post(&moves, json!({ "kind": "sent" })).await;
    assert_eq!(error(&res), "filing.on_loan");
    sqlx::query("UPDATE filing.loan SET due_on = due_on - 1")
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(items(&desk.get(&loans).await)[0]["is_late"], true);
    let give = format!("{loans}/{}/return", lent["id"].as_str().unwrap());
    let res = desk.post(&give, json!({ "note": "Lengkap" })).await;
    assert_eq!(res.body["return_note"], "Lengkap", "{}", res.body);
    let res = desk.post(&give, json!({})).await;
    assert_eq!(error(&res), "filing.returned_already");
    assert!(items(&desk.get(&loans).await).is_empty());
    let all = desk.get(&format!("{loans}?from={today}&to={today}")).await;
    assert_eq!(items(&all).len(), 1);
}

#[sqlx::test(migrator = "rosela_db::MIGRATOR")]
async fn old_folders_are_destroyed_only_when_due(pool: PgPool) {
    let (_app, router) = app(pool.clone()).await;
    let mut admin = Client::new(router);
    let f = setup_and_login(&mut admin).await;
    let at = clinic(&mut admin, &pool, &f, 20).await;
    let (old, _) = visit(&mut admin, &f, "3174012345678901", "Pasien Lama", &at).await;
    let (held, _) = visit(&mut admin, &f, "3174012345678902", "Pasien Sengketa", &at).await;
    let (new, _) = visit(&mut admin, &f, "3174012345678903", "Pasien Baru", &at).await;
    sqlx::query(
        "UPDATE visit.visit SET visit_date = visit_date - 9500 WHERE patient_id <> $1::uuid",
    )
    .bind(&new)
    .execute(&pool)
    .await
    .unwrap();
    let mut desk = user_with_role(&mut admin, &f, "daftar", "registration_officer").await;
    let base = format!("/api/v1/facilities/{f}/paper-records");

    let until = json!({ "until": "2099-01-01" });
    let all = format!("{base}/folders/register");
    assert_eq!(
        desk.post(&all, until.clone()).await.status,
        StatusCode::FORBIDDEN
    );
    let res = admin.post(&all, until.clone()).await;
    assert_eq!(res.body["folders"], 3, "{}", res.body);
    assert_eq!(admin.post(&all, until).await.body["folders"], 0);

    // The front desk shelves folders, but does not hold or retire them.
    let one = |p: &str| format!("{base}/folders/{p}");
    let shelf = json!({ "is_active": true, "place": "Rak 3" });
    let res = desk.send("PUT", &one(&held), Some(shelf), true).await;
    assert_eq!(res.body["place"], "Rak 3", "{}", res.body);
    let hold = json!({ "is_active": true, "place": "Rak 3", "hold_reason": "Perkara" });
    let res = desk
        .send("PUT", &one(&held), Some(hold.clone()), true)
        .await;
    assert_eq!(res.status, StatusCode::FORBIDDEN);
    admin.send("PUT", &one(&held), Some(hold), true).await;

    let list = |g: &str| format!("{base}/folders?group={g}");
    assert_eq!(items(&admin.get(&list("to_inactive")).await).len(), 2);
    assert_eq!(items(&admin.get(&list("held")).await).len(), 1);
    let due = admin.get(&list("to_destroy")).await;
    assert_eq!(items(&due).len(), 1);
    assert_eq!(items(&due)[0]["patient_id"], old.as_str());

    let rule = format!("{base}/retention");
    assert_eq!(admin.get(&rule).await.body["keep_years"], 25);
    let bad = json!({ "active_years": 10, "keep_years": 5 });
    let res = admin.send("PUT", &rule, Some(bad), true).await;
    assert_eq!(error(&res), "filing.keep_too_short");
    let longer = json!({ "active_years": 5, "keep_years": 30 });
    admin.send("PUT", &rule, Some(longer), true).await;
    assert!(items(&admin.get(&list("to_destroy")).await).is_empty());
    let shorter = json!({ "active_years": 2, "keep_years": 25 });
    admin.send("PUT", &rule, Some(shorter), true).await;

    let retire = json!({ "patient_ids": [old, new], "place": "Gudang" });
    let res = admin.post(&format!("{base}/folders/retire"), retire).await;
    assert_eq!(res.body["folders"], 2);

    // All or nothing: one that is not due stops the whole list.
    let disposals = format!("{base}/disposals");
    let minutes = |ids: Value| {
        json!({ "number": "BA/1", "destroyed_on": "2026-12-01", "method": "Dicacah",
                "team": "Tim contoh", "kept": "Ringkasan pulang", "patient_ids": ids })
    };
    for other in [&new, &held] {
        let res = admin.post(&disposals, minutes(json!([old, other]))).await;
        assert_eq!(error(&res), "filing.not_due");
    }
    assert!(items(&admin.get(&disposals).await).is_empty());
    let done = post_ok(&mut admin, &disposals, minutes(json!([old]))).await;
    assert_eq!(
        (&done["folders"], &done["keep_years"]),
        (&json!(1), &json!(25))
    );
    let gone = format!("{disposals}/{}/folders", done["id"].as_str().unwrap());
    let gone = admin.get(&gone).await;
    assert_eq!(items(&gone)[0]["place"], "Gudang");
    assert_eq!(items(&admin.get(&list("destroyed")).await).len(), 1);

    // The patient and the electronic record stay, and paper can start anew.
    let patient = admin
        .get(&format!("/api/v1/facilities/{f}/patients/{old}"))
        .await;
    assert_eq!(patient.status, StatusCode::OK);
    let visits: i64 = sqlx::query_scalar("SELECT count(*) FROM visit.visit")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(visits, 3);
    let loan =
        json!({ "patient_id": old, "borrower": "x", "purpose": "y", "due_on": "2099-01-01" });
    let res = admin.post(&format!("{base}/loans"), loan).await;
    assert_eq!(error(&res), "filing.folder_destroyed");
    let again = json!({ "is_active": true, "place": "Rak 1" });
    let res = desk.send("PUT", &one(&old), Some(again), true).await;
    assert_eq!(res.body["status"], "active");
}

#[sqlx::test(migrator = "rosela_db::MIGRATOR")]
async fn completeness_says_what_a_visit_lacks(pool: PgPool) {
    let (_app, router) = app(pool.clone()).await;
    let mut admin = Client::new(router);
    let f = setup_and_login(&mut admin).await;
    let at = clinic(&mut admin, &pool, &f, 20).await;
    let (_, v) = visit(&mut admin, &f, "3174012345678901", "Pasien Lengkap", &at).await;
    visit(&mut admin, &f, "3174012345678902", "Pasien Kosong", &at).await;
    sqlx::query(
        "INSERT INTO emr.progress_note (id, facility_id, visit_id, patient_id, author_id, author_name,
                status, signed_at, subjective)
         SELECT gen_random_uuid(), v.facility_id, v.id, v.patient_id, u.id, 'x', 'signed', now(), 'x'
         FROM visit.visit v, iam.user_account u WHERE v.id = $1::uuid LIMIT 1",
    )
    .bind(&v)
    .execute(&pool)
    .await
    .unwrap();
    let url = format!("/api/v1/facilities/{f}/paper-records/completeness");
    let res = admin.get(&url).await;
    let row = &items(&res)[0];
    assert_eq!(
        (&row["note"], &row["diagnosis"]),
        (&json!(true), &json!(false))
    );
    assert_eq!(row["triage"], Value::Null, "not an emergency");
    assert_eq!(row["discharge_summary"], Value::Null, "not admitted");
    assert_eq!(
        items(&admin.get(&format!("{url}?incomplete=true")).await).len(),
        2
    );
    assert!(items(&admin.get(&format!("{url}?payer=bpjs")).await).is_empty());
}
