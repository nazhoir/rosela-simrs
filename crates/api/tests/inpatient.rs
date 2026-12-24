// SPDX-License-Identifier: AGPL-3.0-or-later
//! Inpatient care: rooms and beds, admission from the emergency department
//! and directly, prescriptions during the stay, moving between beds, the
//! discharge and the invoice with room days and doctors' visits. All
//! patient data here is made up.
#![allow(clippy::unwrap_used)]

mod common;

use common::*;
use http::StatusCode;
use serde_json::{Value, json};
use sqlx::PgPool;

fn id(res: &Res) -> String {
    res.body["id"].as_str().unwrap().to_owned()
}

async fn tariff(c: &mut Client, f: &str, code: &str, name: &str, amount: &str) -> String {
    let res = c
        .post(
            &format!("/api/v1/facilities/{f}/tariffs"),
            json!({ "code": code, "name": name, "amount": amount }),
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.body);
    id(&res)
}

async fn unit(c: &mut Client, f: &str, code: &str, name: &str, kind: &str) -> String {
    let res = c
        .post(
            &format!("/api/v1/facilities/{f}/units"),
            json!({ "code": code, "name": name, "kind": kind }),
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.body);
    id(&res)
}

fn bed<'a>(room: &'a Value, code: &str) -> &'a str {
    room["beds"]
        .as_array()
        .unwrap()
        .iter()
        .find(|b| b["code"] == code)
        .unwrap()["id"]
        .as_str()
        .unwrap()
}

