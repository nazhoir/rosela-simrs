// SPDX-License-Identifier: AGPL-3.0-or-later
//! Anatomical pathology and microbiology: specimens, drafts, releases,
//! corrections, the cashier and the antibiogram. All patient data here is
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
    analyst: Client,
    base: String,
    f: String,
    visits: Vec<String>,
}

/// Three patients in a clinic.
async fn fixture(pool: &PgPool) -> Fixture {
    let (_app, router) = app(pool.clone()).await;
    let mut admin = Client::new(router);
    let f = setup_and_login(&mut admin).await;
    let (unit, _doctor, schedule) = clinic(&mut admin, pool, &f, 10).await;
    let doctor = user_with_role(&mut admin, &f, "dokter", "doctor").await;
    let analyst = user_with_role(&mut admin, &f, "analis", "lab_analyst").await;
    let base = format!("/api/v1/facilities/{f}");
    let mut visits = Vec::new();
    for (nik, name) in [
        ("3301010101010005", "Ratna Contoh"),
        ("3301010101010013", "Sari Contoh"),
        ("3301010101010021", "Wati Contoh"),
    ] {
        let patient = id(&admin
            .post(&format!("{base}/patients"), patient_body(nik, name))
            .await);
        visits.push(id(&admin
            .post(
                &format!("{base}/visits"),
                json!({ "patient_id": patient, "unit_id": unit, "schedule_id": schedule }),
            )
            .await));
    }
    Fixture {
        admin,
        doctor,
        analyst,
        base,
        f,
        visits,
    }
}

async fn exam(c: &mut Client, base: &str, kind: &str, code: &str, tariff: Option<&str>) -> String {
    post_ok(
        c,
        &format!("{base}/lab/study-exams"),
        json!({ "kind": kind, "code": code, "name": code, "tariff_id": tariff }),
    )
    .await["id"]
        .as_str()
        .unwrap()
        .to_owned()
}

