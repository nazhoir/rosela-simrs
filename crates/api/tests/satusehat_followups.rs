// SPDX-License-Identifier: AGPL-3.0-or-later
//! What follows a visit to SATUSEHAT, against a mock server: the parts of
//! the record, medicines handed over, immunisations, a culture reported
//! before the visit ended, and the switch that keeps it all off. All
//! patient data here is made up.
#![allow(clippy::unwrap_used)]

mod common;

use common::satusehat_mock::mock_satusehat;
use common::*;
use http::StatusCode;
use serde_json::{Value, json};
use sqlx::PgPool;

async fn put(c: &mut Client, url: &str, body: Value) -> Value {
    let res = c.send("PUT", url, Some(body), true).await;
    assert!(res.status.is_success(), "{url}: {}", res.body);
    res.body
}

/// The first resource of this type among the bundles.
fn find<'a>(bundles: &'a [Value], kind: &str) -> Option<&'a Value> {
    bundles
        .iter()
        .flat_map(|b| b["entry"].as_array().unwrap())
        .map(|e| &e["resource"])
        .find(|r| r["resourceType"] == kind)
}

#[sqlx::test(migrator = "rosela_db::MIGRATOR")]
async fn the_record_follows_the_visit(pool: PgPool) {
    let (app, router) = app(pool.clone()).await;
    let mut admin = Client::new(router);
    let f = setup_and_login(&mut admin).await;
    seed_codes(&pool).await;
    let base = format!("/api/v1/facilities/{f}");
    let (unit, employee, schedule) = clinic(&mut admin, &pool, &f, 10).await;
    let mut doctor = user_with_role(&mut admin, &f, "dokter", "doctor").await;
    let mut analyst = user_with_role(&mut admin, &f, "analis", "lab_analyst").await;
    let mut pharmacist = user_with_role(&mut admin, &f, "apoteker", "pharmacist").await;
    let handlers = rosela_worker::outbox::Handlers::builtin();
    let (mock, bundles) = mock_satusehat().await;

    // The doctor has a NIK, and their account belongs to that employee.
    put(
        &mut admin,
        &format!("{base}/employees/{employee}"),
        json!({ "full_name": "dr. Contoh Dokter, Sp.PD", "profession": "Dokter",
                "practitioner_kind": "specialist", "nik": "3301010101800009", "is_active": true }),
    )
    .await;
    let users = admin.get(&format!("{base}/users")).await.body;
    let account = users["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|u| u["username"] == "dokter")
        .unwrap()
        .clone();
    put(
        &mut admin,
        &format!("{base}/users/{}", account["id"].as_str().unwrap()),
        json!({ "display_name": "dokter", "role_ids": account["role_ids"],
                "employee_id": employee }),
    )
    .await;

    let settings = |extended: bool| {
        json!({ "enabled": true, "environment": "development", "extended": extended,
                "auth_url": format!("{mock}/oauth2/v1"), "base_url": format!("{mock}/fhir-r4/v1"),
                "organization_id": "10000004", "client_id": "client-1",
                "client_secret": "rahasia" })
    };
    let settings_url = format!("{base}/satusehat/settings");
    let saved = put(&mut admin, &settings_url, settings(false)).await;
    assert_eq!(saved["extended"], false);
    put(
        &mut admin,
        &format!("{base}/satusehat/locations/{unit}"),
        json!({ "location_id": "b017aa54-f1df-4ec2-9d84-8823815d7228" }),
    )
    .await;

    let drug = post_ok(
        &mut admin,
        &format!("{base}/drugs"),
        json!({ "code": "PARA-500", "name": "Paracetamol", "form": "tablet",
                "strength": "500 mg", "unit": "tablet", "price": "350.00",
                "kfa_code": "93001019" }),
    )
    .await["id"]
        .clone();
    let culture = post_ok(
        &mut analyst,
        &format!("{base}/lab/study-exams"),
        json!({ "kind": "microbiology", "code": "KULTUR", "name": "Kultur urine" }),
    )
    .await["id"]
        .clone();

    // Two visits alike: one while the switch is off, one after.
    let mut visits = Vec::new();
    for (nik, extended) in [("3301010101010002", false), ("3301010101010003", true)] {
        put(&mut admin, &settings_url, settings(extended)).await;
        bundles.lock().unwrap().clear();
        let patient = post_ok(
            &mut admin,
            &format!("{base}/patients"),
            patient_body(nik, "Wulan Contoh"),
        )
        .await["id"]
            .as_str()
            .unwrap()
            .to_owned();
        let visit = post_ok(
            &mut admin,
            &format!("{base}/visits"),
            json!({ "patient_id": patient, "unit_id": unit, "schedule_id": schedule }),
        )
        .await;
        let today = visit["visit_date"].as_str().unwrap().to_owned();
        let visit = visit["id"].as_str().unwrap().to_owned();
        let v = |p: &str| format!("{base}/visits/{visit}/{p}");
        let allergies = format!("{base}/patients/{patient}/allergies");
        post_ok(
            &mut doctor,
            &allergies,
            json!({ "substance": "Ibuprofen", "category": "medication", "reaction": "Ruam",
                    "severity": "mild" }),
        )
        .await;
        // Without a kind it stays here.
        post_ok(&mut doctor, &allergies, json!({ "substance": "Debu" })).await;
        post_ok(
            &mut doctor,
            &format!("{base}/patients/{patient}/immunizations"),
            json!({ "vaccine": "Influenza", "given_on": today, "dose_number": 1,
                    "batch_no": "AB12", "expires_on": "2030-01-01", "programme": "elective" }),
        )
        .await;
        // The culture is reported while the patient is still here.
        let study = post_ok(
            &mut doctor,
            &v("lab-studies"),
            json!({ "exam_id": culture, "priority": "routine", "specimen": "Urine" }),
        )
        .await;
        let study = format!("{base}/lab/studies/{}", study["id"].as_str().unwrap());
        post_ok(&mut analyst, &format!("{study}/receive"), json!({})).await;
        put(
            &mut doctor,
            &format!("{study}/report"),
            json!({ "findings": { "kind": "microbiology", "growth": "growth",
                        "isolates": [{ "organism": "Escherichia coli", "antibiotics": [
                            { "antibiotic": "Amikasin", "result": "susceptible" }] }] },
                    "release": true }),
        )
        .await;
        post_ok(
            &mut doctor,
            &v("diagnoses"),
            json!({ "code": "J06.9", "kind": "primary" }),
        )
        .await;
        put(
            &mut doctor,
            &v("prescription"),
            json!({ "items": [{ "drug_id": drug, "dose": "1 tablet", "frequency": "3 x 1",
                                "route": "oral", "quantity": "10" }] }),
        )
        .await;
        put(
            &mut doctor,
            &v("note"),
            json!({ "subjective": "Demam", "assessment": "ISPA", "plan": "Kontrol 3 hari",
                    "prognosis": "good" }),
        )
        .await;
        post_ok(&mut doctor, &v("note/sign"), json!({ "finish": true })).await;
        rosela_worker::outbox::drain(&app, &handlers).await.unwrap();
        visits.push(bundles.lock().unwrap().clone());
    }

    // Off: the visit and the culture that waited for it, nothing else.
    let kinds: Vec<&Value> = visits[0]
        .iter()
        .map(|b| &b["entry"][0]["resource"]["resourceType"])
        .collect();
    assert_eq!(kinds, ["Encounter", "ServiceRequest"]);
    let report = find(&visits[0], "DiagnosticReport").unwrap();
    assert_eq!(report["category"][0]["coding"][0]["code"], "MB");
    assert!(
        report["encounter"]["reference"]
            .as_str()
            .unwrap()
            .starts_with("Encounter/")
    );

    // On: the record follows, each part in a bundle of its own.
    let sent = &visits[1];
    let allergy = find(sent, "AllergyIntolerance").unwrap();
    assert_eq!(allergy["code"]["text"], "Ibuprofen");
    assert_eq!(allergy["category"][0], "medication");
    let impression = find(sent, "ClinicalImpression").unwrap();
    assert_eq!(
        impression["prognosisCodeableConcept"][0]["coding"][0]["code"],
        "PR000001"
    );
    assert_eq!(
        find(sent, "CarePlan").unwrap()["description"],
        "Kontrol 3 hari"
    );
    assert_eq!(
        find(sent, "Coverage").unwrap()["type"]["coding"][0]["code"],
        "pay"
    );
    let summary = find(sent, "Composition").unwrap();
    assert_eq!(summary["title"], "Resume Medis Rawat Jalan");
    assert_eq!(summary["section"].as_array().unwrap().len(), 3);
    assert!(find(sent, "Immunization").is_none());

    // The vaccine has no code yet, which a person can fix.
    let list = format!("{base}/satusehat/follow-ups");
    assert_eq!(doctor.get(&list).await.status, StatusCode::FORBIDDEN);
    let items = admin.get(&list).await.body["items"].clone();
    let failed = &items[0];
    assert_eq!(failed["kind"], "immunization");
    assert_eq!(failed["problem"], "code_missing");
    let resend = format!(
        "{list}/immunization/{}/resend",
        failed["order_id"].as_str().unwrap()
    );
    let terms = format!("{base}/satusehat/terms");
    let known = admin.get(&terms).await.body;
    assert_eq!(known["items"][0]["name"], "Influenza");
    assert!(known["items"][0]["code"].is_null());
    let bad = json!({ "kind": "vaccine", "local": "Influenza", "code": "VG45" });
    let res = admin.send("PUT", &terms, Some(bad), true).await;
    assert_eq!(res.body["error"]["code"], "satusehat.code_unknown");
    put(
        &mut admin,
        &terms,
        json!({ "kind": "vaccine", "local": "Influenza", "code": "93003730" }),
    )
    .await;
    bundles.lock().unwrap().clear();
    assert_eq!(
        admin.post(&resend, json!({})).await.status,
        StatusCode::ACCEPTED
    );
    rosela_worker::outbox::drain(&app, &handlers).await.unwrap();
    {
        let sent = bundles.lock().unwrap();
        let shot = find(&sent, "Immunization").unwrap();
        assert_eq!(shot["vaccineCode"]["coding"][0]["code"], "93003730");
        assert_eq!(shot["reasonCode"][0]["coding"][0]["code"], "IM-Pilihan");
        assert_eq!(shot["expirationDate"], "2030-01-01");
    }
    let res = admin.post(&resend, json!({})).await;
    assert_eq!(res.body["error"]["code"], "satusehat.already_sent");

    // The pharmacy hands the drugs over later.
    let base_rx = format!("{base}/pharmacy/prescriptions");
    let rx = pharmacist.get(&base_rx).await.body["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|x| x["mrn"] == items[0]["mrn"])
        .unwrap()["prescription_id"]
        .as_str()
        .unwrap()
        .to_owned();
    let one = format!("{base_rx}/{rx}");
    let item = pharmacist.get(&one).await.body["prescription"]["items"][0]["id"].clone();
    post_ok(
        &mut pharmacist,
        &format!("{one}/review"),
        json!({ "administrative": true, "pharmaceutical": true, "clinical": true }),
    )
    .await;
    post_ok(
        &mut pharmacist,
        &format!("{one}/dispense"),
        json!({ "items": [{ "prescription_item_id": item, "quantity": "10" }],
                "received_by": "Wulan Contoh", "receiver_relation": "patient",
                "counselled": true }),
    )
    .await;
    bundles.lock().unwrap().clear();
    rosela_worker::outbox::drain(&app, &handlers).await.unwrap();
    {
        let sent = bundles.lock().unwrap();
        let handed = find(&sent, "MedicationDispense").unwrap();
        assert_eq!(handed["substitution"]["wasSubstituted"], false);
        assert_eq!(handed["quantity"]["value"], 10.0);
        assert!(
            handed["authorizingPrescription"][0]["reference"]
                .as_str()
                .unwrap()
                .starts_with("MedicationRequest/")
        );
        let checked = find(&sent, "QuestionnaireResponse").unwrap();
        assert_eq!(checked["item"].as_array().unwrap().len(), 3);
        let takes = find(&sent, "MedicationStatement").unwrap();
        assert_eq!(takes["status"], "active");
        assert!(takes["effectivePeriod"]["end"].is_null());
        // The pharmacist's account is not linked to an employee.
        assert_eq!(
            handed["performer"][0]["actor"]["reference"],
            "Organization/10000004"
        );
    }
    let left = admin.get(&list).await.body;
    assert!(
        left["items"]
            .as_array()
            .unwrap()
            .iter()
            .all(|i| i["status"] == "sent"),
        "{left}"
    );
}

#[sqlx::test(migrator = "rosela_db::MIGRATOR")]
async fn a_diet_is_named_from_the_list(pool: PgPool) {
    let (_app, router) = app(pool.clone()).await;
    let mut admin = Client::new(router);
    let f = setup_and_login(&mut admin).await;
    let base = format!("/api/v1/facilities/{f}");
    let diet = post_ok(
        &mut admin,
        &format!("{base}/nutrition/diets"),
        json!({ "code": "DM", "name": "Diet DM 1700", "kind": "therapeutic" }),
    )
    .await["id"]
        .clone();
    let terms = format!("{base}/satusehat/terms");
    let known = admin.get(&terms).await.body;
    assert_eq!(known["items"][0]["local"], diet);
    assert_eq!(known["diets"][0]["code"], "OV000370");
    let set = |code: Value| json!({ "kind": "diet", "local": diet, "code": code });
    let res = admin
        .send("PUT", &terms, Some(set(json!("OV999999"))), true)
        .await;
    assert_eq!(res.body["error"]["code"], "satusehat.code_unknown");
    put(&mut admin, &terms, set(json!("OV000370"))).await;
    assert_eq!(admin.get(&terms).await.body["items"][0]["code"], "OV000370");
    // No code forgets it.
    put(&mut admin, &terms, set(Value::Null)).await;
    assert!(admin.get(&terms).await.body["items"][0]["code"].is_null());
}
