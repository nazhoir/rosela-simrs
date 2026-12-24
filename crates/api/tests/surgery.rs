// SPDX-License-Identifier: AGPL-3.0-or-later
//! The operating theatre: booking an operation for an inpatient, the
//! surgical safety checklist in order, the operation report, completing and
//! the fee on the invoice. All patient data here is made up.
#![allow(clippy::unwrap_used)]

mod common;

use common::*;
use http::StatusCode;
use serde_json::{Value, json};
use sqlx::PgPool;

fn id(res: &Res) -> String {
    res.body["id"].as_str().unwrap().to_owned()
}

async fn post_ok(c: &mut Client, url: &str, body: Value) -> Value {
    let res = c.post(url, body).await;
    assert!(res.status.is_success(), "{url}: {}", res.body);
    res.body
}

fn all_yes(items: &Value, phase: &str) -> Value {
    let p = items["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["phase"] == phase)
        .unwrap();
    let mut answers = serde_json::Map::new();
    for i in p["items"].as_array().unwrap() {
        answers.insert(i["code"].as_str().unwrap().into(), json!("yes"));
    }
    json!({ "phase": phase, "answers": answers })
}

#[sqlx::test(migrator = "rosela_db::MIGRATOR")]
async fn an_operation_from_booking_to_invoice(pool: PgPool) {
    let (_app, router) = app(pool.clone()).await;
    let mut admin = Client::new(router);
    let f = setup_and_login(&mut admin).await;
    seed_codes(&pool).await;
    let (_clinic, surgeon, _) = clinic(&mut admin, &pool, &f, 10).await;
    let anaesthetist = id(&admin
        .post(
            &format!("/api/v1/facilities/{f}/employees"),
            json!({ "employee_number": "D-002", "full_name": "dr. Contoh Anestesi, Sp.An",
                    "profession": "Dokter spesialis anestesiologi", "practitioner_kind": "specialist" }),
        )
        .await);
    let nurse_employee = id(&admin
        .post(
            &format!("/api/v1/facilities/{f}/employees"),
            json!({ "employee_number": "P-001", "full_name": "Ns. Contoh Perawat",
                    "profession": "Perawat", "practitioner_kind": "nurse" }),
        )
        .await);
    let mut doctor = user_with_role(&mut admin, &f, "dokter", "doctor").await;
    let mut theatre_nurse = user_with_role(&mut admin, &f, "perawatok", "theatre_nurse").await;
    let mut cashier = user_with_role(&mut admin, &f, "kasir", "cashier").await;

    // A ward bed and an admission to operate on.
    let ward = id(&admin
        .post(
            &format!("/api/v1/facilities/{f}/units"),
            json!({ "code": "RI-MAWAR", "name": "Bangsal Mawar", "kind": "inpatient" }),
        )
        .await);
    let room = post_ok(
        &mut admin,
        &format!("/api/v1/facilities/{f}/inpatient/rooms"),
        json!({ "unit_id": ward, "code": "M101", "name": "Kamar M101", "care_class": "class_2",
                "sex": "mixed", "beds": ["A"] }),
    )
    .await;
    let bed = room["beds"][0]["id"].as_str().unwrap().to_owned();
    let patient = id(&admin
        .post(
            &format!("/api/v1/facilities/{f}/patients"),
            patient_body("3301010101010023", "Rina Contoh"),
        )
        .await);
    let stay = post_ok(
        &mut admin,
        &format!("/api/v1/facilities/{f}/inpatient/admissions"),
        json!({ "patient_id": patient, "bed_id": bed, "attending_id": surgeon,
                "origin": "direct", "admission_diagnosis": "Kolesistitis akut" }),
    )
    .await["visit"]["id"]
        .as_str()
        .unwrap()
        .to_owned();

    // Theatres.
    let base = format!("/api/v1/facilities/{f}/surgery");
    let res = theatre_nurse
        .post(
            &format!("{base}/theatres"),
            json!({ "code": "OK1", "name": "Kamar Operasi 1" }),
        )
        .await;
    assert_eq!(res.status, StatusCode::FORBIDDEN);
    let res = admin
        .post(
            &format!("{base}/theatres"),
            json!({ "code": "ok1", "name": "Kamar Operasi 1" }),
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.body);
    assert_eq!(res.body["code"], "OK1");
    let ok1 = id(&res);
    let res = theatre_nurse.get(&format!("{base}/theatres")).await;
    assert_eq!(res.body["items"].as_array().unwrap().len(), 1);

    let fee = id(&admin
        .post(
            &format!("/api/v1/facilities/{f}/tariffs"),
            json!({ "code": "OP-KOLE", "name": "Kolesistektomi laparoskopik", "amount": "7500000" }),
        )
        .await);

    // Booking: the anaesthetist is needed unless anaesthesia is local; the
    // surgeon must be a doctor; the theatre must be free.
    let at = "2026-12-28T08:00:00+07:00";
    let booking = |surgeon: &str, at: &str| {
        json!({ "visit_id": stay, "theatre_id": ok1, "scheduled_at": at, "expected_minutes": 120,
                "urgency": "elective", "planned_procedure": "Kolesistektomi laparoskopik",
                "diagnosis": "Kolesistitis akut (K81.0)", "surgeon_id": surgeon,
                "anaesthetist_id": anaesthetist, "anaesthesia": "general", "asa_class": 2,
                "tariff_id": fee })
    };
    let bookings = format!("{base}/bookings");
    let mut no_anaesthetist = booking(&surgeon, at);
    no_anaesthetist["anaesthetist_id"] = Value::Null;
    let res = theatre_nurse.post(&bookings, no_anaesthetist).await;
    assert_eq!(
        res.body["error"]["code"], "surgery.anaesthetist_required",
        "{}",
        res.body
    );
    let res = theatre_nurse
        .post(&bookings, booking(&nurse_employee, at))
        .await;
    assert_eq!(res.body["error"]["code"], "surgery.surgeon_invalid");
    let res = theatre_nurse.post(&bookings, booking(&surgeon, at)).await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.body);
    let op = id(&res);
    assert!(res.body["number"].as_str().unwrap().starts_with("OK-"));
    assert_eq!(res.body["status"], "scheduled");
    assert_eq!(res.body["unit_name"], "Bangsal Mawar");
    let res = theatre_nurse
        .post(&bookings, booking(&surgeon, "2026-12-28T09:30:00+07:00"))
        .await;
    assert_eq!(res.body["error"]["code"], "surgery.theatre_busy");
    // A second booking later that day, then cancelled.
    let res = theatre_nurse
        .post(&bookings, booking(&surgeon, "2026-12-28T13:00:00+07:00"))
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.body);
    let second = id(&res);
    let res = theatre_nurse
        .send(
            "PUT",
            &format!("{bookings}/{second}/schedule"),
            Some(
                json!({ "theatre_id": ok1, "scheduled_at": "2026-12-28T09:00:00+07:00",
                         "expected_minutes": 60 }),
            ),
            true,
        )
        .await;
    assert_eq!(res.body["error"]["code"], "surgery.theatre_busy");
    let res = theatre_nurse
        .post(
            &format!("{bookings}/{second}/cancel"),
            json!({ "reason": "" }),
        )
        .await;
    assert_eq!(res.body["error"]["params"]["field"], "reason");
    let res = theatre_nurse
        .post(
            &format!("{bookings}/{second}/cancel"),
            json!({ "reason": "Pasien menunda operasi" }),
        )
        .await;
    assert_eq!(res.body["status"], "cancelled", "{}", res.body);

    // The schedule of the day.
    let res = theatre_nurse
        .get(&format!("{bookings}?date=2026-12-28"))
        .await;
    assert_eq!(res.body["items"].as_array().unwrap().len(), 2);
    let res = theatre_nurse
        .get(&format!("{bookings}?date=2026-12-29"))
        .await;
    assert!(res.body["items"].as_array().unwrap().is_empty());
    let res = theatre_nurse
        .get(&format!("{bookings}?visit_id={stay}"))
        .await;
    assert_eq!(res.body["items"].as_array().unwrap().len(), 2);

    // The checklist, phase by phase.
    let items = theatre_nurse.get("/api/v1/surgery/checklist").await.body;
    let check = format!("{bookings}/{op}/checklist");
    let res = theatre_nurse
        .post(&check, all_yes(&items, "time_out"))
        .await;
    assert_eq!(res.body["error"]["code"], "surgery.checklist_out_of_order");
    let mut partial = all_yes(&items, "sign_in");
    partial["answers"]
        .as_object_mut()
        .unwrap()
        .remove("identity_confirmed");
    let res = theatre_nurse.post(&check, partial).await;
    assert_eq!(res.body["error"]["code"], "surgery.checklist_incomplete");
    let mut not_applicable = all_yes(&items, "sign_in");
    not_applicable["answers"]["site_marked"] = json!("not_applicable");
    let res = theatre_nurse.post(&check, not_applicable).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    let res = theatre_nurse.post(&check, all_yes(&items, "sign_in")).await;
    assert_eq!(res.body["error"]["code"], "surgery.checklist_recorded");
    let start = format!("{bookings}/{op}/start");
    let res = theatre_nurse.post(&start, json!({})).await;
    assert_eq!(res.body["error"]["code"], "surgery.time_out_required");
    let res = theatre_nurse
        .post(&check, all_yes(&items, "sign_out"))
        .await;
    assert_eq!(res.body["error"]["code"], "surgery.checklist_wrong_time");
    theatre_nurse
        .post(&check, all_yes(&items, "time_out"))
        .await;
    let res = theatre_nurse.post(&start, json!({})).await;
    assert_eq!(res.body["status"], "in_progress", "{}", res.body);
    assert!(!res.body["started_at"].is_null());

    // The discharge waits for the operation.
    let res = doctor
        .post(
            &format!("/api/v1/facilities/{f}/visits/{stay}/diagnoses"),
            json!({ "code": "I10", "kind": "primary" }),
        )
        .await;
    assert!(res.status.is_success(), "{}", res.body);
    let discharge = json!({ "kind": "on_advice", "condition": "recovered",
                            "hospital_course": "Pasca kolesistektomi tanpa komplikasi" });
    let res = doctor
        .post(
            &format!("/api/v1/facilities/{f}/inpatient/admissions/{stay}/discharge"),
            discharge.clone(),
        )
        .await;
    assert_eq!(res.body["error"]["code"], "surgery.booking_open");

    // Report, sign out, completion.
    let complete = format!("{bookings}/{op}/complete");
    let res = theatre_nurse.post(&complete, json!({})).await;
    assert_eq!(res.body["error"]["code"], "surgery.report_required");
    let report = json!({ "preoperative_diagnosis": "Kolesistitis akut",
                         "postoperative_diagnosis": "Kolesistitis akut",
                         "procedure_performed": "Kolesistektomi laparoskopik empat port",
                         "findings": "Kandung empedu edema dengan batu multipel",
                         "blood_loss_ml": 50, "specimen": "Kandung empedu untuk PA" });
    let res = theatre_nurse
        .post(&format!("{bookings}/{op}/report"), report.clone())
        .await;
    assert_eq!(res.status, StatusCode::FORBIDDEN);
    let res = doctor
        .post(&format!("{bookings}/{op}/report"), report.clone())
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    assert_eq!(res.body["report"]["blood_loss_ml"], 50);
    let res = doctor
        .post(&format!("{bookings}/{op}/report"), report)
        .await;
    assert_eq!(res.body["error"]["code"], "surgery.report_written");
    let res = theatre_nurse.post(&complete, json!({})).await;
    assert_eq!(res.body["error"]["code"], "surgery.sign_out_required");
    theatre_nurse
        .post(&check, all_yes(&items, "sign_out"))
        .await;
    let res = theatre_nurse.post(&complete, json!({})).await;
    assert_eq!(res.body["status"], "completed", "{}", res.body);
    assert_eq!(res.body["checklist"].as_array().unwrap().len(), 3);
    assert_eq!(
        res.body["checklist"][0]["answers"]["site_marked"],
        "not_applicable"
    );

    // Discharge and the invoice with the operation fee.
    let res = doctor
        .post(
            &format!("/api/v1/facilities/{f}/inpatient/admissions/{stay}/discharge"),
            discharge,
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    let res = cashier
        .post(
            &format!("/api/v1/facilities/{f}/visits/{stay}/invoice"),
            json!({}),
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    let lines = res.body["lines"].as_array().unwrap();
    let op_line = lines.iter().find(|l| l["kind"] == "surgery").unwrap();
    assert_eq!(op_line["amount"], "7500000.00");
    assert!(
        op_line["description"]
            .as_str()
            .unwrap()
            .contains("Kolesistektomi")
    );
}
