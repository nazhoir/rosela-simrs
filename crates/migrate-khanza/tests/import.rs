// SPDX-License-Identifier: AGPL-3.0-or-later
//! Importing the self-made sample database (`sample/khanza-sample.sql`,
//! made-up data) into a fresh Rosela database.
//!
//! Needs a MySQL or MariaDB server: set ROSELA_TEST_KHANZA_URL to an
//! account that may create databases, for example
//! `mysql://khanza_admin:admin@localhost:3306/mysql`. Without it the test
//! says so and passes.
#![allow(clippy::unwrap_used)]

use rosela_migrate_khanza::{Options, STAGES, Stage, run, source};
use sqlx::{Executor, PgPool};
use uuid::Uuid;

async fn sample(admin_url: &str) -> String {
    let name = format!("khanza_test_{}", Uuid::new_v4().simple());
    let admin = sqlx::MySqlPool::connect(admin_url).await.unwrap();
    admin
        .execute(format!("CREATE DATABASE {name}").as_str())
        .await
        .unwrap();
    let base = admin_url.rsplit_once('/').unwrap().0;
    let url = format!("{base}/{name}");
    let db = sqlx::MySqlPool::connect(&url).await.unwrap();
    let script = include_str!("../sample/khanza-sample.sql");
    // The sample has no semicolons inside values, so it splits on them.
    for stmt in script.split(";\n") {
        let body: String = stmt
            .lines()
            .filter(|l| !l.trim_start().starts_with("--"))
            .collect::<Vec<_>>()
            .join("\n");
        if !body.trim().is_empty() {
            db.execute(body.as_str()).await.unwrap();
        }
    }
    url
}

async fn facility(pool: &PgPool) -> Uuid {
    let id = Uuid::now_v7();
    sqlx::query("INSERT INTO core.facility (id, code, name, kind) VALUES ($1, 'RSC', 'RS Contoh', 'hospital_c')")
        .bind(id)
        .execute(pool)
        .await
        .unwrap();
    for (code, display) in [
        ("I10", "Essential (primary) hypertension"),
        ("E11.9", "Type 2 diabetes mellitus without complications"),
    ] {
        sqlx::query(
            "INSERT INTO terminology.icd10 (version, code, display) VALUES ('test', $1, $2)",
        )
        .bind(code)
        .bind(display)
        .execute(pool)
        .await
        .unwrap();
    }
    sqlx::query(
        "INSERT INTO terminology.active_version (system, version) VALUES ('icd10', 'test')",
    )
    .execute(pool)
    .await
    .unwrap();
    id
}

fn count(r: &rosela_migrate_khanza::ImportReport, entity: &str) -> (u64, u64, u64) {
    r.counts
        .iter()
        .find(|c| c.entity == entity)
        .map_or((0, 0, 0), |c| (c.written, c.already, c.rejected))
}

