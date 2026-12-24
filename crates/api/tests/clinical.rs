// SPDX-License-Identifier: AGPL-3.0-or-later
//! The examination: CPPT/SOAP notes, coded diagnoses and procedures,
//! allergies, the drug list and prescriptions. All patient data here is
//! made up.
#![allow(clippy::unwrap_used)]

mod common;

use common::*;
use http::StatusCode;
use serde_json::{Value, json};
use sqlx::PgPool;

struct Fixture {
    admin: Client,
    doctor: Client,
    nurse: Client,
    f: String,
    visit: String,
    patient: String,
    unit: String,
    schedule: String,
}

async fn fixture(pool: &PgPool) -> Fixture {
    let (_app, router) = app(pool.clone()).await;
    let mut admin = Client::new(router);
    let f = setup_and_login(&mut admin).await;
    seed_codes(pool).await;
    let (unit, _doctor, schedule) = clinic(&mut admin, pool, &f, 10).await;
    let res = admin
        .post(
            &format!("/api/v1/facilities/{f}/patients"),
            patient_body("3301010101010001", "Yohana Contoh"),
        )
        .await;
    let patient = res.body["id"].as_str().unwrap().to_owned();
    let res = admin
        .post(
            &format!("/api/v1/facilities/{f}/visits"),
            json!({ "patient_id": patient, "unit_id": unit, "schedule_id": schedule }),
        )
        .await;
    let visit = res.body["id"].as_str().unwrap().to_owned();
    let doctor = user_with_role(&mut admin, &f, "dokter", "doctor").await;
    let nurse = user_with_role(&mut admin, &f, "perawat", "nurse").await;
    Fixture {
        admin,
        doctor,
        nurse,
        f,
        visit,
        patient,
        unit,
        schedule,
    }
}

async fn drug(c: &mut Client, f: &str, code: &str, name: &str) -> String {
    let res = c
        .post(
            &format!("/api/v1/facilities/{f}/drugs"),
            json!({ "code": code, "name": name, "form": "tablet", "strength": "10 mg",
                    "unit": "tablet", "price": "1500.00" }),
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.body);
    res.body["id"].as_str().unwrap().to_owned()
}

