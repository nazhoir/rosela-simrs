// SPDX-License-Identifier: AGPL-3.0-or-later
//! Clinical forms: the catalogue, live scoring, drafts, signing, correcting,
//! voiding, the patient's history, the register and who may do what. All
//! patient data here is made up.
#![allow(clippy::unwrap_used)]

mod common;

use common::*;
use http::StatusCode;
use serde_json::{Value, json};
use sqlx::PgPool;

struct Fixture {
    admin: Client,
    f: String,
    patient: String,
    visit: String,
}

async fn fixture(pool: &PgPool) -> Fixture {
    let (_app, router) = app(pool.clone()).await;
    let mut admin = Client::new(router);
    let f = setup_and_login(&mut admin).await;
    let (unit, _doctor, schedule) = clinic(&mut admin, pool, &f, 10).await;
    let patient = id(&admin
        .post(
            &format!("/api/v1/facilities/{f}/patients"),
            patient_body("3301010101010001", "Yohana Contoh"),
        )
        .await);
    let visit = id(&admin
        .post(
            &format!("/api/v1/facilities/{f}/visits"),
            json!({ "patient_id": patient, "unit_id": unit, "schedule_id": schedule }),
        )
        .await);
    Fixture {
        admin,
        f,
        patient,
        visit,
    }
}

fn blood_pressure(systolic: i32, diastolic: i32) -> Value {
    json!({
        "known": false, "family_history": false, "smoker": false, "salty_food": false,
        "inactive": false, "low_fruit": false, "poor_sleep": false,
        "systolic": systolic, "diastolic": diastolic
    })
}

