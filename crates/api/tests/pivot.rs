// SPDX-License-Identifier: AGPL-3.0-or-later
//! Reports that the user puts together: every dimension and measure works,
//! totals, order, filters and rights. All patient data here is made up.
#![allow(clippy::unwrap_used)]

mod common;

use common::*;
use http::StatusCode;
use rosela_db::repo::pivot::DATASETS;
use serde_json::{Value, json};
use sqlx::PgPool;
use std::collections::BTreeSet;

struct Fixture {
    admin: Client,
    f: String,
    path: String,
}

/// Three patients with visits on two days, one of them twice.
async fn fixture(pool: &PgPool) -> Fixture {
    let (_app, router) = app(pool.clone()).await;
    let mut admin = Client::new(router);
    let f = setup_and_login(&mut admin).await;
    let (unit, _, schedule) = clinic(&mut admin, pool, &f, 20).await;
    let mut visits = Vec::new();
    for (nik, name) in [
        ("3301010101010001", "Yohana Contoh"),
        ("3301010101010002", "Budi Contoh"),
        ("3301010101010003", "Tuti Contoh"),
    ] {
        let patient = id(&admin
            .post(
                &format!("/api/v1/facilities/{f}/patients"),
                patient_body(nik, name),
            )
            .await);
        let visit = id(&admin
            .post(
                &format!("/api/v1/facilities/{f}/visits"),
                json!({ "patient_id": patient, "unit_id": unit, "schedule_id": schedule }),
            )
            .await);
        visits.push((visit, patient));
    }
    for (n, (visit, _)) in visits.iter().enumerate() {
        let minutes = i32::try_from(n).unwrap() * 10 + 10;
        sqlx::query(
            "UPDATE visit.visit SET visit_date = '2026-03-02', registered_at = '2026-03-02 02:00+00',
                    exam_started_at = '2026-03-02 02:00+00'::timestamptz + make_interval(mins => $2),
                    finished_at = '2026-03-02 03:00+00', status = 'finished'
             WHERE id = $1::uuid",
        )
        .bind(visit)
        .bind(minutes)
        .execute(pool)
        .await
        .unwrap();
    }
    // Yohana came back a month later, with BPJS, and has not been seen yet.
    let again = id(&admin
        .post(
            &format!("/api/v1/facilities/{f}/visits"),
            json!({ "patient_id": visits[0].1, "unit_id": unit, "schedule_id": schedule }),
        )
        .await);
    sqlx::query(
        "UPDATE visit.visit SET visit_date = '2026-04-06', registered_at = '2026-04-06 08:30+00',
                payer = 'bpjs' WHERE id = $1::uuid",
    )
    .bind(&again)
    .execute(pool)
    .await
    .unwrap();
    for (visit, code, display) in [
        (&visits[0].0, "A91", "Dengue haemorrhagic fever"),
        (&visits[1].0, "I10", "Essential (primary) hypertension"),
        (&again, "I10", "Essential (primary) hypertension"),
    ] {
        sqlx::query(
            "INSERT INTO emr.diagnosis (id, facility_id, visit_id, patient_id, code_system,
                    code_version, code, display, kind, case_status, recorded_by)
             SELECT gen_random_uuid(), v.facility_id, v.id, v.patient_id, 'icd10', '2010', $2, $3,
                    'primary', 'new', (SELECT id FROM iam.user_account LIMIT 1)
             FROM visit.visit v WHERE v.id = $1::uuid",
        )
        .bind(visit)
        .bind(code)
        .bind(display)
        .execute(pool)
        .await
        .unwrap();
    }
    let path = format!("/api/v1/facilities/{f}/reports/pivot");
    Fixture { admin, f, path }
}

fn ask(dataset: &str, rest: Value) -> Value {
    let mut q = json!({ "dataset": dataset, "from": "2026-01-01", "to": "2026-12-31" });
    q.as_object_mut()
        .unwrap()
        .extend(rest.as_object().unwrap().clone());
    q
}

