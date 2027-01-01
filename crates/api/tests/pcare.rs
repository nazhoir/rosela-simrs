// SPDX-License-Identifier: AGPL-3.0-or-later
//! PCare, against a mock gateway: a visit is registered, its examination,
//! medicines and procedures are sent and corrected, and it is cancelled;
//! group activities with who came. All patient and BPJS data is made up.
#![allow(clippy::unwrap_used)]

mod common;

use common::bpjs_gateway::{CONS_ID, Mock, SECRET, mock_bpjs};
use common::*;
use http::StatusCode;
use serde_json::{Value, json};
use sqlx::PgPool;

const CARD: &str = "0001234567890";

async fn put(c: &mut Client, url: &str, body: Value) -> Value {
    let res = c.send("PUT", url, Some(body), true).await;
    assert!(res.status.is_success(), "{url}: {}", res.body);
    res.body
}

/// The bodies of the calls to this method and path, oldest first.
fn sent(mock: &Mock, method: &str, path: &str) -> Vec<Value> {
    let calls = mock.calls.lock().unwrap();
    calls
        .iter()
        .filter(|c| c.0 == method && c.1.starts_with(path))
        .map(|c| c.2.clone())
        .collect()
}

/// A facility that uses PCare: the client of its administrator.
async fn facility(pool: &PgPool) -> (Client, String, String, Mock) {
    let (_app, router) = app(pool.clone()).await;
    let mut admin = Client::new(router);
    let f = setup_and_login(&mut admin).await;
    seed_codes(pool).await;
    let (gateway, mock) = mock_bpjs().await;
    let base = format!("/api/v1/facilities/{f}");
    put(
        &mut admin,
        &format!("{base}/bpjs/services/pcare"),
        json!({ "enabled": true, "base_url": format!("{gateway}/pcare"), "cons_id": CONS_ID,
                "secret": SECRET, "user_key": "kunci-pengguna", "username": "faskes",
                "password": "sandi", "ppk_code": "0301B001" }),
    )
    .await;
    (admin, f, base, mock)
}

