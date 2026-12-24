// SPDX-License-Identifier: AGPL-3.0-or-later
//! Reading the old database. Only `SELECT`s, inside a read-only
//! transaction, page by page on each table's key. Every column is read as
//! text and parsed here, because old databases hold values such as the
//! date 0000-00-00 that a typed read would refuse.

use sqlx::mysql::{MySqlConnection, MySqlPool};
use sqlx::{Connection, Row};

pub const PAGE: i64 = 2_000;

pub type Result<T> = std::result::Result<T, sqlx::Error>;

#[derive(Debug, Clone)]
pub struct Poli {
    pub code: String,
    pub name: String,
    pub active: bool,
}

#[derive(Debug, Clone)]
pub struct Doctor {
    pub code: String,
    pub name: String,
    pub speciality: Option<String>,
    pub active: bool,
}

#[derive(Debug, Clone)]
pub struct Drug {
    pub code: String,
    pub name: String,
    pub unit: Option<String>,
    pub price: Option<String>,
    pub active: bool,
}

#[derive(Debug, Clone)]
pub struct Patient {
    pub mrn: String,
    pub name: String,
    pub nik: Option<String>,
    pub sex: String,
    pub birth_place: Option<String>,
    pub birth_date: Option<String>,
    pub mother: Option<String>,
    pub address: Option<String>,
    pub occupation: Option<String>,
    pub marital: Option<String>,
    pub religion: Option<String>,
    pub phone: Option<String>,
    pub education: Option<String>,
    pub family_name: Option<String>,
    pub village: Option<String>,
    pub district: Option<String>,
    pub regency: Option<String>,
    pub province: Option<String>,
}

#[derive(Debug, Clone)]
pub struct Visit {
    pub key: String,
    pub queue: Option<String>,
    pub date: Option<String>,
    pub time: Option<String>,
    pub doctor: Option<String>,
    pub mrn: String,
    pub poli: String,
    pub status: Option<String>,
    pub care: Option<String>,
    pub payer: Option<String>,
}

#[derive(Debug, Clone)]
pub struct Diagnosis {
    pub visit: String,
    pub code: String,
    pub care: String,
    pub priority: i64,
    pub case_status: Option<String>,
}

#[derive(Debug, Clone)]
pub struct Exam {
    pub visit: String,
    pub date: Option<String>,
    pub time: Option<String>,
    pub temperature: Option<String>,
    pub blood_pressure: Option<String>,
    pub pulse: Option<String>,
    pub respiration: Option<String>,
    pub height: Option<String>,
    pub weight: Option<String>,
    pub spo2: Option<String>,
    pub complaint: Option<String>,
    pub examination: Option<String>,
    pub allergy: Option<String>,
    pub assessment: Option<String>,
    pub plan: Option<String>,
    pub instruction: Option<String>,
    pub author: Option<String>,
}

/// Opens the source and checks that the tables and columns the importer
/// reads are there, so a different layout fails before anything is read.
pub async fn connect(url: &str) -> std::result::Result<MySqlPool, String> {
    let pool = sqlx::mysql::MySqlPoolOptions::new()
        .max_connections(2)
        .connect(url)
        .await
        .map_err(|e| format!("cannot connect to the source database: {e}"))?;
    let mut missing = Vec::new();
    for (table, columns) in REQUIRED {
        let rows = sqlx::query(
            "SELECT column_name AS c FROM information_schema.columns
             WHERE table_schema = DATABASE() AND table_name = ?",
        )
        .bind(table)
        .fetch_all(&pool)
        .await
        .map_err(|e| format!("cannot read the source database layout: {e}"))?;
        let have: Vec<String> = rows
            .iter()
            .filter_map(|r| r.try_get::<String, _>("c").ok())
            .map(|c| c.to_lowercase())
            .collect();
        if have.is_empty() {
            missing.push(format!("table {table}"));
            continue;
        }
        for c in *columns {
            if !have.iter().any(|h| h == c) {
                missing.push(format!("{table}.{c}"));
            }
        }
    }
    if missing.is_empty() {
        Ok(pool)
    } else {
        Err(format!(
            "the source database does not have the expected layout; missing: {}",
            missing.join(", ")
        ))
    }
}