#[sqlx::test(migrator = "rosela_db::MIGRATOR")]
async fn a_biopsy_is_received_reported_and_corrected(pool: PgPool) {
    let Fixture {
        mut admin,
        mut doctor,
        mut analyst,
        base,
        f,
        visits,
    } = fixture(&pool).await;
    let price = tariff(&mut admin, &f, "PA-S", "Histopatologi", "350000.00").await;
    let histology = exam(&mut analyst, &base, "pathology", "HISTO", Some(&price)).await;
    let orders = format!("{base}/visits/{}/lab-studies", visits[0]);

    let body = json!({ "exam_id": histology, "priority": "routine", "specimen": "Jaringan payudara",
        "site": "Kuadran lateral atas kiri", "method": "Eksisi", "preparation": "Formalin 10%",
        "clinical_note": "Benjolan 2 cm" });
    assert_eq!(
        analyst.post(&orders, body.clone()).await.status,
        StatusCode::FORBIDDEN
    );
    let res = doctor
        .post(
            &orders,
            json!({ "exam_id": histology, "priority": "routine", "specimen": " " }),
        )
        .await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
    let study = post_ok(&mut doctor, &orders, body).await;
    assert!(study["number"].as_str().unwrap().starts_with("PA-"));
    let one = format!("{base}/lab/studies/{}", study["id"].as_str().unwrap());

    // It is on the work list until its report is released.
    let list = format!("{base}/lab/studies?kind=pathology");
    let open = |body: &Value| body["items"].as_array().unwrap().len();
    assert_eq!(open(&analyst.get(&list).await.body), 1);
    let micro = format!("{base}/lab/studies?kind=microbiology");
    assert_eq!(open(&analyst.get(&micro).await.body), 0);

    let report = |release: bool| {
        json!({ "findings": { "kind": "pathology", "macroscopic": "Jaringan 3 x 2 cm",
                 "microscopic": "Sel tersusun lobular, inti seragam" },
                "conclusion": "Fibroadenoma", "release": release })
    };
    let put = format!("{one}/report");
    let res = analyst.send("PUT", &put, Some(report(false)), true).await;
    assert_eq!(res.body["error"]["code"], "lab.not_collected");
    post_ok(
        &mut analyst,
        &format!("{one}/receive"),
        json!({ "note": "Fiksasi baik" }),
    )
    .await;

    // The analyst drafts; the doctor who ordered may read drafts only as a
    // validator, others not at all.
    let res = analyst.send("PUT", &put, Some(report(false)), true).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    assert_eq!(res.body["status"], "received");
    assert!(res.body["report"].is_null());
    assert_eq!(res.body["draft"]["conclusion"], "Fibroadenoma");
    let mut nurse = user_with_role(&mut admin, &f, "perawat", "nurse").await;
    let seen = nurse.get(&one).await.body;
    assert!(seen["draft"].is_null() && seen["report"].is_null());

    // Only a validator releases, and only a complete report.
    let res = analyst.send("PUT", &put, Some(report(true)), true).await;
    assert_eq!(res.status, StatusCode::FORBIDDEN);
    let mut incomplete = report(true);
    incomplete["findings"]["microscopic"] = json!("");
    let res = doctor.send("PUT", &put, Some(incomplete), true).await;
    assert_eq!(res.body["error"]["code"], "lab.findings_required");
    let mut other = report(true);
    other["findings"] = json!({ "kind": "microbiology", "growth": "no_growth" });
    let res = doctor.send("PUT", &put, Some(other), true).await;
    assert_eq!(res.body["error"]["code"], "lab.findings_other_kind");
    let res = doctor.send("PUT", &put, Some(report(true)), true).await;
    assert_eq!(res.body["status"], "reported", "{}", res.body);
    assert!(res.body["draft"].is_null());
    assert_eq!(open(&analyst.get(&list).await.body), 0);
    assert_eq!(
        nurse.get(&one).await.body["report"]["conclusion"],
        "Fibroadenoma"
    );

    // A correction needs a reason and keeps the earlier report.
    let mut fixed = report(true);
    fixed["conclusion"] = json!("Fibroadenoma dengan hiperplasia");
    let res = doctor.send("PUT", &put, Some(fixed.clone()), true).await;
    assert_eq!(res.body["error"]["code"], "lab.correction_reason_required");
    fixed["correction_reason"] = json!("Potongan ulang");
    let res = doctor.send("PUT", &put, Some(fixed), true).await;
    assert_eq!(res.body["report"]["correction_reason"], "Potongan ulang");
    assert_eq!(res.body["earlier_reports"][0]["conclusion"], "Fibroadenoma");
    let changed = sqlx::query("UPDATE lab.study_report SET conclusion = 'x'")
        .execute(&pool)
        .await;
    assert!(changed.is_err(), "the database keeps released reports");
    let res = doctor
        .post(&format!("{one}/cancel"), json!({ "reason": "Batal" }))
        .await;
    assert_eq!(res.body["error"]["code"], "lab.already_validated");

    // The cashier charges it once.
    sqlx::query(
        "UPDATE visit.visit SET status = 'finished', called_at = now(), exam_started_at = now(),
                finished_at = now()",
    )
    .execute(&pool)
    .await
    .unwrap();
    let mut cashier = user_with_role(&mut admin, &f, "kasir", "cashier").await;
    let bill = post_ok(
        &mut cashier,
        &format!("{base}/visits/{}/invoice", visits[0]),
        json!({}),
    )
    .await;
    let lab: Vec<&Value> = bill["lines"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|l| l["kind"] == "laboratory")
        .collect();
    assert_eq!(lab.len(), 1, "{bill}");
    assert_eq!(lab[0]["amount"], "350000.00");
}