#[sqlx::test(migrator = "rosela_db::MIGRATOR")]
async fn every_dimension_and_measure_can_be_counted(pool: PgPool) {
    let Fixture {
        mut admin, path, ..
    } = fixture(&pool).await;
    for d in DATASETS {
        let first = d.measures[0].code;
        for code in d.dimensions().map(|x| x.code).chain(d.periods()) {
            for place in [
                json!({ "rows": [code], "measures": [first] }),
                json!({ "column": code, "measures": [first] }),
                json!({ "measures": [first], "filters": [{ "dimension": code, "values": ["x", null] }] }),
            ] {
                let res = admin.post(&path, ask(d.code, place)).await;
                assert_eq!(
                    res.status,
                    StatusCode::OK,
                    "{} by {code}: {}",
                    d.code,
                    res.body
                );
            }
        }
        for m in d.measures {
            let res = admin
                .post(
                    &path,
                    ask(
                        d.code,
                        json!({ "rows": ["month", "year"], "measures": [m.code] }),
                    ),
                )
                .await;
            assert_eq!(
                res.status,
                StatusCode::OK,
                "{} {}: {}",
                d.code,
                m.code,
                res.body
            );
        }
    }
}

/// The ready-made reports of the web app ask for things that exist.
#[sqlx::test(migrator = "rosela_db::MIGRATOR")]
async fn the_ready_made_reports_work(pool: PgPool) {
    let Fixture {
        mut admin, path, ..
    } = fixture(&pool).await;
    let presets: Vec<Value> = serde_json::from_str(include_str!(
        "../../../apps/web/src/lib/report-presets.json"
    ))
    .unwrap();
    assert!(presets.len() > 100);
    let (mut titles, mut questions) = (BTreeSet::new(), BTreeSet::new());
    for code in [
        "patient_classification",
        "tuberculosis_case",
        "covid19_case",
    ] {
        let form = admin
            .get(&format!("/api/v1/clinical-forms/{code}"))
            .await
            .body;
        titles.insert(form["title"].as_str().unwrap().to_owned());
        for section in form["sections"].as_array().unwrap() {
            for item in section["items"].as_array().unwrap() {
                questions.insert(item["label"].as_str().unwrap().to_owned());
            }
        }
    }
    for p in presets {
        let known: Vec<_> = p["filters"].as_array().into_iter().flatten().collect();
        for x in known {
            let code = x["dimension"].as_str().unwrap();
            let dataset = rosela_db::repo::pivot::dataset(p["dataset"].as_str().unwrap()).unwrap();
            let values = dataset.dimension(code).unwrap().values;
            for v in x["values"].as_array().unwrap() {
                let v = v.as_str().unwrap();
                // Forms and their questions go by their own words.
                let in_a_form = match code {
                    "clinical_form" => titles.contains(v),
                    "question" => questions.contains(v),
                    _ => false,
                };
                assert!(values.contains(&v) || in_a_form, "{p}");
            }
        }
        let res = admin
            .post(&path, ask(p["dataset"].as_str().unwrap(), p.clone()))
            .await;
        assert_eq!(res.status, StatusCode::OK, "{p}: {}", res.body);
    }
}

