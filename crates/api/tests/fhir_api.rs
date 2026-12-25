// SPDX-License-Identifier: AGPL-3.0-or-later
//! The FHIR API for outside parties: registering a client, the client
//! credentials token, reading and searching Patient, Encounter, Condition,
//! Observation and DiagnosticReport, the limits on what a client may read
//! and which facility it sees, and the audit of every read. All patient
//! data here is made up.
#![allow(clippy::unwrap_used)]

mod common;

use axum::body::Body;
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use common::*;
use http::{Request, StatusCode, header};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use sqlx::PgPool;
use tower::ServiceExt;

const BASE: &str = "https://simrs.rs.example/fhir/r4";

struct Fhir {
    router: axum::Router,
}

impl Fhir {
    async fn call(&self, req: Request<Body>) -> (StatusCode, http::HeaderMap, Value) {
        let res = self.router.clone().oneshot(req).await.unwrap();
        let status = res.status();
        let headers = res.headers().clone();
        let bytes = res.into_body().collect().await.unwrap().to_bytes();
        (
            status,
            headers,
            serde_json::from_slice(&bytes).unwrap_or(Value::Null),
        )
    }

    async fn token(&self, id: &str, secret: &str) -> (StatusCode, Value) {
        let req = Request::post("/fhir/r4/auth/token")
            .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
            .header(
                header::AUTHORIZATION,
                format!("Basic {}", STANDARD.encode(format!("{id}:{secret}"))),
            )
            .body(Body::from("grant_type=client_credentials"))
            .unwrap();
        let (s, _, b) = self.call(req).await;
        (s, b)
    }

    async fn get(&self, path: &str, token: Option<&str>) -> (StatusCode, Value) {
        let mut req = Request::get(format!("/fhir/r4/{path}"));
        if let Some(t) = token {
            req = req.header(header::AUTHORIZATION, format!("Bearer {t}"));
        }
        let (s, h, b) = self.call(req.body(Body::empty()).unwrap()).await;
        if s == StatusCode::OK {
            assert!(
                h[header::CONTENT_TYPE]
                    .to_str()
                    .unwrap()
                    .starts_with("application/fhir+json")
            );
        }
        (s, b)
    }
}

fn resources(bundle: &Value) -> Vec<Value> {
    assert_eq!(bundle["resourceType"], "Bundle", "{bundle}");
    bundle["entry"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["resource"].clone())
        .collect()
}