#[sqlx::test(migrator = "rosela_db::MIGRATOR")]
async fn a_visit_goes_to_pcare(pool: PgPool) {
    let (mut admin, f, base, mock) = facility(&pool).await;
    let (unit, employee, schedule) = clinic(&mut admin, &pool, &f, 10).await;
    let mut doctor = user_with_role(&mut admin, &f, "dokter", "doctor").await;
    let mut pharmacist = user_with_role(&mut admin, &f, "apoteker", "pharmacist").await;
    let codes = |kind: &str| format!("{base}/bpjs/codes/pcare/{kind}");

    let drug = post_ok(
        &mut admin,
        &format!("{base}/drugs"),
        json!({ "code": "AMLO-5", "name": "Amlodipin", "form": "tablet", "strength": "5 mg",
                "unit": "tablet", "price": "500.00" }),
    )
    .await["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let tariff = post_ok(
        &mut admin,
        &format!("{base}/tariffs"),
        json!({ "code": "EDUKASI", "name": "Konseling gizi", "amount": "25000" }),
    )
    .await["id"]
        .as_str()
        .unwrap()
        .to_owned();

    // Codes: what has none comes first, and one can be taken away again.
    let list = admin.get(&codes("polyclinic")).await.body;
    assert_eq!(list["items"][0]["id"], json!(unit));
    assert!(list["items"][0]["code"].is_null());
    put(
        &mut admin,
        &format!("{}/{drug}", codes("drug")),
        json!({ "code": "250000001", "name": "Amlodipin 5 mg" }),
    )
    .await;
    let list = admin.get(&format!("{}?q=amlo", codes("drug"))).await.body;
    assert_eq!(list["items"][0]["code_name"], "Amlodipin 5 mg");
    let res = admin
        .send(
            "PUT",
            &format!("{}/{unit}", codes("drug")),
            Some(json!({ "code": "1" })),
            true,
        )
        .await;
    assert_eq!(res.body["error"]["code"], "bpjs.code_target_not_found");
    assert_eq!(
        doctor.get(&codes("drug")).await.status,
        StatusCode::FORBIDDEN
    );

    let patient = post_ok(
        &mut admin,
        &format!("{base}/patients"),
        patient_body("3301010101010007", "Lina Contoh"),
    )
    .await["id"]
        .clone();
    let visit = post_ok(
        &mut admin,
        &format!("{base}/visits"),
        json!({ "patient_id": patient, "unit_id": unit, "schedule_id": schedule,
                "payer": "bpjs" }),
    )
    .await["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let v = |p: &str| format!("{base}/visits/{visit}/{p}");
    let seen = doctor.get(&v("bpjs/pcare")).await.body;
    assert_eq!(seen["available"], true);
    assert!(seen["registration"].is_null());

    // Registration needs the polyclinic's code and an active participant.
    let desk = |card: &str| {
        json!({ "card_number": card, "care": "outpatient", "sick": true, "complaint": "Pusing",
                "waist_cm": 80 })
    };
    let registration = v("bpjs/pcare/registration");
    let res = doctor.post(&registration, desk(CARD)).await;
    assert_eq!(res.body["error"]["code"], "bpjs.poli_unmapped");
    put(
        &mut admin,
        &format!("{}/{unit}", codes("polyclinic")),
        json!({ "code": "001" }),
    )
    .await;
    let res = doctor.post(&registration, desk("0000000000002")).await;
    assert_eq!(res.body["error"]["code"], "bpjs.participant_inactive");
    post_ok(
        &mut doctor,
        &v("vitals"),
        json!({ "systolic": 150, "diastolic": 90, "pulse": 82, "respiratory_rate": 18,
                "temperature": "36.7", "weight": "60", "height": "158" }),
    )
    .await;
    let state = doctor.post(&registration, desk(CARD)).await;
    assert_eq!(state.status, StatusCode::OK, "{}", state.body);
    assert_eq!(state.body["registration"]["queue_number"], "A1");
    let body = sent(&mock, "POST", "pendaftaran").pop().unwrap();
    assert_eq!(body["kdProviderPeserta"], "0301B001");
    assert_eq!(body["sistole"], 150);
    assert_eq!(body["lingkarPerut"], 80);
    assert_eq!(body["kdTkp"], "10");
    assert_eq!(body["tglDaftar"].as_str().unwrap().len(), 10);
    let res = doctor.post(&registration, desk(CARD)).await;
    assert_eq!(res.body["error"]["code"], "bpjs.pcare_registered");

    // The examination.
    let exam = json!({ "consciousness_code": "01", "discharge_code": "4", "prognosis_code": "02",
                       "food_allergy_code": "00", "air_allergy_code": "00",
                       "drug_allergy_code": "00",
                       "referral": { "planned_date": "2027-01-10", "provider_code": "0302R002",
                                     "provider_name": "RS CONTOH LAIN", "subspecialty_code": "3",
                                     "facility_type_code": "1", "reason": "complication",
                                     "reason_note": "Hipertensi berat" } });
    let examination = v("bpjs/pcare/examination");
    let res = doctor.post(&examination, exam.clone()).await;
    assert_eq!(res.body["error"]["code"], "bpjs.doctor_unmapped");
    put(
        &mut admin,
        &format!("{}/{employee}", codes("doctor")),
        json!({ "code": "90001" }),
    )
    .await;
    let res = doctor.post(&examination, exam.clone()).await;
    assert_eq!(res.body["error"]["code"], "emr.primary_diagnosis_required");
    for (code, kind) in [("I10", "primary"), ("E11.9", "secondary")] {
        post_ok(
            &mut doctor,
            &v("diagnoses"),
            json!({ "code": code, "kind": kind }),
        )
        .await;
    }
    let procedure = post_ok(
        &mut doctor,
        &v("procedures"),
        json!({ "code": "89.0", "tariff_id": tariff }),
    )
    .await["id"]
        .as_str()
        .unwrap()
        .to_owned();
    put(
        &mut doctor,
        &v("prescription"),
        json!({ "items": [{ "drug_id": drug, "dose": "1 tablet", "frequency": "2 x sehari",
                            "route": "oral", "quantity": "10" }] }),
    )
    .await;
    put(
        &mut doctor,
        &v("note"),
        json!({ "subjective": "Pusing tiga hari", "assessment": "Hipertensi", "plan": "Kurangi garam",
                "prognosis": "fair" }),
    )
    .await;
    post_ok(&mut doctor, &v("note/sign"), json!({ "finish": true })).await;
    let work = format!("{base}/pharmacy/prescriptions");
    let rx = pharmacist.get(&work).await.body["items"][0]["prescription_id"].clone();
    let one = format!("{work}/{}", rx.as_str().unwrap());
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
                "received_by": "Lina Contoh", "receiver_relation": "patient",
                "counselled": true }),
    )
    .await;

    let state = doctor.post(&examination, exam.clone()).await;
    assert_eq!(state.status, StatusCode::OK, "{}", state.body);
    let number = state.body["visit_number"].as_str().unwrap().to_owned();
    assert_eq!(state.body["suggested_prognosis"], "04");
    // The tariff has no code yet, which a person can fix and send again.
    assert_eq!(state.body["items"][0]["state"], "sent");
    assert_eq!(state.body["items"][1]["state"], "unmapped");
    let body = sent(&mock, "POST", "kunjungan/V1").pop().unwrap();
    assert_eq!(body["kdDiag1"], "I10");
    assert_eq!(body["kdDiag2"], "E11.9");
    assert_eq!(body["kdTacc"], 3);
    assert_eq!(body["anamnesa"], "Pusing tiga hari");
    assert_eq!(body["rujukLanjut"]["tglEstRujuk"], "10-01-2027");
    assert_eq!(body["rujukLanjut"]["subSpesialis"]["kdSubSpesialis1"], "3");
    let medicine = sent(&mock, "POST", "obat/kunjungan").pop().unwrap();
    assert_eq!(medicine["kdObat"], "250000001");
    assert_eq!(medicine["signa1"], 2);
    assert_eq!(medicine["signa2"], 1.0);
    assert_eq!(medicine["noKunjungan"], number);

    put(
        &mut admin,
        &format!("{}/{tariff}", codes("procedure")),
        json!({ "code": "05052" }),
    )
    .await;
    let state = doctor.post(&examination, exam.clone()).await.body;
    assert_eq!(state["visit_number"], number);
    assert_eq!(state["items"][1]["state"], "sent");
    let again = sent(&mock, "PUT", "kunjungan/V1").pop().unwrap();
    assert_eq!(again["noKunjungan"], number);
    // What was sent is not sent twice.
    assert_eq!(sent(&mock, "POST", "obat/kunjungan").len(), 1);

    // A procedure taken off the record is deleted there.
    let res = doctor
        .post(
            &v(&format!("procedures/{procedure}/remove")),
            json!({ "reason": "Salah pasien" }),
        )
        .await;
    assert!(res.status.is_success(), "{}", res.body);
    let state = doctor.post(&examination, exam).await.body;
    assert_eq!(state["items"].as_array().unwrap().len(), 1);
    assert_eq!(sent(&mock, "DELETE", "tindakan/").len(), 1);

    let state = doctor
        .post(
            &v("bpjs/pcare/cancel"),
            json!({ "reason": "Salah peserta" }),
        )
        .await;
    assert_eq!(state.status, StatusCode::OK, "{}", state.body);
    assert!(state.body["registration"].is_null());
    assert_eq!(
        sent(&mock, "DELETE", &format!("kunjungan/{number}")).len(),
        1
    );
    assert_eq!(
        sent(
            &mock,
            "DELETE",
            &format!("pendaftaran/peserta/{CARD}/tglDaftar/")
        )
        .len(),
        1
    );
}

