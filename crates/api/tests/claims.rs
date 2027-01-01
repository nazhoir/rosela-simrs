// SPDX-License-Identifier: AGPL-3.0-or-later
//! INA-CBG claims against a mock VClaim and a mock E-Klaim that decrypts
//! and checks every request: an outpatient claim from preparing to sending,
//! and an inpatient claim with its admission SEP. All patient, BPJS and
//! claim data here is made up.
#![allow(clippy::unwrap_used)]

mod common;

use axum::body::Bytes;
use axum::extract::State;
use axum::response::{IntoResponse, Response};
use axum::{Json, Router};
use common::*;
use http::{HeaderMap, Method, StatusCode, Uri};
use rosela_integrations::{bpjs, eklaim};
use serde_json::{Value, json};
use sqlx::PgPool;
use std::sync::{Arc, Mutex};

const CONS_ID: &str = "12345";
const SECRET: &str = "rahasia-contoh";
const CODER_NIK: &str = "3301000000000099";

fn eklaim_key() -> String {
    "ab".repeat(32)
}

type Calls = Arc<Mutex<Vec<(String, Value)>>>;

#[derive(Clone, Default)]
struct VclaimMock {
    calls: Calls,
    seq: Arc<Mutex<u32>>,
}

fn vclaim_answer(headers: &HeaderMap, response: Value) -> Response {
    let ts = headers["X-timestamp"].to_str().unwrap();
    let sealed = bpjs::encrypt(CONS_ID, SECRET, ts, &response.to_string());
    Json(json!({ "metaData": { "code": "200", "message": "OK" }, "response": sealed }))
        .into_response()
}

async fn vclaim(
    State(m): State<VclaimMock>,
    method: Method,
    uri: Uri,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let ts = headers["X-timestamp"].to_str().unwrap();
    if headers["X-signature"] != bpjs::signature(CONS_ID, SECRET, ts).as_str() {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    let path = uri.path().trim_start_matches("/vclaim/").to_owned();
    let body: Value = serde_json::from_slice(&body).unwrap_or(Value::Null);
    m.calls.lock().unwrap().push((path.clone(), body));
    let parts: Vec<&str> = path.split('/').collect();
    match (method.as_str(), parts.as_slice()) {
        ("GET", ["Peserta", "nokartu", card, "tglSEP", _]) => vclaim_answer(
            &headers,
            json!({ "peserta": {
                "noKartu": card, "nama": "PESERTA CONTOH", "sex": "P", "tglLahir": "1972-03-14",
                "statusPeserta": { "kode": "0", "keterangan": "AKTIF" },
                "jenisPeserta": { "keterangan": "PEKERJA MANDIRI" },
                "hakKelas": { "kode": "2", "keterangan": "KELAS II" }
            } }),
        ),
        ("POST", ["SEP", "2.0", "insert"]) => {
            let n = {
                let mut n = m.seq.lock().unwrap();
                *n += 1;
                *n
            };
            vclaim_answer(
                &headers,
                json!({ "sep": { "noSep": format!("0301R0011226V{n:06}") } }),
            )
        }
        _ => StatusCode::NOT_FOUND.into_response(),
    }
}

#[derive(Clone, Default)]
struct EklaimMock {
    calls: Calls,
}

fn sealed(body: Value) -> Response {
    let key = eklaim::parse_key(&eklaim_key()).unwrap();
    eklaim::envelope(&eklaim::encrypt(&key, &body.to_string())).into_response()
}

fn ok(response: Value) -> Response {
    sealed(json!({ "metadata": { "code": 200, "message": "Ok" }, "response": response }))
}

async fn eklaim_ws(State(m): State<EklaimMock>, body: Bytes) -> Response {
    let key = eklaim::parse_key(&eklaim_key()).unwrap();
    let Ok(plain) = eklaim::decrypt(&key, std::str::from_utf8(&body).unwrap()) else {
        return Json(json!({ "metadata": { "code": 400, "message": "Decryption failed" } }))
            .into_response();
    };
    let request: Value = serde_json::from_str(&plain).unwrap();
    let method = request["metadata"]["method"].as_str().unwrap().to_owned();
    let data = request["data"].clone();
    m.calls.lock().unwrap().push((method.clone(), data.clone()));
    match method.as_str() {
        "new_claim" | "set_claim_data" | "reedit_claim" => ok(Value::Null),
        "grouper" => {
            let inpatient = m
                .calls
                .lock()
                .unwrap()
                .iter()
                .rev()
                .find(|c| c.0 == "set_claim_data")
                .is_some_and(|c| c.1["jenis_rawat"] == "1");
            ok(if inpatient {
                json!({ "cbg": { "code": "J-4-16-I", "description": "SIMPLE PNEUMONIA (RINGAN)",
                                 "tariff": "4120500" } })
            } else {
                json!({ "cbg": { "code": "Q-5-44-0", "description": "PENYAKIT KRONIS KECIL LAIN-LAIN",
                                 "tariff": "186200" } })
            })
        }
        "claim_final" if data["coder_nik"] != CODER_NIK => sealed(json!({
            "metadata": { "code": 400, "message": "NIK koder tidak terdaftar", "error_no": "E2101" }
        })),
        "claim_final" | "send_claim_individual" => ok(json!({ "data": [] })),
        _ => sealed(json!({ "metadata": { "code": 400, "message": "Unknown method" } })),
    }
}

fn last<'a>(calls: &'a [(String, Value)], method: &str) -> &'a Value {
    &calls.iter().rev().find(|c| c.0 == method).unwrap().1
}