#[sqlx::test(migrator = "rosela_db::MIGRATOR")]
async fn a_form_is_scored_signed_corrected_and_registered(pool: PgPool) {
    let Fixture {
        mut admin,
        f,
        patient,
        visit,
    } = fixture(&pool).await;
    let mut nurse = user_with_role(&mut admin, &f, "perawat", "nurse").await;
    let mut doctor = user_with_role(&mut admin, &f, "dokter", "doctor").await;
    let base = format!("/api/v1/facilities/{f}");
    let forms = format!("{base}/visits/{visit}/forms");

    // The catalogue and one definition.
    let res = nurse.get("/api/v1/clinical-forms").await;
    assert!(res.body["items"].as_array().unwrap().len() >= 35);
    let res = nurse.get("/api/v1/clinical-forms/hypertension").await;
    assert_eq!(res.body["title"], "Skrining hipertensi");
    assert!(!res.body["sources"].as_array().unwrap().is_empty());
    let res = nurse.get("/api/v1/clinical-forms/unknown").await;
    assert_eq!(res.status, StatusCode::NOT_FOUND);

    // Live scoring saves nothing.
    let evaluate = format!("{forms}/hypertension/evaluate");
    let res = nurse
        .post(&evaluate, json!({ "answers": { "systolic": 150 } }))
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    assert!(res.body["result"]["conclusion"].is_null());
    // "On medication" is asked only of people with known hypertension.
    let asked = res.body["asked"].as_array().unwrap();
    assert!(asked.contains(&json!("known")) && !asked.contains(&json!("treated")));
    assert!(
        res.body["missing"]
            .as_array()
            .unwrap()
            .contains(&json!("diastolic"))
    );
    let res = nurse
        .post(&evaluate, json!({ "answers": { "systolic": 5000 } }))
        .await;
    assert_eq!(res.body["invalid"][0]["item"], "systolic");
    assert_eq!(res.body["invalid"][0]["code"], "form.answer_out_of_range");
    let res = nurse
        .post(&evaluate, json!({ "answers": blood_pressure(150, 85) }))
        .await;
    assert_eq!(
        res.body["result"]["conclusion"]["label"],
        "Hipertensi derajat 1"
    );
    assert_eq!(
        nurse.get(&forms).await.body["items"],
        json!([]),
        "nothing saved"
    );

    // A draft may be incomplete and is seen only by its author.
    let res = nurse
        .post(&forms, json!({ "form": "hypertension", "answers": {} }))
        .await;
    assert_eq!(res.body["error"]["code"], "form.empty");
    let res = nurse
        .post(
            &forms,
            json!({ "form": "hypertension", "answers": { "systolic": 150 }, "sign": true }),
        )
        .await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(res.body["error"]["code"], "form.incomplete");
    let draft = post_ok(
        &mut nurse,
        &forms,
        json!({ "form": "hypertension", "answers": { "systolic": 150 } }),
    )
    .await;
    assert_eq!(draft["status"], "draft");
    assert!(draft["outcome"].is_null());
    assert_eq!(draft["editable"], true);
    let one = format!("{base}/forms/{}", draft["id"].as_str().unwrap());
    assert_eq!(doctor.get(&one).await.status, StatusCode::NOT_FOUND);
    assert_eq!(doctor.get(&forms).await.body["items"], json!([]));

    // Signed, it is seen by all, and no longer changes.
    let res = nurse
        .send(
            "PUT",
            &one,
            Some(json!({ "answers": blood_pressure(150, 85), "sign": true })),
            true,
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    assert_eq!(res.body["status"], "signed");
    assert_eq!(res.body["level"], "high");
    assert_eq!(res.body["outcome"], "Hipertensi derajat 1");
    let res = nurse
        .send(
            "PUT",
            &one,
            Some(json!({ "answers": blood_pressure(120, 80) })),
            true,
        )
        .await;
    assert_eq!(res.body["error"]["code"], "form.already_signed");
    let res = doctor.get(&one).await;
    assert_eq!(res.body["definition"]["code"], "hypertension");
    assert_eq!(res.body["patient"]["full_name"], "Yohana Contoh");
    assert_eq!(res.body["editable"], false);

    // Only the author corrects, with a reason.
    let correct = format!("{one}/correct");
    let body = json!({ "answers": blood_pressure(165, 85), "reason": "Salah ketik sistolik" });
    let res = doctor.post(&correct, body.clone()).await;
    assert_eq!(res.status, StatusCode::FORBIDDEN);
    let res = nurse
        .post(
            &correct,
            json!({ "answers": blood_pressure(165, 85), "reason": " " }),
        )
        .await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
    let fixed = post_ok(&mut nurse, &correct, body.clone()).await;
    assert_eq!(fixed["outcome"], "Hipertensi derajat 2");
    assert_eq!(fixed["replaces"], draft["id"]);
    let old = nurse.get(&one).await.body;
    assert_eq!(old["replaced_by"], fixed["id"]);
    assert_eq!(old["answers"]["systolic"], 150);
    let res = nurse.post(&correct, body).await;
    assert_eq!(res.body["error"]["code"], "form.not_correctable");

    // The history and the register hold what is in force.
    let res = doctor
        .get(&format!("{base}/patients/{patient}/forms"))
        .await;
    assert_eq!(res.body["items"].as_array().unwrap().len(), 1);
    assert_eq!(res.body["items"][0]["id"], fixed["id"]);
    let register = format!("{base}/forms?category=screening");
    let res = doctor.get(&register).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    assert_eq!(res.body["total"], 1);
    assert_eq!(res.body["items"][0]["patient_name"], "Yohana Contoh");
    assert_eq!(res.body["recap"][0]["level"], "high");
    assert_eq!(res.body["recap"][0]["records"], 1);
    for (narrow, total) in [("level=high", 1), ("level=low", 0), ("form=diabetes", 0)] {
        let res = doctor.get(&format!("{register}&{narrow}")).await;
        assert_eq!(res.body["total"], total, "{narrow}");
    }
    let res = doctor
        .get(&format!("{register}&from=2025-01-01&to=2026-06-01"))
        .await;
    assert_eq!(res.body["error"]["code"], "stats.range_too_long");

    // Entered in error: gone from the register, still readable.
    let one = format!("{base}/forms/{}", fixed["id"].as_str().unwrap());
    let res = post_ok(
        &mut nurse,
        &format!("{one}/void"),
        json!({ "reason": "Salah pasien" }),
    )
    .await;
    assert_eq!(res["status"], "voided");
    assert_eq!(res["voided_by_name"], "perawat");
    assert_eq!(doctor.get(&register).await.body["total"], 0);
    assert_eq!(doctor.get(&one).await.body["void_reason"], "Salah pasien");

    // Signing, correcting, voiding and reading are in the audit trail.
    for action in ["sign", "correct", "void", "read", "history", "register"] {
        let n: i64 = sqlx::query_scalar("SELECT count(*) FROM audit.event WHERE action = $1")
            .bind(format!("emr.form.{action}"))
            .fetch_one(&pool)
            .await
            .unwrap();
        assert!(n > 0, "{action}");
    }
}

#[sqlx::test(migrator = "rosela_db::MIGRATOR")]
async fn forms_keep_to_the_role_the_window_and_the_facility(pool: PgPool) {
    let Fixture {
        mut admin,
        f,
        visit,
        ..
    } = fixture(&pool).await;
    let mut nurse = user_with_role(&mut admin, &f, "perawat", "nurse").await;
    let mut cashier = user_with_role(&mut admin, &f, "kasir", "cashier").await;
    let base = format!("/api/v1/facilities/{f}");
    let forms = format!("{base}/visits/{visit}/forms");
    let body = json!({ "form": "hypertension", "answers": blood_pressure(120, 80), "sign": true });

    for res in [
        cashier.post(&forms, body.clone()).await,
        cashier.get(&forms).await,
        cashier
            .get(&format!("{base}/forms?category=screening"))
            .await,
    ] {
        assert_eq!(res.status, StatusCode::FORBIDDEN);
    }
    let saved = post_ok(&mut nurse, &forms, body.clone()).await;
    let form = saved["id"].as_str().unwrap();

    // The same definition is kept once.
    post_ok(&mut nurse, &forms, body.clone()).await;
    let n: i64 = sqlx::query_scalar("SELECT count(*) FROM emr.form_definition")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(n, 1);

    // The database itself keeps a signed form as it is.
    let err = sqlx::query("UPDATE emr.form_record SET answers = '{}' WHERE id = $1::uuid")
        .bind(form)
        .execute(&pool)
        .await;
    assert!(err.is_err());
    let runtime = runtime_pool(&pool).await;
    let seen: i64 = sqlx::query_scalar("SELECT count(*) FROM emr.form_record")
        .fetch_one(&runtime)
        .await
        .unwrap();
    assert_eq!(seen, 0, "outside a facility nothing is visible");

    // Two days after the visit the record is closed.
    sqlx::query(
        "UPDATE visit.visit SET status = 'finished', called_at = now() - interval '3 days',
                exam_started_at = now() - interval '3 days', finished_at = now() - interval '3 days'",
    )
    .execute(&pool)
    .await
    .unwrap();
    let res = nurse.post(&forms, body).await;
    assert_eq!(res.body["error"]["code"], "emr.record_closed");
    // Moves the clock back on a copy without the guard.
    sqlx::query("ALTER TABLE emr.form_record DISABLE TRIGGER keep_signed_form")
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("UPDATE emr.form_record SET signed_at = now() - interval '3 days'")
        .execute(&pool)
        .await
        .unwrap();
    let res = nurse
        .post(
            &format!("{base}/forms/{form}/correct"),
            json!({ "answers": blood_pressure(120, 80), "reason": "Terlambat" }),
        )
        .await;
    assert_eq!(res.body["error"]["code"], "emr.correction_window_passed");
}

#[sqlx::test(migrator = "rosela_db::MIGRATOR")]
async fn observations_are_read_side_by_side(pool: PgPool) {
    let Fixture {
        mut admin,
        f,
        visit,
        ..
    } = fixture(&pool).await;
    let mut nurse = user_with_role(&mut admin, &f, "perawat", "nurse").await;
    let base = format!("/api/v1/facilities/{f}");
    let forms = format!("{base}/visits/{visit}/forms");
    let sugar = |glucose: i32| json!({ "glucose": glucose, "timing": "random" });
    let rfc = |t: time::OffsetDateTime| {
        t.format(&time::format_description::well_known::Rfc3339)
            .unwrap()
    };
    let now = time::OffsetDateTime::now_utc();

    let first = post_ok(
        &mut nurse,
        &forms,
        json!({ "form": "glucose", "answers": sugar(150), "sign": true }),
    )
    .await;
    // Written down later than it was observed.
    let earlier = now - time::Duration::hours(1);
    let body = json!({ "form": "glucose", "answers": sugar(60), "sign": true,
        "observed_at": rfc(earlier) });
    let second = post_ok(&mut nurse, &forms, body).await;
    assert_eq!(second["level"], "high");
    for (at, code) in [
        (now + time::Duration::hours(1), "form.observed_in_future"),
        (now - time::Duration::days(3), "form.observed_before_visit"),
    ] {
        let body = json!({ "form": "glucose", "answers": sugar(90), "observed_at": rfc(at) });
        let res = nurse.post(&forms, body).await;
        assert_eq!(res.body["error"]["code"], code, "{}", res.body);
    }

    let table = nurse.get(&format!("{forms}/glucose/series")).await.body;
    let values: Vec<i64> = table["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["answers"]["glucose"].as_i64().unwrap())
        .collect();
    assert_eq!(values, [60, 150], "in the order observed");

    // A correction takes the place of the record it corrects.
    let url = format!("{base}/forms/{}/correct", first["id"].as_str().unwrap());
    let fixed = post_ok(
        &mut nurse,
        &url,
        json!({ "answers": sugar(160), "reason": "Salah ketik" }),
    )
    .await;
    assert_eq!(fixed["observed_at"], first["observed_at"]);
    let table = nurse.get(&format!("{forms}/glucose/series")).await.body;
    assert_eq!(table["entries"].as_array().unwrap().len(), 2);
    assert_eq!(table["entries"][1]["answers"]["glucose"], 160);
}

#[sqlx::test(migrator = "rosela_db::MIGRATOR")]
async fn forms_without_a_conclusion_and_the_facility_phrases(pool: PgPool) {
    let Fixture {
        mut admin,
        f,
        visit,
        ..
    } = fixture(&pool).await;
    let mut nurse = user_with_role(&mut admin, &f, "perawat", "nurse").await;
    let mut cashier = user_with_role(&mut admin, &f, "kasir", "cashier").await;
    let base = format!("/api/v1/facilities/{f}");
    let phrases = format!("{base}/phrases");

    // A nursing problem with its plan.
    let new = |list: &str, title: &str, parent: Option<&str>| json!({ "list": list, "title": title, "parent_id": parent });
    let problem = post_ok(
        &mut nurse,
        &phrases,
        new("nursing_adult", "Nyeri akut", None),
    )
    .await;
    let parent = problem["id"].as_str().unwrap();
    post_ok(
        &mut nurse,
        &phrases,
        new("nursing_adult", "Nilai nyeri tiap 4 jam", Some(parent)),
    )
    .await;
    let res = nurse
        .post(&phrases, new("nursing_adult", "nyeri akut", None))
        .await;
    assert_eq!(res.status, StatusCode::CONFLICT);
    let res = nurse
        .post(&phrases, new("nursing_child", "Lain", Some(parent)))
        .await;
    assert_eq!(res.body["error"]["code"], "form.phrase_not_found");
    let res = nurse.post(&phrases, new("anything", "Lain", None)).await;
    assert_eq!(res.body["error"]["code"], "form.phrase_list_unknown");
    let res = cashier.get(&format!("{phrases}?list=nursing_adult")).await;
    assert_eq!(res.status, StatusCode::FORBIDDEN);
    let mut changed = new("nursing_adult", "Nyeri akut", None);
    changed["is_active"] = json!(false);
    let res = nurse
        .send("PUT", &format!("{phrases}/{parent}"), Some(changed), true)
        .await;
    assert_eq!(res.body["is_active"], false);
    let count = |body: &Value| body["items"].as_array().unwrap().len();
    let url = format!("{phrases}?list=nursing_adult");
    assert_eq!(count(&nurse.get(&url).await.body), 1);
    assert_eq!(count(&nurse.get(&format!("{url}&all=true")).await.body), 2);

    // A note has nothing to conclude, and is still in the register.
    let note = json!({ "form": "nursing_note_outpatient", "sign": true,
        "answers": { "note": "Pasien tenang" } });
    let saved = post_ok(&mut nurse, &format!("{base}/visits/{visit}/forms"), note).await;
    assert!(saved["outcome"].is_null() && saved["level"].is_null());
    let register = nurse
        .get(&format!("{base}/forms?category=monitoring"))
        .await
        .body;
    assert_eq!(register["total"], 1);
    assert!(register["recap"][0]["level"].is_null());
    assert!(register["items"][0]["outcome"].is_null());
}

#[sqlx::test(migrator = "rosela_db::MIGRATOR")]
async fn letters_are_numbered_and_consents_are_signed(pool: PgPool) {
    let Fixture {
        mut admin,
        f,
        visit,
        ..
    } = fixture(&pool).await;
    let mut doctor = user_with_role(&mut admin, &f, "dokter", "doctor").await;
    let mut clerk = user_with_role(&mut admin, &f, "loket", "registration_officer").await;
    let base = format!("/api/v1/facilities/{f}");
    let forms = format!("{base}/visits/{visit}/forms");

    // The letterhead.
    let identity =
        json!({ "name": "RS Contoh", "address": "Jalan Contoh 1", "phone": "0231-000000" });
    let res = clerk
        .send(
            "PUT",
            &format!("{base}/identity"),
            Some(identity.clone()),
            true,
        )
        .await;
    assert_eq!(res.status, StatusCode::FORBIDDEN);
    let res = admin
        .send("PUT", &format!("{base}/identity"), Some(identity), true)
        .await;
    assert_eq!(res.body["address"], "Jalan Contoh 1", "{}", res.body);

    // A letter gets its number when it is signed, one after the other.
    let leave = |sign: bool| {
        json!({ "form": "sick_leave", "sign": sign,
            "answers": { "days": 2, "start": "2026-12-31", "end": "2027-01-01" } })
    };
    let draft = post_ok(&mut doctor, &forms, leave(false)).await;
    assert!(draft["number"].is_null());
    let first = post_ok(&mut doctor, &forms, leave(true)).await;
    let second = post_ok(&mut doctor, &forms, leave(true)).await;
    let number = first["number"].as_str().unwrap();
    assert!(number.starts_with("0001/SKS/"), "{number}");
    assert!(second["number"].as_str().unwrap().starts_with("0002/SKS/"));
    assert!(
        first["letter"][2]
            .as_str()
            .unwrap()
            .contains("selama 2 hari")
    );
    // A correction keeps the number.
    let url = format!("{base}/forms/{}/correct", first["id"].as_str().unwrap());
    let fixed = post_ok(
        &mut doctor,
        &url,
        json!({ "answers": { "days": 3, "start": "2026-12-31", "end": "2027-01-02" },
                "reason": "Salah tanggal" }),
    )
    .await;
    assert_eq!(fixed["number"], first["number"]);

    // The front office takes a general consent, signed by the family.
    let consent = |signatures: Value| {
        json!({ "form": "general_consent", "sign": true, "signatures": signatures,
            "answers": { "signer": "spouse", "signer_name": "Budi Contoh", "treatment": true,
                "rights": true, "payment": true, "data_insurer": false, "students": false } })
    };
    let res = clerk.post(&forms, consent(json!([]))).await;
    assert_eq!(res.body["error"]["code"], "form.signer_missing");
    let bad =
        json!([{ "role": "declarant", "name": "Budi Contoh", "drawing": "M0 0\"/><script>" }]);
    let res = clerk.post(&forms, consent(bad)).await;
    assert_eq!(res.body["error"]["code"], "form.signature_invalid");
    let good = json!([{ "role": "declarant", "name": "Budi Contoh", "drawing": "M10.5 20L30 40" }]);
    let signed = post_ok(&mut clerk, &forms, consent(good)).await;
    assert_eq!(signed["signatures"][0]["drawing"], "M10.5 20L30 40");
    assert!(signed["number"].is_null());
    let changed =
        sqlx::query("UPDATE emr.form_record SET signatures = '[]' WHERE status = 'signed'")
            .execute(&pool)
            .await;
    assert!(changed.is_err(), "the database keeps what was signed");

    // It sees consents and letters, and nothing clinical.
    let body = json!({ "form": "glucose", "answers": { "glucose": 90, "timing": "random" }, "sign": true });
    let res = clerk.post(&forms, body.clone()).await;
    assert_eq!(res.status, StatusCode::FORBIDDEN);
    let clinical = post_ok(&mut doctor, &forms, body).await;
    let res = clerk
        .get(&format!(
            "{base}/forms/{}",
            clinical["id"].as_str().unwrap()
        ))
        .await;
    assert_eq!(res.status, StatusCode::NOT_FOUND);
    let seen = clerk.get(&forms).await.body;
    let codes: Vec<&str> = seen["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["form"].as_str().unwrap())
        .collect();
    assert!(codes.contains(&"general_consent") && codes.contains(&"sick_leave"));
    assert!(!codes.contains(&"glucose"));
    let res = clerk.get(&format!("{forms}/glucose/series")).await;
    assert_eq!(res.status, StatusCode::FORBIDDEN);
}

/// A record from another system whose visit was not brought over: it is
/// read, listed and counted like the others, and stays as it came.
#[sqlx::test(migrator = "rosela_db::MIGRATOR")]
async fn an_imported_form_needs_no_visit(pool: PgPool) {
    let Fixture {
        mut admin,
        f,
        patient,
        visit,
    } = fixture(&pool).await;
    let base = format!("/api/v1/facilities/{f}");
    let case = json!({
        "case_status": "confirmed", "nationality": "indonesian", "source": "unknown",
        "primary_diagnosis": "u07_1", "comorbid": false, "severity": "severe",
        "care": "icu", "isolation": "negative_pressure", "ending": "recovered",
        "ended_on": "2021-07-20"
    });
    let here = post_ok(
        &mut admin,
        &format!("{base}/visits/{visit}/forms"),
        json!({ "form": "covid19_case", "answers": case, "sign": true }),
    )
    .await;
    assert_eq!(here["outcome"], "Konfirmasi");
    assert!(here["old_reference"].is_null());
    let old: uuid::Uuid = sqlx::query_scalar(
        "INSERT INTO emr.form_record (id, facility_id, old_reference, patient_id, form_code,
                category, definition, answers, result, outcome, level, status, author_id,
                author_name, observed_at, signed_at)
         SELECT gen_random_uuid(), facility_id, '2021/07/01/000009', patient_id, form_code,
                category, definition, answers, result, outcome, level, status, author_id,
                'Petugas Lama', '2021-07-01 03:00+00', '2021-07-01 03:00+00'
         FROM emr.form_record WHERE id = $1::uuid RETURNING id",
    )
    .bind(here["id"].as_str().unwrap())
    .fetch_one(&pool)
    .await
    .unwrap();

    let path = format!("{base}/forms/{old}");
    let res = admin.get(&path).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    assert!(res.body["visit_id"].is_null() && res.body["unit_name"].is_null());
    assert_eq!(res.body["old_reference"], "2021/07/01/000009");
    assert_eq!(res.body["visit_date"], "2021-07-01");
    assert_eq!(res.body["editable"], false);
    assert!(
        res.body["asked"]
            .as_array()
            .unwrap()
            .contains(&json!("severity"))
    );
    let list = admin.get(&format!("{base}/patients/{patient}/forms")).await;
    assert_eq!(list.body["items"].as_array().unwrap().len(), 2);

    let res = admin
        .get(&format!(
            "{base}/forms?category=care&form=covid19_case&from=2021-07-01&to=2021-07-31"
        ))
        .await;
    assert_eq!(res.body["total"], 1, "{}", res.body);
    assert_eq!(res.body["items"][0]["old_reference"], "2021/07/01/000009");
    assert_eq!(res.body["items"][0]["visit_date"], "2021-07-01");

    let res = admin
        .post(
            &format!("{base}/reports/pivot"),
            json!({
                "dataset": "form_answers", "from": "2021-07-01", "to": "2021-07-31",
                "rows": ["answer", "unit", "care", "age_group"], "measures": ["patients"],
                "filters": [
                    { "dimension": "clinical_form", "values": ["Register kasus Covid-19"] },
                    { "dimension": "question", "values": ["Status kasus"] }
                ]
            }),
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    assert_eq!(res.body["rows"][0]["labels"][0], "Konfirmasi");
    assert!(res.body["rows"][0]["labels"][1].is_null(), "{}", res.body);
    assert!(res.body["rows"][0]["labels"][2].is_null(), "{}", res.body);

    // Even its author cannot correct it once it has no visit.
    sqlx::query("ALTER TABLE emr.form_record DISABLE TRIGGER keep_signed_form")
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("UPDATE emr.form_record SET signed_at = now() WHERE id = $1")
        .bind(old)
        .execute(&pool)
        .await
        .unwrap();
    let res = admin
        .post(
            &format!("{path}/correct"),
            json!({ "answers": case, "reason": "Salah" }),
        )
        .await;
    assert_eq!(res.body["error"]["code"], "form.not_correctable");
    // A record has a visit or an old number.
    let none = sqlx::query("UPDATE emr.form_record SET old_reference = NULL WHERE id = $1")
        .bind(old)
        .execute(&pool)
        .await;
    assert!(none.is_err());
}
