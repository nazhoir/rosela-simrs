// SPDX-License-Identifier: AGPL-3.0-or-later
//! A BPJS gateway that checks the signature and encrypts its answers.

use super::serve;
use axum::body::Bytes;
use axum::extract::State;
use axum::response::{IntoResponse, Response};
use axum::{Json, Router};
use http::{HeaderMap, Method, StatusCode, Uri};
use rosela_integrations::bpjs;
use serde_json::{Value, json};
use std::sync::{Arc, Mutex};

pub const CONS_ID: &str = "12345";
pub const SECRET: &str = "rahasia-contoh";

#[derive(Clone, Default)]
pub struct Mock {
    /// Method, path and body of each call.
    pub calls: Arc<Mutex<Vec<(String, String, Value)>>>,
    seq: Arc<Mutex<u32>>,
}

fn answer(headers: &HeaderMap, code: &str, response: Option<Value>) -> Response {
    let ts = headers["X-timestamp"].to_str().unwrap();
    let response =
        response.map(|r| Value::String(bpjs::encrypt(CONS_ID, SECRET, ts, &r.to_string())));
    Json(json!({ "metaData": { "code": code, "message": if code == "200" { "OK" } else { "Data tidak ditemukan" } },
                 "response": response }))
    .into_response()
}

async fn answer_call(
    State(m): State<Mock>,
    method: Method,
    uri: Uri,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let ts = headers["X-timestamp"].to_str().unwrap();
    if headers["X-cons-id"] != CONS_ID
        || headers["X-signature"] != bpjs::signature(CONS_ID, SECRET, ts).as_str()
        || headers["user_key"] != "kunci-pengguna"
    {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    // PCare signs in as a user of the facility: "faskes:sandi:095".
    if uri.path().starts_with("/pcare/")
        && headers.get("X-authorization").and_then(|h| h.to_str().ok())
            != Some("Basic ZmFza2VzOnNhbmRpOjA5NQ==")
    {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    let path = uri
        .path()
        .trim_start_matches("/vclaim/")
        .trim_start_matches("/antrean/")
        .trim_start_matches("/icare/")
        .trim_start_matches("/pcare/")
        .trim_start_matches("/apotek/")
        .trim_start_matches("/record/")
        .to_owned();
    let body: Value = serde_json::from_slice(&body).unwrap_or(Value::Null);
    m.calls
        .lock()
        .unwrap()
        .push((method.to_string(), path.clone(), body));
    let parts: Vec<&str> = path.split('/').collect();
    let next = || {
        let mut n = m.seq.lock().unwrap();
        *n += 1;
        *n
    };
    match (method.as_str(), parts.as_slice()) {
        ("GET", ["Peserta", "nokartu", card, "tglSEP", _]) => {
            let active = *card != "0000000000002";
            answer(
                &headers,
                "200",
                Some(json!({ "peserta": {
                    "noKartu": card, "nik": "3301010101010007", "nama": "LINA CONTOH", "sex": "P",
                    "tglLahir": "1972-03-14",
                    "statusPeserta": { "kode": if active { "0" } else { "9" },
                                       "keterangan": if active { "AKTIF" } else { "TIDAK AKTIF" } },
                    "jenisPeserta": { "keterangan": "PEKERJA MANDIRI" },
                    "hakKelas": { "kode": "3", "keterangan": "KELAS III" },
                    "provUmum": { "kdProvider": "0301B001", "nmProvider": "PUSKESMAS CONTOH" },
                    "mr": { "noTelepon": "081200000001" }
                } })),
            )
        }
        ("GET", ["Rujukan", "List", "Peserta", _]) => {
            let date =
                (time::OffsetDateTime::now_utc().date() - time::Duration::days(10)).to_string();
            answer(
                &headers,
                "200",
                Some(json!({ "rujukan": [{
                    "noKunjungan": "0301B0011226P000123", "tglKunjungan": date,
                    "provPerujuk": { "kode": "0301B001", "nama": "PUSKESMAS CONTOH" },
                    "poliRujukan": { "kode": "INT", "nama": "PENYAKIT DALAM" },
                    "diagnosa": { "kode": "I10", "nama": "Essential (primary) hypertension" }
                }] })),
            )
        }
        ("GET", ["Rujukan", "RS", "List", "Peserta", _]) => answer(&headers, "201", None),
        ("POST", ["SEP", "2.0", "insert"]) => answer(
            &headers,
            "200",
            Some(json!({ "sep": { "noSep": format!("0301R0011226V{:06}", next()) } })),
        ),
        // The first record is refused, those after it are taken.
        ("POST", ["eclaim", "rekammedis", "insert"]) => {
            let earlier = m
                .calls
                .lock()
                .unwrap()
                .iter()
                .filter(|c| c.1 == path)
                .count();
            answer(&headers, if earlier > 1 { "200" } else { "400" }, None)
        }
        ("DELETE", ["SEP", "2.0", "delete"]) => answer(&headers, "200", None),
        ("POST", ["antrean", _]) => {
            Json(json!({ "metadata": { "code": 200, "message": "Ok" } })).into_response()
        }
        ("POST", ["RencanaKontrol", "insert"]) => answer(
            &headers,
            "200",
            Some(json!({ "noSuratKontrol": format!("0301R0011226K{:06}", next()) })),
        ),
        ("POST", ["RencanaKontrol", "InsertSPRI"]) => answer(
            &headers,
            "200",
            Some(json!({ "noSPRI": format!("0301R0011226K9{:05}", next()) })),
        ),
        ("POST", ["Rujukan", "2.0", "insert"]) => answer(
            &headers,
            "200",
            Some(json!({ "rujukan": { "noRujukan": format!("0301R0011226B{:06}", next()) } })),
        ),
        ("POST", ["Rujukan", "Khusus", "insert"]) => answer(
            &headers,
            "200",
            Some(json!({ "rujukan": { "norujukan": "0301B0011226P000123", "idrujukan": 77 } })),
        ),
        ("POST", ["PRB", "insert"]) => answer(
            &headers,
            "200",
            Some(json!({ "noSRB": format!("{:07}", next()) })),
        ),
        ("DELETE", ["RencanaKontrol", "Delete"] | ["Rujukan", "delete"] | ["PRB", "Delete"])
        | ("DELETE", ["Rujukan", "Khusus", "delete"]) => answer(&headers, "200", None),
        ("GET", ["referensi", "faskes", _, "2"]) => answer(
            &headers,
            "200",
            Some(json!({ "faskes": [{ "kode": "0302R002", "nama": "RS CONTOH LAIN" }] })),
        ),
        ("GET", ["ref", "poli"]) => answer(
            &headers,
            "200",
            Some(json!([{ "nmpoli": "Penyakit Dalam", "kdpoli": "INT" }])),
        ),
        ("GET", ["Monitoring", "Klaim", ..]) => answer(&headers, "201", None),
        ("POST", ["api", "rs", "validate"]) => answer(
            &headers,
            "200",
            Some(json!({ "url": "https://icare.example/history?token=contoh" })),
        ),
        ("GET", ["peserta", card]) => answer(
            &headers,
            "200",
            Some(
                json!({ "noKartu": card, "nama": "LINA CONTOH", "aktif": *card != "0000000000002",
                         "ketAktif": "PREMI",
                         "kdProviderPst": { "kdProvider": "0301B001",
                                            "nmProvider": "KLINIK CONTOH" } }),
            ),
        ),
        ("GET", ["kesadaran"]) => answer(
            &headers,
            "200",
            Some(json!({ "count": 1, "list": [{ "kdSadar": "01", "nmSadar": "Compos mentis" }] })),
        ),
        ("GET", ["pendaftaran", "tglDaftar", day, ..]) if day.len() == 10 => {
            answer(&headers, "204", None)
        }
        ("POST", ["pendaftaran"]) => answer(
            &headers,
            "201",
            Some(json!({ "field": "noUrut", "message": format!("A{}", next()) })),
        ),
        ("POST", ["kunjungan", "V1"]) => answer(
            &headers,
            "201",
            Some(json!([{ "field": "noKunjungan",
                          "message": format!("0301B0010127Y{:06}", next()) }])),
        ),
        ("PUT", ["kunjungan", "V1"]) => answer(&headers, "200", None),
        ("POST", ["obat", "kunjungan"]) => answer(
            &headers,
            "201",
            Some(json!([{ "field": "kdObatSK", "message": format!("{}", next()) }])),
        ),
        ("POST", ["tindakan"]) => answer(
            &headers,
            "201",
            Some(json!({ "field": "kdTindakanSK", "message": format!("{}", next()) })),
        ),
        ("POST", ["kelompok", "kegiatan"]) => answer(
            &headers,
            "201",
            Some(json!({ "field": "eduId", "message": "27010000001" })),
        ),
        ("POST", ["kelompok", "peserta"]) => answer(&headers, "201", None),
        (
            "DELETE",
            [
                "kunjungan" | "pendaftaran" | "obat" | "tindakan" | "kelompok",
                ..,
            ],
        ) => answer(&headers, "200", None),
        ("POST", ["sjpresep", "v3", "insert"]) => answer(
            &headers,
            "200",
            Some(json!({ "noApotik": format!("0301A0010127A{:06}", next()) })),
        ),
        ("POST", ["obatnonracikan" | "obatracikan", "v3", "insert"]) => {
            answer(&headers, "200", None)
        }
        ("DELETE", ["hapusresep"]) => answer(&headers, "200", None),
        ("POST", ["daftarresep"]) => answer(
            &headers,
            "200",
            Some(json!([{ "NORESEP": "00001", "NAMA": "LINA CONTOH" }])),
        ),
        _ => StatusCode::NOT_FOUND.into_response(),
    }
}

/// Its URL (VClaim under `/vclaim`, Antrean under `/antrean`, i-Care under
/// `/icare`) and its calls.
pub async fn mock_bpjs() -> (String, Mock) {
    let m = Mock::default();
    let app = Router::new().fallback(answer_call).with_state(m.clone());
    (serve(app).await, m)
}