#[sqlx::test(migrator = "rosela_db::MIGRATOR")]
async fn the_sample_imports_once_and_a_dry_run_keeps_nothing(pool: PgPool) {
    let Ok(admin) = std::env::var("ROSELA_TEST_KHANZA_URL") else {
        eprintln!("ROSELA_TEST_KHANZA_URL is not set; skipping the import test");
        return;
    };
    let url = sample(&admin).await;
    let f = facility(&pool).await;
    let src = source::connect(&url).await.unwrap();
    let mut opts = Options {
        facility_id: f,
        apply: false,
        stages: STAGES.to_vec(),
    };

    // A dry run reports and keeps nothing.
    let dry = run(&src, &pool, &opts).await.unwrap();
    assert!(dry.dry_run);
    assert_eq!(count(&dry, "patient").0, 3, "{:?}", dry.counts);
    let kept: i64 = sqlx::query_scalar("SELECT count(*) FROM patient.patient")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(kept, 0);

    opts.apply = true;
    let r = run(&src, &pool, &opts).await.unwrap();
    assert_eq!(count(&r, "unit").0, 3);
    assert_eq!(count(&r, "employee").0, 3);
    assert_eq!(count(&r, "drug").0, 3);
    // 000004 has the NIK of 000001; 000005 has no birth date.
    assert_eq!(count(&r, "patient"), (3, 0, 2), "{:?}", r.rejected);
    assert_eq!(count(&r, "patient without NIK").0, 1);
    // The visit of a refused patient and the inpatient stay are refused.
    assert_eq!(count(&r, "visit"), (3, 0, 2), "{:?}", r.rejected);
    // Z99.9 is not in the ICD-10 list.
    assert_eq!(count(&r, "diagnosis"), (2, 0, 1), "{:?}", r.rejected);
    assert_eq!(count(&r, "vital signs").0, 2);
    assert_eq!(count(&r, "CPPT note").0, 2);
    assert_eq!(count(&r, "allergy").0, 1);
    assert!(r.notes.iter().any(|n| n.ends_with(": 1.")), "{:?}", r.notes);
    let csv = r.rejects_csv().unwrap();
    assert!(csv.contains("000005"), "{csv}");

    let row: (String, Option<String>, Option<String>, String) = sqlx::query_as(
        "SELECT full_name, nik, nik_absent_reason, mrn FROM patient.patient WHERE mrn = '00-00-00-03'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(row.0, "Anak Contoh");
    assert_eq!(row.1, None);
    assert_eq!(row.2.as_deref(), Some("not_recorded"));
    let next: i64 = sqlx::query_scalar("SELECT last_value FROM patient.mrn_sequence")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(next, 3);
    let visit: (String, String, String) = sqlx::query_as(
        "SELECT v.status, v.payer, v.source FROM visit.visit v
         JOIN patient.patient p ON p.id = v.patient_id WHERE p.mrn = '00-00-00-02'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(visit, ("finished".into(), "bpjs".into(), "import".into()));
    let note: (String, Option<String>, Option<String>) = sqlx::query_as(
        "SELECT author_name, subjective, plan FROM emr.progress_note
         WHERE subjective = 'Pusing sejak dua hari'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(note.0, "dr. Contoh Satu, Sp.PD");
    assert_eq!(note.2.as_deref(), Some("Kontrol dua minggu\nKurangi garam"));
    let primary: String =
        sqlx::query_scalar("SELECT code FROM emr.diagnosis WHERE kind = 'primary'")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(primary, "I10");
    covid19_is_kept(&pool, &r).await;
    let audited: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM audit.event WHERE action = 'migration.khanza.import'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(audited, 1);

    // A second run adds nothing.
    let again = run(&src, &pool, &opts).await.unwrap();
    assert_eq!(count(&again, "patient"), (0, 3, 2));
    assert_eq!(count(&again, "visit").0, 0);
    assert_eq!(count(&again, "examination").0, 0);
    assert_eq!(count(&again, "Covid-19 screening"), (0, 2, 1));
    assert_eq!(count(&again, "Covid-19 case"), (0, 2, 0));

    // One stage alone.
    opts.stages = vec![Stage::Patients];
    let one = run(&src, &pool, &opts).await.unwrap();
    assert!(one.counts.iter().all(|c| c.entity.starts_with("patient")));
    drop_db(&admin, &url).await;
}

/// Covid-19 records become signed forms, also those of stays that are not
/// imported.
async fn covid19_is_kept(pool: &PgPool, r: &rosela_migrate_khanza::ImportReport) {
    assert_eq!(
        count(r, "Covid-19 screening"),
        (2, 0, 1),
        "{:?}",
        r.rejected
    );
    assert_eq!(count(r, "Covid-19 case"), (2, 0, 0), "{:?}", r.rejected);
    assert_eq!(count(r, "Covid-19 care"), (2, 0, 0), "{:?}", r.rejected);
    assert_eq!(count(r, "Covid-19 certificate"), (1, 0, 0));
    let n = count(r, "Covid-19 records without an imported visit").0;
    assert_eq!(n, 4);

    type Kept = (
        Option<Uuid>,
        Option<String>,
        serde_json::Value,
        Option<String>,
        Option<String>,
        String,
        String,
    );
    let all: Vec<Kept> = sqlx::query_as(
        "SELECT visit_id, old_reference, answers, outcome, level, author_name,
                to_char(signed_at AT TIME ZONE 'Asia/Jakarta', 'YYYY-MM-DD HH24:MI')
         FROM emr.form_record r JOIN patient.patient p ON p.id = r.patient_id
         ORDER BY form_code, p.mrn, old_reference",
    )
    .fetch_all(pool)
    .await
    .unwrap();
    let [letter, inpatient, outpatient, died, other, claim_only, care] = all.as_slice() else {
        panic!("{all:?}");
    };
    assert_eq!(letter.2["igg"], "reactive");
    assert_eq!(letter.2["healthy"], true);
    assert_eq!(letter.2.get("unhealthy"), None);

    assert_eq!(inpatient.0, None);
    assert_eq!(inpatient.1.as_deref(), Some("2024/05/02/000004"));
    assert_eq!(inpatient.2["previous_visit"], "Klinik Contoh");
    assert_eq!(inpatient.2["arrival_date"], "2024-04-25");
    assert_eq!(
        inpatient.3.as_deref(),
        Some("PDP (pasien dalam pengawasan)")
    );
    assert_eq!(inpatient.4.as_deref(), Some("high"));
    // The employee is not in the old list.
    assert_eq!(inpatient.5, "Impor SIMRS-Khanza");

    assert!(outpatient.0.is_some());
    assert_eq!(outpatient.2["respiratory"], true);
    // He did not travel, so the date the old program filled in is left out.
    assert_eq!(outpatient.2.get("arrival_date"), None);
    assert_eq!(outpatient.5, "Ns. Perawat Contoh");
    assert_eq!(outpatient.6, "2024-05-02 00:00");

    assert_eq!(died.3.as_deref(), Some("Meninggal"));
    assert_eq!(died.2["case_status"], "confirmed");
    assert_eq!(
        died.2["diagnoses"],
        serde_json::json!([
            "U07.1 COVID-19, virus identified (primer)",
            "I10 Essential (primary) hypertension (sekunder)"
        ])
    );
    assert_eq!(died.6, "2024-05-03 10:30");
    assert_eq!(other.1.as_deref(), Some("000003"));
    assert_eq!(other.3.as_deref(), Some("Kasus dari data lama"));
    assert_eq!(other.2["patient_kind"], "Jenis Lain");

    assert_eq!(claim_only.2, serde_json::json!({"claim_no": "CV-CONTOH-2"}));
    assert_eq!(care.2["days_total"], 10);
    assert_eq!(care.2["body_bag"], true);
    assert_eq!(care.2["claim_no"], "CV-CONTOH-1");

    // What was imported cannot be changed afterwards.
    let err = sqlx::query("UPDATE emr.form_record SET old_reference = 'x'")
        .execute(pool)
        .await
        .unwrap_err();
    assert!(err.to_string().contains("signed form"), "{err}");
}

/// A database from before the pandemic has none of the tables.
#[sqlx::test(migrator = "rosela_db::MIGRATOR")]
async fn covid19_tables_may_be_missing(pool: PgPool) {
    let Ok(admin) = std::env::var("ROSELA_TEST_KHANZA_URL") else {
        return;
    };
    let url = sample(&admin).await;
    let db = sqlx::MySqlPool::connect(&url).await.unwrap();
    for t in ["deteksi_dini_corona", "pasien_corona", "diagnosa_corona"] {
        db.execute(format!("DROP TABLE {t}").as_str())
            .await
            .unwrap();
    }
    let opts = Options {
        facility_id: facility(&pool).await,
        apply: true,
        stages: STAGES.to_vec(),
    };
    let src = source::connect(&url).await.unwrap();
    let r = run(&src, &pool, &opts).await.unwrap();
    assert_eq!(count(&r, "Covid-19 screening"), (0, 0, 0));
    assert_eq!(count(&r, "Covid-19 care").0, 2);
    let note = "no table pasien_corona, diagnosa_corona.";
    assert!(r.notes.iter().any(|n| n.ends_with(note)), "{:?}", r.notes);
    drop_db(&admin, &url).await;
}

async fn drop_db(admin_url: &str, url: &str) {
    let name = url.rsplit_once('/').unwrap().1;
    let admin = sqlx::MySqlPool::connect(admin_url).await.unwrap();
    admin
        .execute(format!("DROP DATABASE {name}").as_str())
        .await
        .unwrap();
}

#[tokio::test]
async fn a_database_of_another_layout_is_refused() {
    let Ok(admin) = std::env::var("ROSELA_TEST_KHANZA_URL") else {
        return;
    };
    let pool = sqlx::MySqlPool::connect(&admin).await.unwrap();
    let name = format!("khanza_other_{}", Uuid::new_v4().simple());
    pool.execute(format!("CREATE DATABASE {name}").as_str())
        .await
        .unwrap();
    let base = admin.rsplit_once('/').unwrap().0;
    let url = format!("{base}/{name}");
    let db = sqlx::MySqlPool::connect(&url).await.unwrap();
    db.execute("CREATE TABLE pasien (no_rkm_medis varchar(15))")
        .await
        .unwrap();
    let err = source::connect(&url).await.unwrap_err();
    assert!(err.contains("pasien.nm_pasien"), "{err}");
    assert!(err.contains("table reg_periksa"), "{err}");
    drop_db(&admin, &url).await;
}