#[sqlx::test(migrator = "rosela_db::MIGRATOR")]
async fn activities_and_questions(pool: PgPool) {
    let (mut admin, f, base, mock) = facility(&pool).await;
    let mut nurse = user_with_role(&mut admin, &f, "perawat", "nurse").await;
    let mut cashier = user_with_role(&mut admin, &f, "kasir", "cashier").await;

    let table = nurse
        .get(&format!("{base}/bpjs/lookups/pcare_consciousness"))
        .await
        .body;
    assert_eq!(table["rows"], json!([["01", "Compos mentis"]]));
    // PCare writes days backwards, and 204 is an empty list.
    let table = nurse
        .get(&format!(
            "{base}/bpjs/lookups/pcare_registrations?date=2027-01-05"
        ))
        .await
        .body;
    assert_eq!(table["rows"], json!([]));
    assert_eq!(
        sent(&mock, "GET", "pendaftaran/tglDaftar/05-01-2027").len(),
        1
    );
    let res = nurse
        .get(&format!("{base}/bpjs/lookups/pcare_allergies?allergy=9"))
        .await;
    assert_eq!(res.body["error"]["code"], "bpjs.choice_invalid");

    let activities = format!("{base}/bpjs/activities");
    let club = json!({ "club_code": "301", "club_name": "Prolanis Contoh", "club_kind": "diabetes",
                       "kind": "both", "held_on": "2027-01-05", "topic": "Kaki diabetes",
                       "speaker": "dr. Contoh", "location": "Aula", "cost": "150000" });
    assert_eq!(
        cashier.post(&activities, club.clone()).await.status,
        StatusCode::FORBIDDEN
    );
    let made = post_ok(&mut nurse, &activities, club).await;
    assert_eq!(made["number"], "27010000001");
    let body = sent(&mock, "POST", "kelompok/kegiatan").pop().unwrap();
    assert_eq!(body["kdKegiatan"], "11");
    assert_eq!(body["kdKelompok"], "01");
    assert_eq!(body["tglPelayanan"], "05-01-2027");

    let one = format!("{activities}/{}", made["id"].as_str().unwrap());
    let state = nurse
        .post(
            &format!("{one}/participants"),
            json!({ "card_number": CARD }),
        )
        .await
        .body;
    assert_eq!(state["participants"][0]["full_name"], "LINA CONTOH");
    let listed = nurse
        .get(&format!("{activities}?from=2027-01-01&to=2027-01-31"))
        .await
        .body;
    assert_eq!(listed["items"][0]["participants"][0]["card_number"], CARD);
    let state = nurse
        .send("DELETE", &format!("{one}/participants/{CARD}"), None, true)
        .await
        .body;
    assert_eq!(state["participants"], json!([]));
    let gone = nurse.send("DELETE", &one, None, true).await;
    assert_eq!(gone.status, StatusCode::NO_CONTENT);
    let gone = nurse.send("DELETE", &one, None, true).await;
    assert_eq!(gone.body["error"]["code"], "bpjs.activity_not_found");
}