const REQUIRED: &[(&str, &[&str])] = &[
    ("poliklinik", &["kd_poli", "nm_poli", "status"]),
    ("dokter", &["kd_dokter", "nm_dokter", "kd_sps", "status"]),
    ("spesialis", &["kd_sps", "nm_sps"]),
    ("penjab", &["kd_pj", "png_jawab"]),
    (
        "pasien",
        &[
            "no_rkm_medis",
            "nm_pasien",
            "no_ktp",
            "jk",
            "tmp_lahir",
            "tgl_lahir",
            "nm_ibu",
            "alamat",
            "pekerjaan",
            "stts_nikah",
            "agama",
            "no_tlp",
            "pnd",
            "namakeluarga",
            "kd_kel",
            "kd_kec",
            "kd_kab",
            "kd_prop",
        ],
    ),
    ("kelurahan", &["kd_kel", "nm_kel"]),
    ("kecamatan", &["kd_kec", "nm_kec"]),
    ("kabupaten", &["kd_kab", "nm_kab"]),
    ("propinsi", &["kd_prop", "nm_prop"]),
    (
        "reg_periksa",
        &[
            "no_reg",
            "no_rawat",
            "tgl_registrasi",
            "jam_reg",
            "kd_dokter",
            "no_rkm_medis",
            "kd_poli",
            "stts",
            "status_lanjut",
            "kd_pj",
        ],
    ),
    (
        "diagnosa_pasien",
        &[
            "no_rawat",
            "kd_penyakit",
            "status",
            "prioritas",
            "status_penyakit",
        ],
    ),
    (
        "pemeriksaan_ralan",
        &[
            "no_rawat",
            "tgl_perawatan",
            "jam_rawat",
            "suhu_tubuh",
            "tensi",
            "nadi",
            "respirasi",
            "tinggi",
            "berat",
            "spo2",
            "keluhan",
            "pemeriksaan",
            "alergi",
            "penilaian",
            "rtl",
            "instruksi",
            "nip",
        ],
    ),
    ("pegawai", &["nik", "nama"]),
    (
        "databarang",
        &["kode_brng", "nama_brng", "kode_sat", "ralan", "status"],
    ),
    ("kodesatuan", &["kode_sat", "satuan"]),
];

/// A connection whose transaction refuses writes, whatever the account
/// may do. Use an account with SELECT rights only all the same.
pub async fn read_only(pool: &MySqlPool) -> Result<MySqlConnection> {
    let opts = pool.connect_options();
    let mut c = MySqlConnection::connect_with(&opts).await?;
    sqlx::query("SET SESSION TRANSACTION READ ONLY")
        .execute(&mut c)
        .await?;
    Ok(c)
}

fn s(r: &sqlx::mysql::MySqlRow, i: usize) -> Option<String> {
    r.try_get::<Option<String>, _>(i).ok().flatten()
}

fn req(r: &sqlx::mysql::MySqlRow, i: usize) -> String {
    s(r, i).unwrap_or_default()
}

pub async fn polis(c: &mut MySqlConnection) -> Result<Vec<Poli>> {
    let rows = sqlx::query(
        "SELECT CAST(kd_poli AS CHAR), CAST(nm_poli AS CHAR), CAST(status AS CHAR)
         FROM poliklinik ORDER BY kd_poli",
    )
    .fetch_all(c)
    .await?;
    Ok(rows
        .iter()
        .map(|r| Poli {
            code: req(r, 0),
            name: req(r, 1),
            active: s(r, 2).as_deref() != Some("0"),
        })
        .collect())
}

pub async fn doctors(c: &mut MySqlConnection) -> Result<Vec<Doctor>> {
    let rows = sqlx::query(
        "SELECT CAST(d.kd_dokter AS CHAR), CAST(d.nm_dokter AS CHAR), CAST(s.nm_sps AS CHAR),
                CAST(d.status AS CHAR)
         FROM dokter d LEFT JOIN spesialis s ON s.kd_sps = d.kd_sps ORDER BY d.kd_dokter",
    )
    .fetch_all(c)
    .await?;
    Ok(rows
        .iter()
        .map(|r| Doctor {
            code: req(r, 0),
            name: req(r, 1),
            speciality: s(r, 2),
            active: s(r, 3).as_deref() != Some("0"),
        })
        .collect())
}