#[sqlx::test(migrator = "rosela_db::MIGRATOR")]
async fn records_are_counted_with_right_totals(pool: PgPool) {
    let Fixture {
        mut admin, path, ..
    } = fixture(&pool).await;

    let res = admin
        .post(
            &path,
            ask(
                "visits",
                json!({ "rows": ["payer"], "column": "month", "measures": ["visits"] }),
            ),
        )
        .await;
    assert_eq!(res.body["columns"], json!(["2026-03", "2026-04"]));
    assert_eq!(res.body["rows"][0]["labels"], json!(["self_pay"]));
    assert_eq!(res.body["rows"][0]["values"], json!([3.0, null]));
    assert_eq!(res.body["rows"][1]["values"], json!([null, 1.0]));
    assert_eq!(res.body["totals"], json!([3.0, 1.0]));
    assert_eq!(res.body["total"], 4.0);

    // Yohana counts once in the total of patients, and an average over all
    // is not the sum of averages.
    let res = admin
        .post(
            &path,
            ask(
                "visits",
                json!({ "rows": ["month"], "measures": ["visits", "patients", "wait_average", "wait_median"] }),
            ),
        )
        .await;
    assert_eq!(res.body["totals"], json!([4.0, 3.0, 20.0, 20.0]));
    assert_eq!(res.body["rows"][1]["values"], json!([1.0, 1.0, null, null]));

    // 08:30 UTC is 15:30 in Jakarta.
    let res = admin
        .post(
            &path,
            ask(
                "visits",
                json!({ "rows": ["hour"], "measures": ["visits"] }),
            ),
        )
        .await;
    assert_eq!(res.body["rows"][0]["labels"], json!(["09"]));
    assert_eq!(res.body["rows"][1]["labels"], json!(["15"]));

    let res = admin
        .post(
            &path,
            ask(
                "visits",
                json!({ "rows": ["returning"], "measures": ["visits"] }),
            ),
        )
        .await;
    assert_eq!(res.body["rows"][0]["labels"], json!(["yes"]));
    assert_eq!(res.body["rows"][0]["values"], json!([1.0]));

    // The largest first, and how many there are.
    let res = admin
        .post(
            &path,
            ask(
                "diagnoses",
                json!({ "rows": ["diagnosis"], "measures": ["cases"], "top": 1 }),
            ),
        )
        .await;
    assert_eq!(res.body["rows"].as_array().unwrap().len(), 1);
    assert_eq!(
        res.body["rows"][0]["labels"],
        json!(["I10 Essential (primary) hypertension"])
    );
    assert_eq!(res.body["row_count"], 2);
    assert_eq!(res.body["total"], 3.0);

    let res = admin
        .post(
            &path,
            ask(
                "diagnoses",
                json!({
                    "rows": ["watched"], "measures": ["cases"],
                    "filters": [{ "dimension": "disease_kind", "values": ["communicable"] }]
                }),
            ),
        )
        .await;
    assert_eq!(res.body["rows"][0]["labels"], json!(["dengue"]));
    assert_eq!(res.body["total"], 1.0);
}

#[sqlx::test(migrator = "rosela_db::MIGRATOR")]
async fn who_may_count_what(pool: PgPool) {
    let Fixture {
        mut admin, f, path, ..
    } = fixture(&pool).await;
    let datasets = format!("/api/v1/facilities/{f}/reports/datasets");
    let mut pharmacist = user_with_role(&mut admin, &f, "apoteker", "pharmacist").await;
    let mut accountant = user_with_role(&mut admin, &f, "akuntan", "accountant").await;
    let mut cashier = user_with_role(&mut admin, &f, "kasir", "cashier").await;

    let codes = |body: &Value| -> Vec<String> {
        body["items"]
            .as_array()
            .unwrap()
            .iter()
            .map(|d| d["code"].as_str().unwrap().to_owned())
            .collect()
    };
    assert_eq!(
        codes(&admin.get(&datasets).await.body).len(),
        DATASETS.len()
    );
    let seen = pharmacist.get(&datasets).await;
    assert_eq!(
        codes(&seen.body),
        [
            "drugs",
            "drugs_used",
            "drug_sales",
            "shop_sales",
            "stock",
            "purchases",
            "stock_documents",
            "stock_requests",
            "supplies",
            "supply_documents"
        ]
    );
    // What the facility pays for its drugs is for finance.
    assert!(!seen.body.to_string().contains("\"margin\""));
    let res = pharmacist
        .post(&path, ask("drugs", json!({ "measures": ["margin"] })))
        .await;
    assert_eq!(res.status, StatusCode::FORBIDDEN);
    assert_eq!(
        codes(&accountant.get(&datasets).await.body),
        [
            "shop_sales",
            "income",
            "fees",
            "payments",
            "cash",
            "receivables",
            "payables",
            "payable_payments",
            "cash_book",
            "cost_requests",
            "supplies",
            "supply_documents",
            "env_samples",
            "env_tests",
            "env_payments",
            "assets",
            "asset_work"
        ]
    );
    assert_eq!(cashier.get(&datasets).await.status, StatusCode::FORBIDDEN);
    let res = accountant
        .post(&path, ask("visits", json!({ "measures": ["visits"] })))
        .await;
    assert_eq!(res.status, StatusCode::FORBIDDEN);

    // A report that names patients is logged.
    let by_name = json!({ "rows": ["patient"], "measures": ["visits"] });
    let res = admin.post(&path, ask("visits", by_name)).await;
    assert_eq!(res.body["row_count"], 3, "{}", res.body);
    let logged: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM audit.event WHERE action = 'report.patients.read'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(logged, 1);

    for (wrong, code) in [
        (
            json!({ "rows": ["shoe_size"], "measures": ["visits"] }),
            "pivot.dimension_unknown",
        ),
        (
            json!({ "rows": ["unit", "unit"], "measures": ["visits"] }),
            "pivot.rows_invalid",
        ),
        (
            json!({ "rows": ["unit"], "measures": ["1; DROP"] }),
            "pivot.measure_unknown",
        ),
        (
            json!({ "rows": ["unit"], "measures": [] }),
            "pivot.measures_invalid",
        ),
        (
            json!({ "measures": ["visits"], "from": "2020-01-01" }),
            "stats.range_too_long",
        ),
    ] {
        let res = admin.post(&path, ask("visits", wrong)).await;
        assert_eq!(res.body["error"]["code"], code, "{}", res.body);
    }
}