#[sqlx::test(migrator = "rosela_db::MIGRATOR")]
async fn claims_from_record_to_bpjs(pool: PgPool) {
    let (_app, router) = app(pool.clone()).await;
    let mut admin = Client::new(router);
    let f = setup_and_login(&mut admin).await;
    seed_codes(&pool).await;
    let (unit, doctor_employee, schedule) = clinic(&mut admin, &pool, &f, 10).await;
    let mut desk = user_with_role(&mut admin, &f, "loket", "registration_officer").await;
    let mut doctor = user_with_role(&mut admin, &f, "dokter", "doctor").await;
    let mut coder = user_with_role(&mut admin, &f, "koder", "casemix_coder").await;
    let api = |p: &str| format!("/api/v1/facilities/{f}/{p}");

    let vclaim_mock = VclaimMock::default();
    let vclaim_url = serve(
        Router::new()
            .fallback(vclaim)
            .with_state(vclaim_mock.clone()),
    )
    .await;
    let eklaim_mock = EklaimMock::default();
    let eklaim_url = serve(
        Router::new()
            .route("/E-Klaim/ws.php", axum::routing::post(eklaim_ws))
            .with_state(eklaim_mock.clone()),
    )
    .await;

    // BPJS, the polyclinic and the doctor's codes, and the clinic's fees.
    let res = admin
        .send(
            "PUT",
            &api("bpjs/settings"),
            Some(json!({ "enabled": true, "environment": "development",
                         "vclaim_url": format!("{vclaim_url}/vclaim"), "cons_id": CONS_ID,
                         "ppk_code": "0301R001", "secret": SECRET, "user_key": "kunci-pengguna" })),
            true,
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    admin
        .send(
            "PUT",
            &api(&format!("bpjs/units/{unit}")),
            Some(json!({ "code": "INT" })),
            true,
        )
        .await;
    admin
        .send(
            "PUT",
            &api(&format!("bpjs/doctors/{doctor_employee}")),
            Some(json!({ "code": "12345" })),
            true,
        )
        .await;
    let reg = tariff(
        &mut admin,
        &f,
        "ADM-RJ",
        "Administrasi rawat jalan",
        "25000",
    )
    .await;
    let cons = tariff(&mut admin, &f, "KONS-SP", "Konsultasi spesialis", "150000").await;
    let res = admin
        .send(
            "PUT",
            &api(&format!("billing/unit-tariffs/{unit}")),
            Some(json!({ "registration_tariff_id": reg, "consultation_tariff_id": cons })),
            true,
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);

    // A tariff that belongs in another group of the claim.
    let res = admin
        .send(
            "PUT",
            &api(&format!("tariffs/{reg}")),
            Some(
                json!({ "name": "Administrasi rawat jalan", "amount": "25000",
                        "claim_category": "support", "kptl_code": "KP001" }),
            ),
            true,
        )
        .await;
    assert_eq!(
        res.body["tariff"]["claim_category"], "support",
        "{}",
        res.body
    );
    assert_eq!(res.body["tariff"]["kptl_code"], "KP001");

    // An outpatient BPJS visit with its SEP.
    let res = admin
        .post(
            &api("patients"),
            patient_body("3301010101010007", "Lina Contoh"),
        )
        .await;
    let lina = id(&res);
    let res = desk
        .post(
            &api("visits"),
            json!({ "patient_id": lina, "unit_id": unit, "schedule_id": schedule, "payer": "bpjs" }),
        )
        .await;
    let visit = id(&res);
    let referral_date =
        (time::OffsetDateTime::now_utc().date() - time::Duration::days(10)).to_string();
    let res = desk
        .post(
            &api(&format!("visits/{visit}/sep")),
            json!({ "card_number": "0001234567890", "basis": "primary_referral",
                    "referral_number": "0301B0011226P000123", "referral_date": referral_date,
                    "referral_ppk": "0301B001", "diagnosis_code": "I10",
                    "phone": "081200000001" }),
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.body);
    let sep = res.body["number"].as_str().unwrap().to_owned();

    // The claim waits until the visit is over and coded.
    let claims = api("claims");
    let res = coder.post(&claims, json!({ "visit_id": visit })).await;
    assert_eq!(res.body["error"]["code"], "claim.visit_not_finished");
    let res = doctor.post(&claims, json!({ "visit_id": visit })).await;
    assert_eq!(res.status, StatusCode::FORBIDDEN);
    let v = |p: &str| api(&format!("visits/{visit}/{p}"));
    doctor
        .post(&v("diagnoses"), json!({ "code": "I10", "kind": "primary" }))
        .await;
    doctor
        .send(
            "PUT",
            &v("note"),
            Some(json!({ "subjective": "Kontrol tensi" })),
            true,
        )
        .await;
    let res = doctor
        .post(&v("note/sign"), json!({ "finish": true }))
        .await;
    assert_eq!(res.body["status"], "finished", "{}", res.body);
    let res = coder.get(&claims).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    let candidates = res.body["candidates"].as_array().unwrap();
    assert_eq!(candidates.len(), 1, "{}", res.body);
    assert_eq!(candidates[0]["sep_number"], sep.as_str());
    assert_eq!(candidates[0]["service"], "outpatient");

    let res = coder.post(&claims, json!({ "visit_id": visit })).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    let claim = id(&res);
    assert_eq!(res.body["status"], "draft");
    assert_eq!(res.body["care_kind"], "outpatient");
    assert_eq!(res.body["care_class"], 3);
    assert_eq!(res.body["diagnoses"], json!(["I10"]));
    assert_eq!(res.body["total"], "175000.00");
    assert_eq!(res.body["tariffs"][0]["category"], "consultation");
    assert_eq!(
        res.body["tariffs"][1],
        json!({ "category": "support", "amount": "25000.00" })
    );
    let res = coder.get(&claims).await;
    assert!(res.body["candidates"].as_array().unwrap().is_empty());
    assert_eq!(res.body["claims"].as_array().unwrap().len(), 1);

    // E-Klaim has to be set up first; its key is never returned.
    let c = |p: &str| api(&format!("claims/{claim}/{p}"));
    let res = coder.post(&c("group"), json!({})).await;
    assert_eq!(res.body["error"]["code"], "claim.eklaim_not_configured");
    let eklaim = api("claims/eklaim");
    let mut settings = json!({ "enabled": true, "url": format!("{eklaim_url}/E-Klaim/ws.php"),
                               "encryption_key": "123", "coder_nik": "3301000000000000",
                               "tariff_code": "cs" });
    let res = coder
        .send("PUT", &eklaim, Some(settings.clone()), true)
        .await;
    assert_eq!(res.status, StatusCode::FORBIDDEN);
    let res = admin
        .send("PUT", &eklaim, Some(settings.clone()), true)
        .await;
    assert_eq!(res.body["error"]["code"], "claim.key_invalid");
    settings["encryption_key"] = json!(eklaim_key());
    let res = admin
        .send("PUT", &eklaim, Some(settings.clone()), true)
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    assert_eq!(res.body["has_key"], true);
    assert_eq!(res.body["tariff_code"], "CS");
    assert!(!res.body.to_string().contains(&eklaim_key()));

    // Grouping registers the claim, sends its data and runs the grouper.
    let res = coder.post(&c("group"), json!({})).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    assert_eq!(res.body["status"], "grouped");
    assert_eq!(res.body["cbg_code"], "Q-5-44-0");
    assert_eq!(res.body["cbg_tariff"], "186200.00");
    {
        let calls = eklaim_mock.calls.lock().unwrap();
        let methods: Vec<&str> = calls.iter().map(|c| c.0.as_str()).collect();
        assert_eq!(methods, ["new_claim", "set_claim_data", "grouper"]);
        let new = last(&calls, "new_claim");
        assert_eq!(new["nomor_sep"], sep.as_str());
        assert_eq!(new["nomor_kartu"], "0001234567890");
        assert_eq!(new["nama_pasien"], "Lina Contoh");
        let data = last(&calls, "set_claim_data");
        assert_eq!(data["jenis_rawat"], "2");
        assert_eq!(data["kelas_rawat"], "3");
        assert_eq!(data["diagnosa"], "I10");
        assert_eq!(data["procedure"], "#");
        assert_eq!(data["tarif_rs"]["konsultasi"], "150000.00");
        assert_eq!(data["tarif_rs"]["penunjang"], "25000.00");
        assert_eq!(data["tarif_rs"]["kamar"], "0");
        assert_eq!(data["kode_tarif"], "CS");
        assert_eq!(data["payor_cd"], "JKN");
    }
    // Grouping again does not register the claim twice.
    let res = coder.post(&c("group"), json!({})).await;
    assert_eq!(res.body["status"], "grouped", "{}", res.body);
    assert_eq!(
        eklaim_mock
            .calls
            .lock()
            .unwrap()
            .iter()
            .filter(|c| c.0 == "new_claim")
            .count(),
        1
    );

    // Finalising: E-Klaim refuses an unknown coder.
    let res = coder.post(&c("send"), json!({})).await;
    assert_eq!(res.body["error"]["code"], "claim.not_final");
    let res = coder.post(&c("final"), json!({})).await;
    assert_eq!(
        res.body["error"]["code"], "claim.eklaim_refused",
        "{}",
        res.body
    );
    assert_eq!(
        res.body["error"]["params"]["message"],
        "NIK koder tidak terdaftar"
    );
    settings["coder_nik"] = json!(CODER_NIK);
    settings["encryption_key"] = json!("");
    let res = admin.send("PUT", &eklaim, Some(settings), true).await;
    assert_eq!(res.body["has_key"], true, "{}", res.body);
    let res = coder.post(&c("final"), json!({})).await;
    assert_eq!(res.body["status"], "final", "{}", res.body);
    let res = coder.post(&claims, json!({ "visit_id": visit })).await;
    assert_eq!(res.body["error"]["code"], "claim.claim_final");
    let res = coder.post(&c("reopen"), json!({})).await;
    assert_eq!(res.body["status"], "grouped", "{}", res.body);
    let res = coder.post(&c("final"), json!({})).await;
    assert_eq!(res.body["status"], "final", "{}", res.body);
    let res = coder.post(&c("send"), json!({})).await;
    assert_eq!(res.body["status"], "sent", "{}", res.body);
    assert!(res.body["sent_at"].is_string());
    let res = coder.post(&c("reopen"), json!({})).await;
    assert_eq!(res.body["error"]["code"], "claim.not_final");
    let res = coder.get(&claims).await;
    let sent = res.body["totals"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["status"] == "sent")
        .unwrap()
        .clone();
    assert_eq!(sent["count"], 1, "{}", res.body);
    assert_eq!(sent["cbg_tariff"], "186200.00");

    // An inpatient: admitted from the polyclinic, with an admission SEP
    // referred from the outpatient SEP.
    let ward = admin
        .post(
            &api("units"),
            json!({ "code": "RI-MELATI", "name": "Bangsal Melati", "kind": "inpatient" }),
        )
        .await;
    let ward = id(&ward);
    let res = admin
        .post(
            &api("inpatient/rooms"),
            json!({ "unit_id": ward, "code": "ML1", "name": "Kamar ML1", "care_class": "class_2",
                    "sex": "mixed", "beds": ["A"] }),
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.body);
    let bed = res.body["beds"][0]["id"].as_str().unwrap().to_owned();
    let room_tariff = tariff(&mut admin, &f, "RI-K2", "Kamar kelas 2", "250000").await;
    admin
        .send(
            "PUT",
            &api("inpatient/class-tariffs/class_2"),
            Some(json!({ "tariff_id": room_tariff })),
            true,
        )
        .await;
    let res = admin
        .post(
            &api("patients"),
            patient_body("3301010101010015", "Sari Contoh"),
        )
        .await;
    let sari = id(&res);
    let res = desk
        .post(
            &api("visits"),
            json!({ "patient_id": sari, "unit_id": unit, "schedule_id": schedule, "payer": "bpjs" }),
        )
        .await;
    let outpatient = id(&res);
    let res = desk
        .post(
            &api(&format!("visits/{outpatient}/sep")),
            json!({ "card_number": "0001234567891", "basis": "primary_referral",
                    "referral_number": "0301B0011226P000124", "referral_date": referral_date,
                    "referral_ppk": "0301B001", "diagnosis_code": "J06.9",
                    "phone": "081200000002" }),
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.body);
    let outpatient_sep = res.body["number"].as_str().unwrap().to_owned();
    let res = desk
        .post(
            &api("inpatient/admissions"),
            json!({ "patient_id": sari, "bed_id": bed, "attending_id": doctor_employee,
                    "origin": "outpatient", "origin_visit_id": outpatient, "payer": "bpjs",
                    "entitled_class": "class_2", "admission_diagnosis": "Pneumonia" }),
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.body);
    let stay = res.body["visit"]["id"].as_str().unwrap().to_owned();
    let s = |p: &str| api(&format!("visits/{stay}/{p}"));
    let admission_sep = json!({ "card_number": "0001234567891", "basis": "admission",
                                "diagnosis_code": "J06.9", "phone": "081200000002" });
    let res = desk.post(&s("sep"), admission_sep.clone()).await;
    assert_eq!(
        res.body["error"]["code"], "bpjs.spri_required",
        "{}",
        res.body
    );
    let mut body = admission_sep.clone();
    body["basis"] = json!("control");
    body["control_number"] = json!("0301R0011226K000001");
    let res = desk.post(&s("sep"), body).await;
    assert_eq!(res.body["error"]["code"], "bpjs.basis_invalid");
    let mut body = admission_sep.clone();
    body["control_number"] = json!("0301R0011226S000001");
    let res = desk.post(&s("sep"), body).await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.body);
    assert_eq!(res.body["service"], "inpatient");
    assert_eq!(res.body["basis"], "admission");
    {
        let calls = vclaim_mock.calls.lock().unwrap();
        let t = &last(&calls, "SEP/2.0/insert")["request"]["t_sep"];
        assert_eq!(t["jnsPelayanan"], "1");
        assert_eq!(t["poli"]["tujuan"], "");
        assert_eq!(t["rujukan"]["asalRujukan"], "2");
        assert_eq!(t["rujukan"]["noRujukan"], outpatient_sep.as_str());
        assert_eq!(t["rujukan"]["ppkRujukan"], "0301R001");
        assert_eq!(t["skdp"]["noSurat"], "0301R0011226S000001");
        assert_eq!(t["dpjpLayan"], "12345");
    }

    // The polyclinic visit is claimed with the admission, after discharge.
    let res = coder.post(&claims, json!({ "visit_id": outpatient })).await;
    assert_eq!(res.body["error"]["code"], "claim.part_of_admission");
    let res = coder.post(&claims, json!({ "visit_id": stay })).await;
    assert_eq!(res.body["error"]["code"], "claim.not_discharged");
    doctor
        .post(
            &s("diagnoses"),
            json!({ "code": "J06.9", "kind": "primary" }),
        )
        .await;
    doctor
        .post(
            &s("diagnoses"),
            json!({ "code": "I10", "kind": "secondary" }),
        )
        .await;
    let res = doctor
        .post(
            &api(&format!("inpatient/admissions/{stay}/discharge")),
            json!({ "kind": "referred", "condition": "improved", "referred_to": "RS Rujukan Contoh", "reason": "Butuh fasilitas lanjutan",
                    "hospital_course": "Perbaikan klinis", "instructions": "Kontrol di rumah sakit rujukan" }),
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    let res = coder.get(&claims).await;
    let candidates = res.body["candidates"].as_array().unwrap();
    assert_eq!(candidates.len(), 1, "{}", res.body);
    assert_eq!(candidates[0]["visit_id"], stay.as_str());
    assert_eq!(candidates[0]["service"], "inpatient");
    let res = coder.post(&claims, json!({ "visit_id": stay })).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    let inpatient_claim = id(&res);
    assert_eq!(res.body["care_kind"], "inpatient");
    assert_eq!(res.body["care_class"], 2);
    assert_eq!(res.body["discharge_status"], 2);
    assert_eq!(res.body["diagnoses"], json!(["J06.9", "I10"]));
    let tariffs = res.body["tariffs"].as_array().unwrap();
    assert!(
        tariffs
            .iter()
            .any(|t| t["category"] == "room" && t["amount"] == "250000.00"),
        "{}",
        res.body
    );
    let res = coder
        .post(&api(&format!("claims/{inpatient_claim}/group")), json!({}))
        .await;
    assert_eq!(res.body["cbg_code"], "J-4-16-I", "{}", res.body);
    {
        let calls = eklaim_mock.calls.lock().unwrap();
        let data = last(&calls, "set_claim_data");
        assert_eq!(data["jenis_rawat"], "1");
        assert_eq!(data["kelas_rawat"], "2");
        assert_eq!(data["discharge_status"], "2");
        assert_eq!(data["diagnosa"], "J06.9#I10");
        assert_eq!(data["tarif_rs"]["kamar"], "250000.00");
    }

    // Preparing again drops the grouping, since the data may have changed.
    let res = coder.post(&claims, json!({ "visit_id": stay })).await;
    assert_eq!(res.body["status"], "draft", "{}", res.body);
    assert!(res.body["cbg_code"].is_null());
    let res = coder
        .post(&api(&format!("claims/{inpatient_claim}/final")), json!({}))
        .await;
    assert_eq!(res.body["error"]["code"], "claim.not_grouped");
}