pub async fn drugs(c: &mut MySqlConnection) -> Result<Vec<Drug>> {
    let rows = sqlx::query(
        "SELECT CAST(b.kode_brng AS CHAR), CAST(b.nama_brng AS CHAR), CAST(k.satuan AS CHAR),
                CAST(b.ralan AS CHAR), CAST(b.status AS CHAR)
         FROM databarang b LEFT JOIN kodesatuan k ON k.kode_sat = b.kode_sat
         ORDER BY b.kode_brng",
    )
    .fetch_all(c)
    .await?;
    Ok(rows
        .iter()
        .map(|r| Drug {
            code: req(r, 0),
            name: req(r, 1),
            unit: s(r, 2),
            price: s(r, 3),
            active: s(r, 4).as_deref() != Some("0"),
        })
        .collect())
}

/// The payers: code to name.
pub async fn payers(c: &mut MySqlConnection) -> Result<Vec<(String, String)>> {
    let rows = sqlx::query("SELECT CAST(kd_pj AS CHAR), CAST(png_jawab AS CHAR) FROM penjab")
        .fetch_all(c)
        .await?;
    Ok(rows.iter().map(|r| (req(r, 0), req(r, 1))).collect())
}

/// The author names of examination notes: employee number to name.
pub async fn staff_names(c: &mut MySqlConnection) -> Result<Vec<(String, String)>> {
    let rows = sqlx::query(
        "SELECT CAST(nik AS CHAR), CAST(nama AS CHAR) FROM pegawai
         UNION SELECT CAST(kd_dokter AS CHAR), CAST(nm_dokter AS CHAR) FROM dokter",
    )
    .fetch_all(c)
    .await?;
    Ok(rows.iter().map(|r| (req(r, 0), req(r, 1))).collect())
}

pub async fn patients(c: &mut MySqlConnection, after: &str) -> Result<Vec<Patient>> {
    let rows = sqlx::query(
        "SELECT CAST(p.no_rkm_medis AS CHAR), CAST(p.nm_pasien AS CHAR), CAST(p.no_ktp AS CHAR),
                CAST(p.jk AS CHAR), CAST(p.tmp_lahir AS CHAR), CAST(p.tgl_lahir AS CHAR),
                CAST(p.nm_ibu AS CHAR), CAST(p.alamat AS CHAR), CAST(p.pekerjaan AS CHAR),
                CAST(p.stts_nikah AS CHAR), CAST(p.agama AS CHAR), CAST(p.no_tlp AS CHAR),
                CAST(p.pnd AS CHAR), CAST(p.namakeluarga AS CHAR), CAST(kel.nm_kel AS CHAR),
                CAST(kec.nm_kec AS CHAR), CAST(kab.nm_kab AS CHAR), CAST(prop.nm_prop AS CHAR)
         FROM pasien p
         LEFT JOIN kelurahan kel ON kel.kd_kel = p.kd_kel
         LEFT JOIN kecamatan kec ON kec.kd_kec = p.kd_kec
         LEFT JOIN kabupaten kab ON kab.kd_kab = p.kd_kab
         LEFT JOIN propinsi prop ON prop.kd_prop = p.kd_prop
         WHERE p.no_rkm_medis > ? ORDER BY p.no_rkm_medis LIMIT ?",
    )
    .bind(after)
    .bind(PAGE)
    .fetch_all(c)
    .await?;
    Ok(rows
        .iter()
        .map(|r| Patient {
            mrn: req(r, 0),
            name: req(r, 1),
            nik: s(r, 2),
            sex: req(r, 3),
            birth_place: s(r, 4),
            birth_date: s(r, 5),
            mother: s(r, 6),
            address: s(r, 7),
            occupation: s(r, 8),
            marital: s(r, 9),
            religion: s(r, 10),
            phone: s(r, 11),
            education: s(r, 12),
            family_name: s(r, 13),
            village: s(r, 14),
            district: s(r, 15),
            regency: s(r, 16),
            province: s(r, 17),
        })
        .collect())
}