#[sqlx::test(migrator = "rosela_db::MIGRATOR")]
async fn cultures_make_the_antibiogram(pool: PgPool) {
    let Fixture {
        mut doctor,
        mut analyst,
        base,
        visits,
        ..
    } = fixture(&pool).await;
    let culture = exam(&mut analyst, &base, "microbiology", "KULTUR", None).await;
    let mut studies = Vec::new();
    // The first patient has two cultures; only the first isolate counts.
    for visit in [&visits[0], &visits[0], &visits[1], &visits[2]] {
        let s = post_ok(
            &mut doctor,
            &format!("{base}/visits/{visit}/lab-studies"),
            json!({ "exam_id": culture, "priority": "urgent", "specimen": "Urine" }),
        )
        .await;
        let url = format!("{base}/lab/studies/{}", s["id"].as_str().unwrap());
        post_ok(&mut analyst, &format!("{url}/receive"), json!({})).await;
        studies.push(url);
    }
    let ecoli = |name: &str, results: &[(&str, &str)]| {
        let antibiotics: Vec<Value> = results
            .iter()
            .map(|(a, r)| json!({ "antibiotic": a, "result": r, "mic": "<=0.25" }))
            .collect();
        json!({ "findings": { "kind": "microbiology", "microscopy": "Batang Gram negatif",
                 "growth": "growth",
                 "isolates": [{ "organism": name, "quantity": "> 10^5 CFU/mL",
                                "antibiotics": antibiotics }] },
                "release": true })
    };
    let put = |n: usize| format!("{}/report", studies[n]);

    // Growth names an organism, and an antibiotic is tested once.
    let mut bad = ecoli("Escherichia coli", &[]);
    bad["findings"]["isolates"] = json!([]);
    let res = doctor.send("PUT", &put(0), Some(bad), true).await;
    assert_eq!(res.body["error"]["code"], "lab.growth_and_isolates");
    let twice = ecoli(
        "Escherichia coli",
        &[("Amikasin", "susceptible"), ("amikasin", "resistant")],
    );
    let res = doctor.send("PUT", &put(0), Some(twice), true).await;
    assert_eq!(res.body["error"]["code"], "lab.duplicate_antibiotic");

    for (n, name, amikacin, ampicillin) in [
        (0, "Escherichia coli", "susceptible", "resistant"),
        (1, "Escherichia coli", "resistant", "resistant"),
        (2, "escherichia coli", "resistant", "resistant"),
    ] {
        let body = ecoli(name, &[("Amikasin", amikacin), ("Ampisilin", ampicillin)]);
        let res = doctor.send("PUT", &put(n), Some(body), true).await;
        assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    }
    let none =
        json!({ "findings": { "kind": "microbiology", "growth": "no_growth" }, "release": true });
    let res = doctor.send("PUT", &put(3), Some(none), true).await;
    assert_eq!(res.body["status"], "reported", "{}", res.body);

    let url = format!("{base}/lab/antibiogram");
    let result = analyst.get(&url).await.body;
    let organisms = result["organisms"].as_array().unwrap();
    assert_eq!(organisms.len(), 1, "{result}");
    assert_eq!(organisms[0]["isolates"], 2);
    assert_eq!(
        organisms[0]["antibiotics"],
        json!([
            { "antibiotic": "Amikasin", "tested": 2, "susceptible": 1 },
            { "antibiotic": "Ampisilin", "tested": 2, "susceptible": 0 }
        ])
    );

    // A correction replaces the isolate it reported before.
    let mut fixed = ecoli("Klebsiella pneumoniae", &[("Amikasin", "susceptible")]);
    fixed["correction_reason"] = json!("Identifikasi ulang");
    doctor.send("PUT", &put(2), Some(fixed), true).await;
    let result = analyst.get(&url).await.body;
    let counts: Vec<(&str, i64)> = result["organisms"]
        .as_array()
        .unwrap()
        .iter()
        .map(|o| {
            (
                o["organism"].as_str().unwrap(),
                o["isolates"].as_i64().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        counts,
        [("Escherichia coli", 1), ("Klebsiella pneumoniae", 1)]
    );
    let result = analyst.get(&format!("{url}?specimen=Darah")).await.body;
    assert_eq!(result["organisms"], json!([]));
    let terms = analyst
        .get(&format!("{base}/lab/microbiology-terms"))
        .await
        .body;
    assert_eq!(terms["antibiotics"], json!(["Amikasin", "Ampisilin"]));
}