#[sqlx::test(migrator = "rosela_db::MIGRATOR")]
async fn outside_parties_read_records_through_fhir(pool: PgPool) {
    let (_app, router) = app_with(pool.clone(), |c| {
        c.fhir.base_url = Some(format!("{BASE}/"));
    })
    .await;
    let fhir = Fhir {
        router: router.clone(),
    };
    let mut admin = Client::new(router.clone());
    let f = setup_and_login(&mut admin).await;
    seed_codes(&pool).await;
    let (unit, _doctor, schedule) = clinic(&mut admin, &pool, &f, 10).await;
    let mut doctor = user_with_role(&mut admin, &f, "dokter", "doctor").await;
    let mut nurse = user_with_role(&mut admin, &f, "perawat", "nurse").await;
    let api = |p: &str| format!("/api/v1/facilities/{f}/{p}");

    let res = admin
        .post(
            &api("patients"),
            patient_body("3301010101010007", "Lina Contoh"),
        )
        .await;
    let lina = res.body["id"].as_str().unwrap().to_owned();
    let mrn = res.body["mrn"].as_str().unwrap().to_owned();
    let birth = res.body["birth_date"].as_str().unwrap().to_owned();
    let res = admin
        .post(
            &api("visits"),
            json!({ "patient_id": lina, "unit_id": unit, "schedule_id": schedule }),
        )
        .await;
    let visit = res.body["id"].as_str().unwrap().to_owned();
    let res = doctor
        .post(
            &api(&format!("visits/{visit}/diagnoses")),
            json!({ "code": "I10", "kind": "primary" }),
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.body);
    sqlx::query(
        "WITH u AS (SELECT id FROM iam.user_account ORDER BY created_at LIMIT 1),
              t AS (INSERT INTO lab.test (id, facility_id, code, name, section, specimen,
                           value_type, unit, reference_low, reference_high, loinc_code)
                    VALUES (gen_random_uuid(), $1::uuid, 'GDS', 'Glukosa darah sewaktu',
                            'Kimia klinik', 'serum', 'numeric', 'mg/dL', 70, 140, '2345-7')
                    RETURNING id),
              o AS (INSERT INTO lab.order (id, facility_id, number, visit_id, patient_id,
                           ordered_by, priority, status, validated_at, validated_by, conclusion)
                    SELECT gen_random_uuid(), $1::uuid, 'LAB-2026-000001', $2::uuid, $3::uuid,
                           u.id, 'routine', 'validated', now(), u.id, 'Glukosa sedikit tinggi'
                    FROM u RETURNING id),
              i AS (INSERT INTO lab.order_item (id, facility_id, order_id, test_id, test_name,
                           section, specimen, value_type, unit, reference_low, reference_high,
                           loinc_code, position)
                    SELECT gen_random_uuid(), $1::uuid, o.id, t.id, 'Glukosa darah sewaktu',
                           'Kimia klinik', 'serum', 'numeric', 'mg/dL', 70, 140, '2345-7', 1
                    FROM o, t RETURNING id)
         INSERT INTO lab.result (id, facility_id, order_item_id, value_numeric, flag, entered_by)
         SELECT gen_random_uuid(), $1::uuid, i.id, 152.5, 'high', u.id FROM i, u",
    )
    .bind(&f)
    .bind(&visit)
    .bind(&lina)
    .execute(&pool)
    .await
    .unwrap();

    sqlx::query(
        "WITH u AS (SELECT id FROM iam.user_account ORDER BY created_at LIMIT 1),
              x AS (INSERT INTO radiology.exam (id, facility_id, code, name, modality, loinc_code)
                    VALUES (gen_random_uuid(), $1::uuid, 'THX', 'Foto toraks PA', 'CR', '36643-5')
                    RETURNING id),
              o AS (INSERT INTO radiology.order (id, facility_id, number, visit_id, patient_id,
                           exam_id, exam_name, modality, loinc_code, ordered_by, priority, status,
                           performed_at, study_instance_uid)
                    SELECT gen_random_uuid(), $1::uuid, 'RAD-2026-000001', $2::uuid, $3::uuid,
                           x.id, 'Foto toraks PA', 'CR', '36643-5', u.id, 'routine', 'reported',
                           now(), '1.2.826.0.1.3680043.2.1125.1'
                    FROM u, x RETURNING id)
         INSERT INTO radiology.report (id, facility_id, order_id, findings, impression,
                reported_by)
         SELECT gen_random_uuid(), $1::uuid, o.id, 'Cor dan pulmo dalam batas normal.',
                'Tidak tampak kelainan', u.id FROM o, u",
    )
    .bind(&f)
    .bind(&visit)
    .bind(&lina)
    .execute(&pool)
    .await
    .unwrap();

    // The capability statement is public.
    let (status, cap) = fhir.get("metadata", None).await;
    assert_eq!(status, StatusCode::OK, "{cap}");
    assert_eq!(cap["fhirVersion"], "4.0.1");
    assert_eq!(
        cap["rest"][0]["security"]["extension"][0]["extension"][0]["valueUri"],
        format!("{BASE}/auth/token")
    );

    // Registering parties.
    let res = nurse.get(&api("fhir/clients")).await;
    assert_eq!(res.status, StatusCode::FORBIDDEN);
    let res = admin
        .post(
            &api("fhir/clients"),
            json!({ "client_id": "rs-rujukan", "name": "RS Rujukan Contoh",
                    "purpose": "Rujukan pasien", "resource_types": ["Patient", "Pasien"] }),
        )
        .await;
    assert_eq!(res.body["error"]["code"], "fhir.resource_types_invalid");
    let res = admin
        .post(
            &api("fhir/clients"),
            json!({ "client_id": "rs-rujukan", "name": "RS Rujukan Contoh",
                    "purpose": "Melanjutkan perawatan pasien rujukan",
                    "resource_types": ["Patient", "Encounter", "Condition", "Observation",
                                       "DiagnosticReport"] }),
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.body);
    let rujukan = res.body["client"]["id"].as_str().unwrap().to_owned();
    let secret = res.body["client_secret"].as_str().unwrap().to_owned();
    let res = admin
        .post(
            &api("fhir/clients"),
            json!({ "client_id": "dinkes", "name": "Dinas Kesehatan Contoh",
                    "purpose": "Surveilans", "resource_types": ["Condition"] }),
        )
        .await;
    let dinkes_secret = res.body["client_secret"].as_str().unwrap().to_owned();
    let res = admin.get(&api("fhir/clients")).await;
    assert_eq!(res.body["items"].as_array().unwrap().len(), 2);
    assert!(!res.body.to_string().contains(&secret));

    // Tokens.
    let (status, body) = fhir.token("rs-rujukan", "salah").await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert_eq!(body["error"], "invalid_client");
    let (status, body) = fhir.token("rs-rujukan", &secret).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert!(
        body["scope"]
            .as_str()
            .unwrap()
            .contains("system/Patient.read")
    );
    let token = body["access_token"].as_str().unwrap().to_owned();
    let t = Some(token.as_str());
    let (status, body) = fhir.get(&format!("Patient/{lina}"), None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert_eq!(body["resourceType"], "OperationOutcome");

    // Patient by id, NIK, record number, and name with birth date.
    let (status, p) = fhir.get(&format!("Patient/{lina}"), t).await;
    assert_eq!(status, StatusCode::OK, "{p}");
    assert_eq!(p["name"][0]["text"], "Lina Contoh");
    assert_eq!(p["birthDate"], birth.as_str());
    assert!(p["identifier"].to_string().contains("3301010101010007"));
    // Telephone and address only go to parties that were given them.
    assert!(p.get("telecom").is_none(), "{p}");
    assert!(p.get("address").is_none(), "{p}");
    let (_, b) = fhir
        .get(
            "Patient?identifier=https://fhir.kemkes.go.id/id/nik|3301010101010007",
            t,
        )
        .await;
    assert_eq!(resources(&b).len(), 1, "{b}");
    assert_eq!(b["total"], 1);
    // A record number alone could be counted through, so it needs the
    // birth date as well.
    let (status, _) = fhir.get(&format!("Patient?identifier={mrn}"), t).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let (_, b) = fhir
        .get(&format!("Patient?identifier={mrn}&birthdate=1990-01-01"), t)
        .await;
    assert!(resources(&b).is_empty(), "{b}");
    let (_, b) = fhir
        .get(&format!("Patient?identifier={mrn}&birthdate={birth}"), t)
        .await;
    assert_eq!(resources(&b)[0]["id"], lina.as_str());
    let (_, b) = fhir
        .get(&format!("Patient?name=lina&birthdate={birth}"), t)
        .await;
    assert_eq!(resources(&b).len(), 1, "{b}");
    // Listing every patient is not possible.
    let (status, b) = fhir.get("Patient", t).await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{b}");
    let (status, _) = fhir.get("Patient?gender=female", t).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let (status, _) = fhir.get("Encounter", t).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let (status, _) = fhir.get("Medication?patient=x", t).await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    // The visit, its diagnosis and the laboratory results.
    let (_, b) = fhir
        .get(&format!("Encounter?patient=Patient/{lina}"), t)
        .await;
    let encounters = resources(&b);
    assert_eq!(encounters.len(), 1, "{b}");
    assert_eq!(encounters[0]["class"]["code"], "AMB");
    assert_eq!(
        encounters[0]["subject"]["reference"],
        format!("Patient/{lina}")
    );
    let (status, e) = fhir.get(&format!("Encounter/{visit}"), t).await;
    assert_eq!(status, StatusCode::OK, "{e}");
    let (_, b) = fhir.get(&format!("Condition?encounter={visit}"), t).await;
    let conditions = resources(&b);
    assert_eq!(conditions[0]["code"]["coding"][0]["code"], "I10", "{b}");
    let (_, b) = fhir
        .get(
            &format!("Observation?patient={lina}&category=laboratory"),
            t,
        )
        .await;
    let observations = resources(&b);
    assert_eq!(observations.len(), 1, "{b}");
    let o = &observations[0];
    assert_eq!(o["code"]["coding"][0]["code"], "2345-7");
    assert_eq!(o["valueQuantity"]["value"], 152.5);
    assert_eq!(o["valueQuantity"]["unit"], "mg/dL");
    assert_eq!(o["interpretation"][0]["coding"][0]["code"], "H");
    assert_eq!(o["referenceRange"][0]["low"]["value"], 70);
    let (_, b) = fhir
        .get(
            &format!("Observation?patient={lina}&category=vital-signs"),
            t,
        )
        .await;
    assert!(resources(&b).is_empty());
    let (_, b) = fhir
        .get(&format!("DiagnosticReport?patient={lina}&category=LAB"), t)
        .await;
    let reports = resources(&b);
    assert_eq!(reports.len(), 1, "{b}");
    assert_eq!(reports[0]["conclusion"], "Glukosa sedikit tinggi");
    assert_eq!(
        reports[0]["result"][0]["reference"],
        format!("Observation/{}", o["id"].as_str().unwrap())
    );
    let (_, b) = fhir
        .get(&format!("DiagnosticReport?patient={lina}&category=RAD"), t)
        .await;
    let rad = resources(&b);
    assert_eq!(rad.len(), 1, "{b}");
    assert_eq!(rad[0]["code"]["coding"][0]["code"], "36643-5");
    assert_eq!(rad[0]["conclusion"], "Tidak tampak kelainan");
    let findings = STANDARD
        .decode(rad[0]["presentedForm"][0]["data"].as_str().unwrap())
        .unwrap();
    assert_eq!(findings, b"Cor dan pulmo dalam batas normal.");
    let (_, b) = fhir
        .get(&format!("DiagnosticReport?encounter={visit}"), t)
        .await;
    assert_eq!(resources(&b).len(), 2, "{b}");
    // Paging.
    let (_, b) = fhir
        .get(&format!("Condition?patient={lina}&_count=1"), t)
        .await;
    assert_eq!(resources(&b).len(), 1);
    assert_eq!(
        b["link"][0]["url"],
        format!("{BASE}/Condition?patient={lina}&_count=1")
    );
    let (status, _) = fhir
        .get(&format!("Condition?patient={lina}&_count=x"), t)
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    // The health office may read conditions only.
    let (_, body) = fhir.token("dinkes", &dinkes_secret).await;
    let dinkes = body["access_token"].as_str().unwrap().to_owned();
    let (status, b) = fhir.get(&format!("Patient/{lina}"), Some(&dinkes)).await;
    assert_eq!(status, StatusCode::FORBIDDEN, "{b}");
    let (status, _) = fhir
        .get(&format!("Condition?patient={lina}"), Some(&dinkes))
        .await;
    assert_eq!(status, StatusCode::OK);

    // Another facility's party sees none of this facility's records.
    let res = admin
        .post(
            "/api/v1/facilities",
            json!({ "code": "KLINIK-2", "name": "Klinik Kedua", "kind": "clinic" }),
        )
        .await;
    let other = res.body["id"].as_str().unwrap().to_owned();
    let res = admin
        .post(
            &format!("/api/v1/facilities/{other}/fhir/clients"),
            json!({ "client_id": "lab-luar", "name": "Lab Luar", "purpose": "Uji",
                    "resource_types": ["Patient"] }),
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.body);
    let other_secret = res.body["client_secret"].as_str().unwrap().to_owned();
    let (_, body) = fhir.token("lab-luar", &other_secret).await;
    let outsider = body["access_token"].as_str().unwrap().to_owned();
    let (status, _) = fhir.get(&format!("Patient/{lina}"), Some(&outsider)).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let (_, b) = fhir
        .get("Patient?identifier=3301010101010007", Some(&outsider))
        .await;
    assert!(resources(&b).is_empty());

    // Every read is audited with the party.
    let reads: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM audit.event WHERE action = 'fhir.read'
           AND details->>'client_id' = 'rs-rujukan'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert!(reads >= 10, "{reads}");

    // Narrowing a client or rotating its secret ends its tokens.
    let res = admin
        .send(
            "PUT",
            &api(&format!("fhir/clients/{rujukan}")),
            Some(
                json!({ "name": "RS Rujukan Contoh", "purpose": "Melanjutkan perawatan",
                         "resource_types": ["Patient"], "include_contact": true,
                         "is_active": true }),
            ),
            true,
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    let (status, _) = fhir.get(&format!("Patient/{lina}"), t).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    let res = admin
        .post(&api(&format!("fhir/clients/{rujukan}/secret")), json!({}))
        .await;
    let new_secret = res.body["client_secret"].as_str().unwrap().to_owned();
    let (status, _) = fhir.token("rs-rujukan", &secret).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    let (status, body) = fhir.token("rs-rujukan", &new_secret).await;
    assert_eq!(status, StatusCode::OK);
    let token = body["access_token"].as_str().unwrap().to_owned();
    let (status, _) = fhir.get(&format!("Encounter/{visit}"), Some(&token)).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let (_, p) = fhir.get(&format!("Patient/{lina}"), Some(&token)).await;
    assert_eq!(p["telecom"][0]["value"], "081200000001", "{p}");
    assert_eq!(p["address"][0]["city"], "Kabupaten Contoh");
}

#[sqlx::test(migrator = "rosela_db::MIGRATOR")]
async fn the_fhir_api_is_off_without_a_base_url(pool: PgPool) {
    let (_app, router) = app(pool).await;
    let fhir = Fhir { router };
    let (status, b) = fhir.get("metadata", None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(b["resourceType"], "OperationOutcome");
    let (status, _) = fhir.token("x", "y").await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}