pub async fn visits(c: &mut MySqlConnection, after: &str) -> Result<Vec<Visit>> {
    let rows = sqlx::query(
        "SELECT CAST(no_rawat AS CHAR), CAST(no_reg AS CHAR), CAST(tgl_registrasi AS CHAR),
                CAST(jam_reg AS CHAR), CAST(kd_dokter AS CHAR), CAST(no_rkm_medis AS CHAR),
                CAST(kd_poli AS CHAR), CAST(stts AS CHAR), CAST(status_lanjut AS CHAR),
                CAST(kd_pj AS CHAR)
         FROM reg_periksa WHERE no_rawat > ? ORDER BY no_rawat LIMIT ?",
    )
    .bind(after)
    .bind(PAGE)
    .fetch_all(c)
    .await?;
    Ok(rows
        .iter()
        .map(|r| Visit {
            key: req(r, 0),
            queue: s(r, 1),
            date: s(r, 2),
            time: s(r, 3),
            doctor: s(r, 4),
            mrn: req(r, 5),
            poli: req(r, 6),
            status: s(r, 7),
            care: s(r, 8),
            payer: s(r, 9),
        })
        .collect())
}

/// Diagnoses after the key `(no_rawat, kd_penyakit, status)`.
pub async fn diagnoses(
    c: &mut MySqlConnection,
    after: &(String, String, String),
) -> Result<Vec<Diagnosis>> {
    let rows = sqlx::query(
        "SELECT CAST(no_rawat AS CHAR), CAST(kd_penyakit AS CHAR), CAST(status AS CHAR),
                CAST(prioritas AS CHAR), CAST(status_penyakit AS CHAR)
         FROM diagnosa_pasien
         WHERE (no_rawat, kd_penyakit, CAST(status AS CHAR)) > (?, ?, ?)
         ORDER BY no_rawat, kd_penyakit, CAST(status AS CHAR) LIMIT ?",
    )
    .bind(&after.0)
    .bind(&after.1)
    .bind(&after.2)
    .bind(PAGE)
    .fetch_all(c)
    .await?;
    Ok(rows
        .iter()
        .map(|r| Diagnosis {
            visit: req(r, 0),
            code: req(r, 1),
            care: req(r, 2),
            priority: s(r, 3).and_then(|p| p.parse().ok()).unwrap_or(2),
            case_status: s(r, 4),
        })
        .collect())
}

/// Outpatient examinations after the key `(no_rawat, tgl_perawatan, jam_rawat)`.
pub async fn exams(c: &mut MySqlConnection, after: &(String, String, String)) -> Result<Vec<Exam>> {
    let rows = sqlx::query(
        "SELECT CAST(no_rawat AS CHAR), CAST(tgl_perawatan AS CHAR), CAST(jam_rawat AS CHAR),
                CAST(suhu_tubuh AS CHAR), CAST(tensi AS CHAR), CAST(nadi AS CHAR),
                CAST(respirasi AS CHAR), CAST(tinggi AS CHAR), CAST(berat AS CHAR),
                CAST(spo2 AS CHAR), CAST(keluhan AS CHAR), CAST(pemeriksaan AS CHAR),
                CAST(alergi AS CHAR), CAST(penilaian AS CHAR), CAST(rtl AS CHAR),
                CAST(instruksi AS CHAR), CAST(nip AS CHAR)
         FROM pemeriksaan_ralan
         WHERE (no_rawat, CAST(tgl_perawatan AS CHAR), CAST(jam_rawat AS CHAR)) > (?, ?, ?)
         ORDER BY no_rawat, CAST(tgl_perawatan AS CHAR), CAST(jam_rawat AS CHAR) LIMIT ?",
    )
    .bind(&after.0)
    .bind(&after.1)
    .bind(&after.2)
    .bind(PAGE)
    .fetch_all(c)
    .await?;
    Ok(rows
        .iter()
        .map(|r| Exam {
            visit: req(r, 0),
            date: s(r, 1),
            time: s(r, 2),
            temperature: s(r, 3),
            blood_pressure: s(r, 4),
            pulse: s(r, 5),
            respiration: s(r, 6),
            height: s(r, 7),
            weight: s(r, 8),
            spo2: s(r, 9),
            complaint: s(r, 10),
            examination: s(r, 11),
            allergy: s(r, 12),
            assessment: s(r, 13),
            plan: s(r, 14),
            instruction: s(r, 15),
            author: s(r, 16),
        })
        .collect())
}