#[sqlx::test(migrator = "rosela_db::MIGRATOR")]
async fn a_stay_from_admission_to_invoice(pool: PgPool) {
    let (_app, router) = app(pool.clone()).await;
    let mut admin = Client::new(router);
    let f = setup_and_login(&mut admin).await;
    seed_codes(&pool).await;
    let (_clinic, doctor_employee, _) = clinic(&mut admin, &pool, &f, 10).await;
    let mut doctor = user_with_role(&mut admin, &f, "dokter", "doctor").await;
    // The doctor's account is linked to their employee record, so their
    // notes count as doctors' visits.
    let res = admin.get(&format!("/api/v1/facilities/{f}/users")).await;
    let u = res.body["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|u| u["username"] == "dokter")
        .unwrap()
        .clone();
    let res = admin
        .send(
            "PUT",
            &format!("/api/v1/facilities/{f}/users/{}", u["id"].as_str().unwrap()),
            Some(json!({ "display_name": "dokter", "role_ids": u["role_ids"],
                         "employee_id": doctor_employee })),
            true,
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    let mut nurse = user_with_role(&mut admin, &f, "perawat", "nurse").await;
    let mut desk = user_with_role(&mut admin, &f, "admisi", "registration_officer").await;
    let mut cashier = user_with_role(&mut admin, &f, "kasir", "cashier").await;
    let base = format!("/api/v1/facilities/{f}/inpatient");

    // Wards, rooms and beds.
    let mawar = unit(&mut admin, &f, "RI-MAWAR", "Bangsal Mawar", "inpatient").await;
    let icu = unit(&mut admin, &f, "RI-ICU", "Ruang ICU", "inpatient").await;
    let igd = unit(
        &mut admin,
        &f,
        "IGD",
        "Instalasi Gawat Darurat",
        "emergency",
    )
    .await;
    let room = |unit: &str, code: &str, class: &str, sex: &str, beds: &[&str]| {
        json!({ "unit_id": unit, "code": code, "name": format!("Kamar {code}"),
                "care_class": class, "sex": sex, "beds": beds })
    };
    let res = nurse
        .post(
            &format!("{base}/rooms"),
            room(&mawar, "M101", "class_1", "female", &["A", "B"]),
        )
        .await;
    assert_eq!(res.status, StatusCode::FORBIDDEN);
    let res = admin
        .post(
            &format!("{base}/rooms"),
            room(&igd, "X1", "class_1", "mixed", &["A"]),
        )
        .await;
    assert_eq!(res.body["error"]["code"], "inpatient.unit_not_ward");
    let res = admin
        .post(
            &format!("{base}/rooms"),
            room(&mawar, "M101", "class_1", "female", &["A", "a"]),
        )
        .await;
    assert_eq!(res.body["error"]["code"], "inpatient.bed_code_duplicate");
    let res = admin
        .post(
            &format!("{base}/rooms"),
            room(&mawar, "M101", "class_1", "female", &["A", "B"]),
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.body);
    let m101 = res.body.clone();
    let res = admin
        .post(
            &format!("{base}/rooms"),
            room(&mawar, "M102", "class_3", "male", &["A"]),
        )
        .await;
    let m102 = res.body.clone();
    let res = admin
        .post(
            &format!("{base}/rooms"),
            room(&icu, "ICU1", "icu", "mixed", &["1"]),
        )
        .await;
    let icu1 = res.body.clone();
    let res = admin
        .post(
            &format!("{base}/rooms/{}/beds", id_of(&icu1)),
            json!({ "code": "2" }),
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.body);
    assert_eq!(res.body["beds"].as_array().unwrap().len(), 2);

    // Tariffs: a daily rate per class, the ward's admission fee and visit.
    let kelas1 = tariff(&mut admin, &f, "RI-K1", "Kamar kelas 1", "350000").await;
    let icu_t = tariff(&mut admin, &f, "RI-ICU", "Kamar ICU", "1200000").await;
    let adm = tariff(&mut admin, &f, "RI-ADM", "Administrasi rawat inap", "50000").await;
    let visite = tariff(
        &mut admin,
        &f,
        "RI-VISITE",
        "Visite dokter spesialis",
        "100000",
    )
    .await;
    for (class, t) in [("class_1", &kelas1), ("icu", &icu_t)] {
        let res = admin
            .send(
                "PUT",
                &format!("{base}/class-tariffs/{class}"),
                Some(json!({ "tariff_id": t })),
                true,
            )
            .await;
        assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    }
    for ward in [&mawar, &icu] {
        let res = admin
            .send(
                "PUT",
                &format!("/api/v1/facilities/{f}/billing/unit-tariffs/{ward}"),
                Some(json!({ "registration_tariff_id": adm, "consultation_tariff_id": visite })),
                true,
            )
            .await;
        assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    }

    let res = admin
        .post(
            &format!("/api/v1/facilities/{f}/patients"),
            patient_body("3301010101010007", "Lina Contoh"),
        )
        .await;
    let lina = id(&res);
    let mut body = patient_body("3301010101010015", "Sari Contoh");
    body["sex"] = json!("female");
    let res = admin
        .post(&format!("/api/v1/facilities/{f}/patients"), body)
        .await;
    let sari = id(&res);

    // A direct admission: the room must suit the patient's sex.
    let admit = |patient: &str, bed: &str| {
        json!({ "patient_id": patient, "bed_id": bed, "attending_id": doctor_employee,
                "origin": "direct", "admission_diagnosis": "Pneumonia" })
    };
    let admissions = format!("{base}/admissions");
    let res = desk.post(&admissions, admit(&lina, bed(&m102, "A"))).await;
    assert_eq!(res.body["error"]["code"], "inpatient.room_sex_mismatch");
    let res = desk
        .post(
            &admissions,
            json!({ "patient_id": lina, "bed_id": bed(&m101, "A"), "attending_id": doctor_employee,
                    "origin": "emergency", "admission_diagnosis": "Pneumonia" }),
        )
        .await;
    assert_eq!(res.body["error"]["code"], "inpatient.origin_visit_required");
    let res = desk.post(&admissions, admit(&lina, bed(&m101, "A"))).await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.body);
    let stay = res.body["visit"]["id"].as_str().unwrap().to_owned();
    assert_eq!(res.body["visit"]["status"], "in_exam");
    assert_eq!(res.body["visit"]["unit_name"], "Bangsal Mawar");
    assert_eq!(res.body["care_class"], "class_1");
    assert_eq!(res.body["length_of_stay"], 1);
    assert_eq!(res.body["stays"].as_array().unwrap().len(), 1);
    let res = desk.post(&admissions, admit(&lina, bed(&m101, "B"))).await;
    assert_eq!(res.body["error"]["code"], "inpatient.already_admitted");
    let res = desk.post(&admissions, admit(&sari, bed(&m101, "A"))).await;
    assert_eq!(res.body["error"]["code"], "inpatient.bed_unavailable");

    // The board shows who lies where.
    let res = nurse.get(&format!("{base}/board?unit_id={mawar}")).await;
    let beds = res.body["items"].as_array().unwrap();
    assert_eq!(beds.len(), 3);
    let a = beds
        .iter()
        .find(|b| b["bed_code"] == "A" && b["room_code"] == "M101")
        .unwrap();
    assert_eq!(a["status"], "occupied");
    assert_eq!(a["occupant"]["patient_name"], "Lina Contoh");

    // The stay uses the usual record; only the discharge ends it.
    let v = |p: &str| format!("/api/v1/facilities/{f}/visits/{stay}/{p}");
    doctor
        .send(
            "PUT",
            &v("note"),
            Some(json!({ "subjective": "Demam hari ke-3" })),
            true,
        )
        .await;
    let res = doctor
        .post(&v("note/sign"), json!({ "finish": true }))
        .await;
    assert_eq!(res.body["error"]["code"], "inpatient.discharge_required");
    let res = doctor
        .post(&v("note/sign"), json!({ "finish": false }))
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);

    // Prescriptions go to the pharmacy one after another.
    let res = admin
        .post(
            &format!("/api/v1/facilities/{f}/drugs"),
            json!({ "code": "CEF", "name": "Ceftriaxone", "form": "injection", "strength": "1 g",
                    "unit": "vial", "price": "25000.00" }),
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.body);
    let drug = id(&res);
    let rx = json!({ "items": [{ "drug_id": drug, "dose": "1 g", "frequency": "2 x 1",
                                  "route": "injection", "quantity": "2" }] });
    let res = doctor.post(&v("prescription/submit"), json!({})).await;
    assert_eq!(res.body["error"]["code"], "emr.prescription_not_draft");
    let res = doctor
        .send("PUT", &v("prescription"), Some(rx.clone()), true)
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    let res = doctor.post(&v("prescription/submit"), json!({})).await;
    assert_eq!(res.body["status"], "submitted", "{}", res.body);
    let res = doctor
        .send("PUT", &v("prescription"), Some(rx.clone()), true)
        .await;
    assert_eq!(res.body["status"], "draft", "{}", res.body);
    let res = doctor.get(&v("record")).await;
    assert_eq!(res.body["inpatient"], true, "{}", res.body);
    assert_eq!(res.body["prescription"]["status"], "draft");
    assert_eq!(
        res.body["earlier_prescriptions"].as_array().unwrap().len(),
        1
    );

    // Moving to intensive care; the class follows the room.
    let move_to = format!("{admissions}/{stay}/transfer");
    let res = nurse
        .post(&move_to, json!({ "bed_id": bed(&icu1, "1"), "reason": "" }))
        .await;
    assert_eq!(res.body["error"]["params"]["field"], "reason");
    let res = nurse
        .post(
            &move_to,
            json!({ "bed_id": bed(&icu1, "1"), "reason": "Gagal napas" }),
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    assert_eq!(res.body["care_class"], "icu");
    assert_eq!(res.body["visit"]["unit_name"], "Ruang ICU");
    assert_eq!(res.body["stays"].as_array().unwrap().len(), 2);
    assert!(!res.body["stays"][0]["ended_at"].is_null());
    let res = nurse.get(&format!("{base}/rooms")).await;
    let rooms = res.body["items"].as_array().unwrap();
    let m101_now = rooms.iter().find(|r| r["code"] == "M101").unwrap();
    let a = m101_now["beds"]
        .as_array()
        .unwrap()
        .iter()
        .find(|b| b["code"] == "A")
        .unwrap();
    assert_eq!(a["status"], "cleaning");

    // Cleaned beds come back by hand; occupied ones never.
    let bed_url = |b: &str| format!("{base}/beds/{b}");
    let res = nurse
        .send(
            "PUT",
            &bed_url(bed(&icu1, "1")),
            Some(json!({ "status": "available" })),
            true,
        )
        .await;
    assert_eq!(res.body["error"]["code"], "inpatient.bed_status_invalid");
    let res = nurse
        .send(
            "PUT",
            &bed_url(bed(&m101, "A")),
            Some(json!({ "status": "available" })),
            true,
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    let res = admin
        .send(
            "PUT",
            &format!("{base}/rooms/{}", id_of(&icu1)),
            Some(json!({ "name": "ICU", "care_class": "hcu", "sex": "mixed", "is_active": true })),
            true,
        )
        .await;
    assert_eq!(res.body["error"]["code"], "inpatient.room_occupied");

    // Discharge: by a doctor, with a primary diagnosis and the summary.
    let out = format!("{admissions}/{stay}/discharge");
    let summary = json!({ "kind": "on_advice", "condition": "improved",
                          "hospital_course": "Perbaikan klinis setelah antibiotik intravena",
                          "instructions": "Minum obat teratur", "follow_up": "Poli penyakit dalam 1 minggu" });
    let res = nurse.post(&out, summary.clone()).await;
    assert_eq!(res.status, StatusCode::FORBIDDEN);
    let res = doctor.post(&out, summary.clone()).await;
    assert_eq!(res.body["error"]["code"], "emr.primary_diagnosis_required");
    doctor
        .post(
            &v("diagnoses"),
            json!({ "code": "J06.9", "kind": "primary" }),
        )
        .await;
    let mut bad = summary.clone();
    bad["condition"] = json!("died");
    let res = doctor.post(&out, bad).await;
    assert_eq!(
        res.body["error"]["code"],
        "inpatient.discharge_condition_mismatch"
    );
    let res = doctor.post(&out, summary.clone()).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    assert_eq!(res.body["visit"]["status"], "finished");
    assert_eq!(res.body["discharge"]["kind"], "on_advice");
    assert!(res.body["bed_id"].is_null());
    let res = doctor.post(&out, summary.clone()).await;
    assert_eq!(res.body["error"]["code"], "inpatient.discharged");
    // The draft at discharge went to the pharmacy too; nothing was handed
    // over yet, so the cashier waits.
    let res = cashier.post(&v("invoice"), json!({})).await;
    assert_eq!(
        res.body["error"]["code"], "billing.pharmacy_pending",
        "{}",
        res.body
    );

    // From the emergency department: the disposition puts the patient on
    // the list waiting for a bed.
    let res = nurse
        .post(
            &format!("/api/v1/facilities/{f}/emergency/arrivals"),
            json!({ "unit_id": igd, "patient_id": sari, "arrival_mode": "walk_in",
                    "case_kind": "non_trauma", "chief_complaint": "Nyeri perut" }),
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.body);
    let er = res.body["visit"]["id"].as_str().unwrap().to_owned();
    doctor
        .post(
            &format!("/api/v1/facilities/{f}/visits/{er}/diagnoses"),
            json!({ "code": "I10", "kind": "primary" }),
        )
        .await;
    let res = doctor
        .post(
            &format!("/api/v1/facilities/{f}/emergency/visits/{er}/disposition"),
            json!({ "disposition": "admitted", "destination": "Bangsal Mawar",
                    "practitioner_id": doctor_employee }),
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    let res = desk.get(&format!("{base}/pending")).await;
    let pending = res.body["items"].as_array().unwrap();
    assert_eq!(pending.len(), 1, "{}", res.body);
    assert_eq!(pending[0]["visit_id"], er.as_str());
    assert_eq!(pending[0]["destination"], "Bangsal Mawar");
    let res = desk
        .post(
            &admissions,
            json!({ "patient_id": sari, "bed_id": bed(&m101, "B"), "attending_id": doctor_employee,
                    "origin": "emergency", "origin_visit_id": er, "admission_diagnosis": "Hipertensi" }),
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.body);
    let second = res.body["visit"]["id"].as_str().unwrap().to_owned();
    let res = desk.get(&format!("{base}/pending")).await;
    assert!(res.body["items"].as_array().unwrap().is_empty());

    // A one-day stay: admission fee, one day of class 1 and one visit.
    let v2 = |p: &str| format!("/api/v1/facilities/{f}/visits/{second}/{p}");
    doctor
        .send(
            "PUT",
            &v2("note"),
            Some(json!({ "subjective": "Nyeri berkurang" })),
            true,
        )
        .await;
    doctor
        .post(&v2("note/sign"), json!({ "finish": false }))
        .await;
    doctor
        .post(
            &v2("diagnoses"),
            json!({ "code": "I10", "kind": "primary" }),
        )
        .await;
    let res = doctor
        .post(&format!("{admissions}/{second}/discharge"), summary.clone())
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    assert_eq!(res.body["origin"], "emergency");
    assert_eq!(res.body["origin_visit_id"], er.as_str());
    let res = cashier
        .get(&format!("/api/v1/facilities/{f}/billing/day"))
        .await;
    let entries = res.body["entries"].as_array().unwrap();
    assert!(
        entries.iter().any(|e| e["visit_id"] == second.as_str()),
        "{}",
        res.body
    );
    let res = cashier.post(&v2("invoice"), json!({})).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    let lines = res.body["lines"].as_array().unwrap();
    let kinds: Vec<&str> = lines.iter().map(|l| l["kind"].as_str().unwrap()).collect();
    assert_eq!(
        kinds,
        ["registration", "room", "doctor_visit"],
        "{}",
        res.body
    );
    assert_eq!(lines[1]["quantity"], "1.00");
    assert_eq!(res.body["total"], "500000.00");

    // The census lists those still in a bed, and with `recent` the others.
    let res = nurse.get(&admissions).await;
    assert!(res.body["items"].as_array().unwrap().is_empty());
    let res = nurse.get(&format!("{admissions}?recent=true")).await;
    assert_eq!(res.body["items"].as_array().unwrap().len(), 2);
}

fn id_of(v: &Value) -> &str {
    v["id"].as_str().unwrap()
}