#[sqlx::test(migrator = "rosela_db::MIGRATOR")]
async fn details_notes_and_answers_are_counted(pool: PgPool) {
    let Fixture {
        mut admin, f, path, ..
    } = fixture(&pool).await;
    let base = format!("/api/v1/facilities/{f}");
    let find = |name: &'static str| {
        let pool = pool.clone();
        async move {
            sqlx::query_as::<_, (String, String)>(
                "SELECT p.id::text, v.id::text FROM patient.patient p
                 JOIN visit.visit v ON v.patient_id = p.id
                 WHERE p.full_name = $1 ORDER BY v.visit_date LIMIT 1",
            )
            .bind(name)
            .fetch_one(&pool)
            .await
            .unwrap()
        }
    };
    let (budi, visit) = find("Budi Contoh").await;
    let (tuti, _) = find("Tuti Contoh").await;

    // Nothing is recorded until somebody does.
    let details = |patient: &str| format!("{base}/patients/{patient}/details");
    let res = admin.get(&details(&budi)).await;
    assert_eq!(res.body["ethnicity"], Value::Null);
    assert_eq!(res.body["disabilities"], json!([]));

    // A force and what ties the patient to it go together.
    let res = admin
        .send(
            "PUT",
            &details(&budi),
            Some(json!({ "force": "army" })),
            true,
        )
        .await;
    assert_eq!(res.body["error"]["code"], "patient.force_status");
    let body = json!({
        "ethnicity": " jawa ", "language": "Jawa", "disabilities": ["vision", "hearing", "vision"],
        "force": "army", "force_status": "active", "force_rank": "Sersan", "force_unit": "Kodim 01",
        "note": "Panggil dari dekat"
    });
    let res = admin.send("PUT", &details(&budi), Some(body), true).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    assert_eq!(res.body["ethnicity"], "jawa");
    assert_eq!(res.body["disabilities"], json!(["hearing", "vision"]));
    // A rank without a force is dropped.
    let res = admin
        .send(
            "PUT",
            &details(&tuti),
            Some(
                json!({ "ethnicity": "Jawa", "disabilities": ["vision"], "force_rank": "Sersan" }),
            ),
            true,
        )
        .await;
    assert_eq!(res.body["force_rank"], Value::Null);
    let res = admin.get(&format!("{base}/patient-detail-values")).await;
    assert_eq!(res.body["ethnicity"], json!(["Jawa", "jawa"]));
    assert_eq!(res.body["force_rank"], json!(["Sersan"]));
    let logged: String = sqlx::query_scalar(
        "SELECT details::text FROM audit.event WHERE action = 'patient.detail.update' LIMIT 1",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert!(!logged.contains("army"));

    sqlx::query(
        "UPDATE visit.visit SET status = 'in_exam', finished_at = NULL WHERE id = $1::uuid",
    )
    .bind(&visit)
    .execute(&pool)
    .await
    .unwrap();
    let forms = format!("{base}/visits/{visit}/forms");
    let res = admin
        .post(
            &forms,
            json!({ "form": "patient_classification", "sign": true,
                    "answers": { "category": "partial" } }),
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.body);
    // Signed on the day of the visit; a signed form is guarded.
    for sql in [
        "ALTER TABLE emr.form_record DISABLE TRIGGER keep_signed_form",
        "UPDATE emr.form_record SET signed_at = '2026-03-02 03:00+00'",
    ] {
        sqlx::query(sql).execute(&pool).await.unwrap();
    }

    let mut count = async |dataset: &str, rest: Value| {
        let res = admin.post(&path, ask(dataset, rest)).await;
        assert_eq!(res.status, StatusCode::OK, "{}", res.body);
        res.body
    };
    // Spelled two ways, counted as one.
    let body = count(
        "visits",
        json!({ "rows": ["ethnicity"], "measures": ["visits"] }),
    )
    .await;
    assert_eq!(body["rows"][0]["labels"], json!(["Jawa"]));
    assert_eq!(body["rows"][0]["values"], json!([2.0]));
    let body = count(
        "visits",
        json!({ "rows": ["disability"], "measures": ["visits"],
                "filters": [{ "dimension": "disability", "values": ["vision", "several"] }] }),
    )
    .await;
    assert_eq!(body["row_count"], 2);
    let body = count(
        "diagnoses",
        json!({ "rows": ["diagnosis", "force_rank"], "measures": ["cases"],
                "filters": [{ "dimension": "force", "values": ["army"] }] }),
    )
    .await;
    assert_eq!(body["total"], 1.0);
    assert_eq!(body["rows"][0]["labels"][1], "Sersan");

    // Every option chosen in a signed form counts under its own words.
    let body = count(
        "form_answers",
        json!({ "rows": ["clinical_form", "question", "answer", "primary_diagnosis"],
                "measures": ["answers", "forms", "patients"] }),
    )
    .await;
    assert_eq!(
        body["rows"][0]["labels"],
        json!([
            "Klasifikasi pasien rawat inap",
            "Tingkat perawatan",
            "Parsial, sebagian dibantu",
            "I10 Essential (primary) hypertension"
        ])
    );
    assert_eq!(body["totals"], json!([1.0, 1.0, 1.0]));
}