#[sqlx::test(migrator = "rosela_db::MIGRATOR")]
async fn a_doctor_examines_codes_prescribes_and_signs(pool: PgPool) {
    let Fixture {
        mut admin,
        mut doctor,
        mut nurse,
        f,
        visit,
        patient,
        ..
    } = fixture(&pool).await;
    let v = |path: &str| format!("/api/v1/facilities/{f}/visits/{visit}/{path}");

    // Each author has their own draft; others do not see it until signed.
    let res = doctor
        .send(
            "PUT",
            &v("note"),
            Some(json!({ "subjective": "Pusing di tengkuk sejak 3 hari." })),
            true,
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    assert_eq!(res.body["status"], "draft");
    let res = doctor
        .send(
            "PUT",
            &v("note"),
            Some(json!({ "subjective": "Pusing di tengkuk sejak 3 hari.",
                         "objective": "Kesadaran compos mentis.",
                         "assessment": "Hipertensi", "plan": "Lanjutkan obat." })),
            true,
        )
        .await;
    let doctor_note = res.body["id"].as_str().unwrap().to_owned();
    nurse
        .send(
            "PUT",
            &v("note"),
            Some(json!({ "subjective": "Catatan perawat" })),
            true,
        )
        .await;
    let res = doctor.get(&v("record")).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    let notes = res.body["notes"].as_array().unwrap();
    assert_eq!(notes.len(), 1);
    assert_eq!(notes[0]["is_mine"], true);
    assert_eq!(res.body["editable"], true);
    assert!(res.body["patient"].get("nik").is_none());

    // Diagnoses come from the active ICD-10 version; one primary only.
    let res = doctor
        .post(&v("diagnoses"), json!({ "code": "X99", "kind": "primary" }))
        .await;
    assert_eq!(res.body["error"]["code"], "emr.code_unknown");
    let res = doctor
        .post(
            &v("diagnoses"),
            json!({ "code": "I10", "kind": "primary", "case_status": "old" }),
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.body);
    assert_eq!(res.body["display"], "Essential (primary) hypertension");
    assert_eq!(res.body["code_version"], "test");
    let res = doctor
        .post(
            &v("diagnoses"),
            json!({ "code": "J06.9", "kind": "primary" }),
        )
        .await;
    assert_eq!(res.body["error"]["code"], "emr.primary_exists");
    let res = doctor
        .post(
            &v("diagnoses"),
            json!({ "code": "E11.9", "kind": "secondary" }),
        )
        .await;
    let secondary = res.body["id"].as_str().unwrap().to_owned();
    let res = doctor
        .post(
            &v(&format!("diagnoses/{secondary}/remove")),
            json!({ "reason": "Salah kode" }),
        )
        .await;
    assert_eq!(res.status, StatusCode::NO_CONTENT, "{}", res.body);
    assert_eq!(
        nurse
            .post(
                &v("diagnoses"),
                json!({ "code": "J06.9", "kind": "secondary" })
            )
            .await
            .status,
        StatusCode::FORBIDDEN
    );

    // A procedure with its tariff.
    let res = admin
        .post(
            &format!("/api/v1/facilities/{f}/tariffs"),
            json!({ "code": "KONSUL-SP", "name": "Konsultasi spesialis", "amount": "150000" }),
        )
        .await;
    let tariff = res.body["id"].as_str().unwrap().to_owned();
    let res = doctor
        .post(
            &v("procedures"),
            json!({ "code": "89.0", "tariff_id": tariff }),
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.body);
    assert_eq!(res.body["quantity"], 1);

    // Allergy on the patient.
    let res = nurse
        .post(
            &format!("/api/v1/facilities/{f}/patients/{patient}/allergies"),
            json!({ "substance": "Amoxicillin", "reaction": "Ruam", "severity": "moderate" }),
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.body);

    // The prescription draft is replaced as a whole.
    let amlo = drug(&mut admin, &f, "AMLO-10", "Amlodipine").await;
    let metf = drug(&mut admin, &f, "METF-500", "Metformin").await;
    let item = |id: &str, q: &str| json!({ "drug_id": id, "dose": "1 tablet", "frequency": "1 x 1", "route": "oral", "quantity": q });
    let res = doctor
        .send(
            "PUT",
            &v("prescription"),
            Some(json!({ "items": [item(&amlo, "30"), item(&metf, "0")] })),
            true,
        )
        .await;
    assert_eq!(res.body["error"]["code"], "emr.quantity_invalid");
    let res = doctor
        .send(
            "PUT",
            &v("prescription"),
            Some(json!({ "items": [item(&amlo, "30"), item(&metf, "60")], "note": "Kontrol 4 minggu" })),
            true,
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    assert_eq!(res.body["status"], "draft");
    assert_eq!(res.body["items"][0]["drug_name"], "Amlodipine 10 mg");
    let res = doctor
        .send(
            "PUT",
            &v("prescription"),
            Some(json!({ "items": [item(&amlo, "30")] })),
            true,
        )
        .await;
    assert_eq!(res.body["items"].as_array().unwrap().len(), 1);

    // Sign and finish: the visit ends and the prescription goes to the pharmacy.
    let res = doctor
        .post(&v("note/sign"), json!({ "finish": true }))
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    assert_eq!(res.body["status"], "finished");
    let res = doctor.get(&v("record")).await;
    let r: &Value = &res.body;
    assert_eq!(r["prescription"]["status"], "submitted");
    assert_eq!(r["notes"][0]["status"], "signed");
    assert_eq!(r["allergies"][0]["substance"], "Amoxicillin");
    assert_eq!(r["diagnoses"].as_array().unwrap().len(), 2);
    assert_eq!(r["diagnoses"][1]["removed_reason"], "Salah kode");
    assert_eq!(r["vitals"].as_array().unwrap().len(), 0);
    let res = doctor
        .send(
            "PUT",
            &v("prescription"),
            Some(json!({ "items": [] })),
            true,
        )
        .await;
    assert_eq!(res.body["error"]["code"], "visit.closed");

    // Corrections: a new signed note by the author, within 2 x 24 hours.
    let correct = format!("/api/v1/facilities/{f}/notes/{doctor_note}/correct");
    let body =
        json!({ "subjective": "Pusing sejak 2 hari.", "reason": "Salah tulis lama keluhan" });
    assert_eq!(
        nurse.post(&correct, body.clone()).await.status,
        StatusCode::FORBIDDEN
    );
    let res = doctor.post(&correct, body.clone()).await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.body);
    assert_eq!(res.body["replaces"], doctor_note.as_str());
    let res = doctor.post(&correct, body).await;
    assert_eq!(res.body["error"]["code"], "emr.note_not_correctable");
    let newer = doctor.get(&v("record")).await.body["notes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|n| n["replaces"] == doctor_note.as_str())
        .unwrap()["id"]
        .as_str()
        .unwrap()
        .to_owned();
    sqlx::query(
        "UPDATE emr.progress_note SET signed_at = now() - interval '3 days' WHERE id = $1::uuid",
    )
    .bind(&newer)
    .execute(&pool)
    .await
    .unwrap();
    let res = doctor
        .post(
            &format!("/api/v1/facilities/{f}/notes/{newer}/correct"),
            json!({ "subjective": "x", "reason": "terlambat" }),
        )
        .await;
    assert_eq!(res.body["error"]["code"], "emr.correction_window_passed");

    // Opening the record is in the audit log.
    let n: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM audit.event WHERE action = 'emr.record.read' AND resource_id = $1",
    )
    .bind(&visit)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert!(n >= 2);
}

#[sqlx::test(migrator = "rosela_db::MIGRATOR")]
async fn finishing_needs_a_primary_diagnosis_and_closed_records_stay_closed(pool: PgPool) {
    let Fixture {
        mut admin,
        mut doctor,
        f,
        visit,
        unit,
        schedule,
        ..
    } = fixture(&pool).await;
    let v = |path: &str| format!("/api/v1/facilities/{f}/visits/{visit}/{path}");
    let res = doctor
        .post(&v("note/sign"), json!({ "finish": true }))
        .await;
    assert_eq!(res.body["error"]["code"], "emr.note_not_found");
    doctor
        .send(
            "PUT",
            &v("note"),
            Some(json!({ "subjective": "Batuk pilek" })),
            true,
        )
        .await;
    let res = doctor
        .post(&v("note/sign"), json!({ "finish": true }))
        .await;
    assert_eq!(res.status, StatusCode::CONFLICT);
    assert_eq!(res.body["error"]["code"], "emr.primary_diagnosis_required");
    // The draft was not signed either: the whole request was undone.
    let res = doctor.get(&v("record")).await;
    assert_eq!(res.body["notes"][0]["status"], "draft");

    doctor
        .post(
            &v("diagnoses"),
            json!({ "code": "J06.9", "kind": "primary" }),
        )
        .await;
    let res = doctor
        .post(&v("note/sign"), json!({ "finish": true }))
        .await;
    assert_eq!(res.body["status"], "finished", "{}", res.body);
    // No prescription items: nothing goes to the pharmacy.
    assert!(doctor.get(&v("record")).await.body["prescription"].is_null());

    // Older than 2 x 24 hours: the record is closed for changes.
    sqlx::query(
        "UPDATE visit.visit SET finished_at = now() - interval '3 days' WHERE id = $1::uuid",
    )
    .bind(&visit)
    .execute(&pool)
    .await
    .unwrap();
    let res = doctor
        .post(
            &v("diagnoses"),
            json!({ "code": "I10", "kind": "secondary" }),
        )
        .await;
    assert_eq!(res.status, StatusCode::CONFLICT);
    assert_eq!(res.body["error"]["code"], "emr.record_closed");
    assert_eq!(doctor.get(&v("record")).await.body["editable"], false);

    // The next visit of the patient lists this one as history.
    let res = admin
        .get(&format!("/api/v1/facilities/{f}/visits/{visit}"))
        .await;
    let patient = res.body["patient_id"].as_str().unwrap().to_owned();
    sqlx::query("UPDATE visit.visit SET visit_date = visit_date - 7 WHERE id = $1::uuid")
        .bind(&visit)
        .execute(&pool)
        .await
        .unwrap();
    let res = admin
        .post(
            &format!("/api/v1/facilities/{f}/visits"),
            json!({ "patient_id": patient, "unit_id": unit, "schedule_id": schedule }),
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.body);
    let next = res.body["id"].as_str().unwrap().to_owned();
    let res = doctor
        .get(&format!("/api/v1/facilities/{f}/visits/{next}/record"))
        .await;
    assert_eq!(res.body["history"][0]["primary_code"], "J06.9");
}

#[sqlx::test(migrator = "rosela_db::MIGRATOR")]
async fn finishing_from_the_queue_sends_the_prescription_too(pool: PgPool) {
    let Fixture {
        mut admin,
        mut doctor,
        f,
        visit,
        ..
    } = fixture(&pool).await;
    let v = |path: &str| format!("/api/v1/facilities/{f}/visits/{visit}/{path}");
    let amlo = drug(&mut admin, &f, "AMLO-10", "Amlodipine").await;
    doctor
        .post(&v("diagnoses"), json!({ "code": "I10", "kind": "primary" }))
        .await;
    let res = doctor
        .send(
            "PUT",
            &v("prescription"),
            Some(
                json!({ "items": [{ "drug_id": amlo, "dose": "1 tablet", "frequency": "1 x 1",
                                     "route": "oral", "quantity": "30" }] }),
            ),
            true,
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    let res = doctor.post(&v("start"), json!({})).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    let res = doctor.post(&v("finish"), json!({})).await;
    assert_eq!(res.body["status"], "finished", "{}", res.body);
    let r = doctor.get(&v("record")).await.body;
    assert_eq!(r["prescription"]["status"], "submitted");
}