#[sqlx::test(migrator = "rosela_db::MIGRATOR")]
async fn notes_are_read_by_those_who_may_open_records(pool: PgPool) {
    let Fixture {
        mut admin, f, path, ..
    } = fixture(&pool).await;
    sqlx::query(
        "INSERT INTO emr.progress_note (id, facility_id, visit_id, patient_id, status, subjective,
                assessment, author_id, author_name, signed_at)
         SELECT gen_random_uuid(), v.facility_id, v.id, v.patient_id, 'signed', 'Pusing',
                'Hipertensi', (SELECT id FROM iam.user_account LIMIT 1), 'dr. Contoh',
                '2026-03-02 03:00+00'
         FROM visit.visit v JOIN patient.patient p ON p.id = v.patient_id
         WHERE p.full_name = 'Budi Contoh'",
    )
    .execute(&pool)
    .await
    .unwrap();
    let q = json!({ "rows": ["recorded_by", "subjective", "assessment"], "measures": ["notes"] });
    let res = admin.post(&path, ask("notes", q.clone())).await;
    assert_eq!(
        res.body["rows"][0]["labels"],
        json!(["dr. Contoh", "Pusing", "Hipertensi"])
    );
    let mut cashier = user_with_role(&mut admin, &f, "kasir", "cashier").await;
    assert_eq!(
        cashier.post(&path, ask("notes", q)).await.status,
        StatusCode::FORBIDDEN
    );
}
