// SPDX-License-Identifier: AGPL-3.0-or-later
//! Covid-19 records: screenings, cases with their diagnoses, care for the
//! claim, and certificates.
//!
//! They become signed clinical forms under the codes that Rosela uses for
//! new ones, so a patient's history and the registers show old and new
//! together. The words of the time (ODP, PDP, OTG) are kept as they were:
//! the definitions in `forms/` belong to the old data alone, and each
//! record keeps the one it was filled with.
//!
//! Most of these patients were inpatients, whose stays are not imported.
//! Their records carry the old registration number instead of a visit.

use crate::source::PAGE;
use crate::target::{IMPORTED_BY, Imported, Importer, Tgt, parse_date, parse_time, src, tgt};
use crate::{Error, Stage, map};
use rosela_clinical_forms::{Answers, Definition, Subject, digest, evaluate};
use serde_json::Value;
use sqlx::Row;
use sqlx::mysql::{MySqlConnection, MySqlRow};
use time::{OffsetDateTime, PrimitiveDateTime, Time};
use uuid::Uuid;

/// One kind of record: where it is and what it becomes.
struct Kind {
    /// In the report and in `integration.import_key`.
    entity: &'static str,
    /// The table whose rows are imported, then the others it needs.
    tables: &'static [&'static str],
    definition: &'static str,
    /// Pages through the rows by the first column, the key. The second is
    /// the patient's record number.
    sql: &'static str,
    read: fn(&OldRow) -> Old,
}

/// A row read as text by column name.
struct OldRow(MySqlRow);

impl OldRow {
    fn text(&self, column: &str) -> Option<String> {
        let v: Option<String> = self.0.try_get(column).ok().flatten();
        map::text(v.as_deref())
    }

    fn date(&self, column: &str) -> Option<Value> {
        parse_date(self.text(column).as_deref()).map(|d| Value::from(d.to_string()))
    }

    fn yes_no(&self, column: &str) -> Option<Value> {
        match self.text(column)?.as_str() {
            "Ya" => Some(Value::Bool(true)),
            "Tidak" => Some(Value::Bool(false)),
            _ => None,
        }
    }

    fn string(&self, column: &str) -> Option<Value> {
        self.text(column).map(Value::from)
    }

    fn number(&self, column: &str) -> Option<Value> {
        let n: i64 = self.text(column)?.parse().ok()?;
        (n > 0).then(|| Value::from(n))
    }
}

/// What a row says, before it is checked against its form.
struct Old {
    answers: Answers,
    /// Employee number of whoever made the record.
    author: Option<String>,
    /// Day and time of the record, tried in order.
    when: Vec<(Option<String>, Option<String>)>,
    /// The number of a certificate.
    number: Option<String>,
}

fn answers<const N: usize>(list: [(&str, Option<Value>); N]) -> Answers {
    list.into_iter()
        .filter_map(|(id, v)| Some((id.to_owned(), v?)))
        .collect()
}

fn choice(v: Option<&str>) -> Option<Value> {
    v.map(Value::from)
}

/// The case status that a name from the old reference lists stands for.
/// Names it does not know stay as text only.
fn case_status(name: &str) -> Option<&'static str> {
    let n = name.to_lowercase();
    Some(match n.as_str() {
        "odp" => "odp",
        "pdp" => "pdp",
        "otg" => "otg",
        _ if n.contains("konfirmasi") || n.contains("positif") => "confirmed",
        _ if n.contains("probable") || n.contains("probabel") => "probable",
        _ if n.contains("suspek") || n.contains("suspect") => "suspected",
        _ if n.contains("kontak erat") => "close_contact",
        _ if n.contains("discarded") => "discarded",
        _ if n.contains("pemantauan") => "odp",
        _ if n.contains("pengawasan") => "pdp",
        _ if n.contains("tanpa gejala") => "otg",
        _ => return None,
    })
}

/// How a stay ended, from the name in the old reference list.
fn ending(name: &str) -> Option<&'static str> {
    let n = name.to_lowercase();
    Some(match () {
        () if n.contains("meninggal") => "died",
        () if n.contains("sembuh") || n.contains("selesai") => "recovered",
        () if n.contains("rujuk") => "referred",
        () if n.contains("aps") || n.contains("paksa") || n.contains("permintaan") => {
            "against_advice"
        }
        () if n.contains("dirawat") || n.contains("perawatan") => "in_care",
        () => return None,
    })
}

fn screening(r: &OldRow) -> Old {
    let symptoms = ["gejala_demam", "gejala_batuk", "gejala_sesak"]
        .iter()
        .any(|c| r.yes_no(c) == Some(Value::Bool(true)));
    let travelled = r.yes_no("faktor_riwayat_perjalanan") == Some(Value::Bool(true));
    let conclusion = match r.text("kesimpulan").as_deref() {
        Some("ODP") => Some("odp"),
        Some("PDP") => Some("pdp"),
        Some("OTG") => Some("otg"),
        Some("Bukan ketiganya") => Some("none"),
        _ => None,
    };
    let follow_up = match r.text("tindak_lanjut").as_deref() {
        Some("Rujuk") => Some("referred"),
        Some("Rawat Inap") => Some("inpatient"),
        Some("Rawat Jalan") => Some("outpatient"),
        _ => None,
    };
    Old {
        answers: answers([
            ("fever", r.yes_no("gejala_demam")),
            ("respiratory", r.yes_no("gejala_batuk")),
            ("dyspnoea", r.yes_no("gejala_sesak")),
            // The old program always wrote both dates, so they mean
            // something only next to a symptom or a journey.
            (
                "onset_date",
                r.date("gejala_tanggal_pertama").filter(|_| symptoms),
            ),
            ("previous_illness", r.string("gejala_riwayat_sakit")),
            ("previous_visit", r.string("gejala_riwayat_periksa")),
            ("travel", r.yes_no("faktor_riwayat_perjalanan")),
            ("travel_area", r.string("faktor_asal_daerah")),
            (
                "arrival_date",
                r.date("faktor_tanggal_kedatangan").filter(|_| travelled),
            ),
            ("contact_case", r.yes_no("faktor_paparan_kontakpositif")),
            ("contact_suspected", r.yes_no("faktor_paparan_kontakpdp")),
            ("health_facility", r.yes_no("faktor_paparan_faskespositif")),
            ("affected_area", r.yes_no("faktor_paparan_perjalananln")),
            ("animal_market", r.yes_no("faktor_paparan_pasarhewan")),
            ("old_conclusion", choice(conclusion)),
            ("follow_up", choice(follow_up)),
        ]),
        author: r.text("nip"),
        when: vec![
            (r.text("tanggal"), None),
            (r.text("tgl_registrasi"), r.text("jam_reg")),
        ],
        number: None,
    }
}

fn case(r: &OldRow) -> Old {
    let address: Vec<String> = [
        "nm_kelurahan",
        "nm_kecamatan",
        "nm_kabupaten",
        "nm_propinsi",
    ]
    .iter()
    .filter_map(|c| r.text(c))
    .collect();
    let diagnoses: Vec<Value> = r
        .text("diagnoses")
        .iter()
        .flat_map(|d| d.lines())
        .filter_map(|d| map::text(Some(d)).map(Value::from))
        .collect();
    let kind = r.text("nama_jenis_pasien");
    let end = r.text("nama_statuskeluar");
    Old {
        answers: answers([
            ("case_status", choice(kind.as_deref().and_then(case_status))),
            ("patient_kind", kind.map(Value::from)),
            ("initials", r.string("inisial")),
            ("identity_no", r.string("no_pengenal")),
            ("nationality", r.string("nama_kewarganegaraan")),
            ("source", r.string("sumber_penularan")),
            (
                "address",
                (!address.is_empty()).then(|| Value::from(address.join(", "))),
            ),
            ("phone", r.string("notelp")),
            ("email", r.string("email")),
            ("reported_on", r.date("tgl_lapor")),
            (
                "diagnoses",
                (!diagnoses.is_empty()).then_some(Value::Array(diagnoses)),
            ),
            ("admitted_on", r.date("tgl_masuk")),
            ("care", r.string("nama_statusrawat")),
            ("isolation", r.string("nama_statusisolasi")),
            ("ending", choice(end.as_deref().and_then(ending))),
            ("old_ending", end.map(Value::from)),
            ("ended_on", r.date("tgl_keluar")),
            ("death_cause", r.string("sebab_kematian")),
        ]),
        author: None,
        when: vec![
            {
                let at = r.text("tgl_lapor");
                let time = at.as_deref().and_then(|a| a.get(11..)).map(str::to_owned);
                (at, time)
            },
            (r.text("tgl_masuk"), None),
            (r.text("tgl_keluar"), None),
        ],
        number: None,
    }
}

fn treatment(r: &OldRow) -> Old {
    let status = match r.text("covid19_status_cd").as_deref() {
        Some("ODP") => Some("odp"),
        Some("PDP") => Some("pdp"),
        Some("Positif") => Some("confirmed"),
        _ => None,
    };
    Old {
        answers: answers([
            ("case_status", choice(status)),
            ("guarantee_no", r.string("nomor_kartu_t")),
            ("claim_no", r.string("no_klaim")),
            ("comorbid", r.yes_no("covid19_cc_ind")),
            ("days_icu_ventilator", r.number("episodes1")),
            ("days_icu", r.number("episodes2")),
            ("days_negative_ventilator", r.number("episodes3")),
            ("days_negative", r.number("episodes4")),
            ("days_isolation_ventilator", r.number("episodes5")),
            ("days_isolation", r.number("episodes6")),
            ("body_care", r.yes_no("pemulasaraan_jenazah")),
            ("body_bag", r.yes_no("kantong_jenazah")),
            ("coffin", r.yes_no("peti_jenazah")),
            ("plastic_wrap", r.yes_no("plastik_erat")),
            ("body_disinfection", r.yes_no("desinfektan_jenazah")),
            ("hearse", r.yes_no("mobil_jenazah")),
            ("hearse_disinfection", r.yes_no("desinfektan_mobil_jenazah")),
        ]),
        author: None,
        when: vec![(r.text("tgl_registrasi"), r.text("jam_reg"))],
        number: None,
    }
}

fn certificate(r: &OldRow) -> Old {
    let reaction = |c: &str| match r.text(c).as_deref() {
        Some("REAKTIF") => choice(Some("reactive")),
        Some("NON REAKTIF") => choice(Some("nonreactive")),
        _ => None,
    };
    let ticked = |c: &str| (r.text(c).as_deref() == Some("V")).then_some(Value::Bool(true));
    Old {
        answers: answers([
            ("igm", reaction("igm")),
            ("igg", reaction("igg")),
            ("healthy", ticked("sehat")),
            ("unhealthy", ticked("tidaksehat")),
            ("valid_from", r.date("berlakumulai")),
            ("valid_to", r.date("berlakuselsai")),
        ]),
        author: r.text("kd_dokter"),
        when: vec![
            (r.text("berlakumulai"), None),
            (r.text("tgl_registrasi"), r.text("jam_reg")),
        ],
        number: r.text("no_surat"),
    }
}

/// Every column is cast to text, as in the rest of the importer, and `visit`
/// is the old registration number.
const KINDS: [Kind; 4] = [
    Kind {
        entity: "Covid-19 screening",
        tables: &["deteksi_dini_corona"],
        definition: include_str!("../forms/covid19.json"),
        sql: "SELECT CAST(t.no_rawat AS CHAR) AS record_key, CAST(r.no_rkm_medis AS CHAR) AS mrn,
                CAST(t.no_rawat AS CHAR) AS visit,
                CAST(r.tgl_registrasi AS CHAR) AS tgl_registrasi, CAST(r.jam_reg AS CHAR) AS jam_reg,
                CAST(t.tanggal AS CHAR) AS tanggal, CAST(t.nip AS CHAR) AS nip,
                CAST(t.gejala_demam AS CHAR) AS gejala_demam,
                CAST(t.gejala_batuk AS CHAR) AS gejala_batuk,
                CAST(t.gejala_sesak AS CHAR) AS gejala_sesak,
                CAST(t.gejala_tanggal_pertama AS CHAR) AS gejala_tanggal_pertama,
                CAST(t.gejala_riwayat_sakit AS CHAR) AS gejala_riwayat_sakit,
                CAST(t.gejala_riwayat_periksa AS CHAR) AS gejala_riwayat_periksa,
                CAST(t.faktor_riwayat_perjalanan AS CHAR) AS faktor_riwayat_perjalanan,
                CAST(t.faktor_asal_daerah AS CHAR) AS faktor_asal_daerah,
                CAST(t.faktor_tanggal_kedatangan AS CHAR) AS faktor_tanggal_kedatangan,
                CAST(t.faktor_paparan_kontakpositif AS CHAR) AS faktor_paparan_kontakpositif,
                CAST(t.faktor_paparan_kontakpdp AS CHAR) AS faktor_paparan_kontakpdp,
                CAST(t.faktor_paparan_faskespositif AS CHAR) AS faktor_paparan_faskespositif,
                CAST(t.faktor_paparan_perjalananln AS CHAR) AS faktor_paparan_perjalananln,
                CAST(t.faktor_paparan_pasarhewan AS CHAR) AS faktor_paparan_pasarhewan,
                CAST(t.kesimpulan AS CHAR) AS kesimpulan,
                CAST(t.tindak_lanjut AS CHAR) AS tindak_lanjut
              FROM deteksi_dini_corona t JOIN reg_periksa r ON r.no_rawat = t.no_rawat
              WHERE t.no_rawat > ? ORDER BY t.no_rawat LIMIT ?",
        read: screening,
    },
    Kind {
        entity: "Covid-19 case",
        tables: &["pasien_corona", "diagnosa_corona"],
        definition: include_str!("../forms/covid19-case.json"),
        // A case belongs to a patient and names no registration, so the one
        // on the day of admission is looked up.
        sql: "SELECT CAST(t.no_rkm_medis AS CHAR) AS record_key, CAST(t.no_rkm_medis AS CHAR) AS mrn,
                (SELECT CAST(max(r.no_rawat) AS CHAR) FROM reg_periksa r
                 WHERE r.no_rkm_medis = t.no_rkm_medis AND r.tgl_registrasi = t.tgl_masuk) AS visit,
                CAST(t.no_pengenal AS CHAR) AS no_pengenal, CAST(t.inisial AS CHAR) AS inisial,
                CAST(t.tgl_masuk AS CHAR) AS tgl_masuk, CAST(t.tgl_keluar AS CHAR) AS tgl_keluar,
                CAST(t.tgl_lapor AS CHAR) AS tgl_lapor,
                CAST(t.nama_kewarganegaraan AS CHAR) AS nama_kewarganegaraan,
                CAST(t.sumber_penularan AS CHAR) AS sumber_penularan,
                CAST(t.nm_kelurahan AS CHAR) AS nm_kelurahan,
                CAST(t.nm_kecamatan AS CHAR) AS nm_kecamatan,
                CAST(t.nm_kabupaten AS CHAR) AS nm_kabupaten,
                CAST(t.nm_propinsi AS CHAR) AS nm_propinsi,
                CAST(t.nama_statuskeluar AS CHAR) AS nama_statuskeluar,
                CAST(t.nama_statusrawat AS CHAR) AS nama_statusrawat,
                CAST(t.nama_statusisolasi AS CHAR) AS nama_statusisolasi,
                CAST(t.email AS CHAR) AS email, CAST(t.notelp AS CHAR) AS notelp,
                CAST(t.sebab_kematian AS CHAR) AS sebab_kematian,
                CAST(t.nama_jenis_pasien AS CHAR) AS nama_jenis_pasien,
                (SELECT CAST(group_concat(
                            concat(d.kode_icd, ' ', coalesce(d.nama_penyakit, ''),
                                   if(d.status = 'Primer', ' (primer)', ' (sekunder)'))
                            ORDER BY d.status, d.kode_icd SEPARATOR '\\n') AS CHAR)
                 FROM diagnosa_corona d WHERE d.no_rkm_medis = t.no_rkm_medis) AS diagnoses
              FROM pasien_corona t WHERE t.no_rkm_medis > ? ORDER BY t.no_rkm_medis LIMIT ?",
        read: case,
    },
    Kind {
        entity: "Covid-19 care",
        tables: &["perawatan_corona", "inacbg_noklaim_corona"],
        definition: include_str!("../forms/covid19-treatment.json"),
        sql: "SELECT CAST(r.no_rawat AS CHAR) AS record_key, CAST(r.no_rkm_medis AS CHAR) AS mrn,
                CAST(r.no_rawat AS CHAR) AS visit,
                CAST(r.tgl_registrasi AS CHAR) AS tgl_registrasi, CAST(r.jam_reg AS CHAR) AS jam_reg,
                CAST(k.no_klaim AS CHAR) AS no_klaim,
                CAST(t.covid19_status_cd AS CHAR) AS covid19_status_cd,
                CAST(t.nomor_kartu_t AS CHAR) AS nomor_kartu_t,
                CAST(t.covid19_cc_ind AS CHAR) AS covid19_cc_ind,
                CAST(t.episodes1 AS CHAR) AS episodes1, CAST(t.episodes2 AS CHAR) AS episodes2,
                CAST(t.episodes3 AS CHAR) AS episodes3, CAST(t.episodes4 AS CHAR) AS episodes4,
                CAST(t.episodes5 AS CHAR) AS episodes5, CAST(t.episodes6 AS CHAR) AS episodes6,
                CAST(t.pemulasaraan_jenazah AS CHAR) AS pemulasaraan_jenazah,
                CAST(t.kantong_jenazah AS CHAR) AS kantong_jenazah,
                CAST(t.peti_jenazah AS CHAR) AS peti_jenazah,
                CAST(t.plastik_erat AS CHAR) AS plastik_erat,
                CAST(t.desinfektan_jenazah AS CHAR) AS desinfektan_jenazah,
                CAST(t.mobil_jenazah AS CHAR) AS mobil_jenazah,
                CAST(t.desinfektan_mobil_jenazah AS CHAR) AS desinfektan_mobil_jenazah
              FROM reg_periksa r
              LEFT JOIN perawatan_corona t ON t.no_rawat = r.no_rawat
              LEFT JOIN inacbg_noklaim_corona k ON k.no_rawat = r.no_rawat
              WHERE r.no_rawat > ? AND (t.no_rawat IS NOT NULL OR k.no_klaim IS NOT NULL)
              ORDER BY r.no_rawat LIMIT ?",
        read: treatment,
    },
    Kind {
        entity: "Covid-19 certificate",
        tables: &["surat_keterangan_covid"],
        definition: include_str!("../forms/covid.json"),
        sql: "SELECT CAST(t.no_surat AS CHAR) AS record_key, CAST(r.no_rkm_medis AS CHAR) AS mrn,
                CAST(t.no_rawat AS CHAR) AS visit,
                CAST(r.tgl_registrasi AS CHAR) AS tgl_registrasi, CAST(r.jam_reg AS CHAR) AS jam_reg,
                CAST(t.no_surat AS CHAR) AS no_surat, CAST(t.kd_dokter AS CHAR) AS kd_dokter,
                CAST(t.igm AS CHAR) AS igm, CAST(t.igg AS CHAR) AS igg,
                CAST(t.sehat AS CHAR) AS sehat, CAST(t.tidaksehat AS CHAR) AS tidaksehat,
                CAST(t.berlakumulai AS CHAR) AS berlakumulai,
                CAST(t.berlakuselsai AS CHAR) AS berlakuselsai
              FROM surat_keterangan_covid t LEFT JOIN reg_periksa r ON r.no_rawat = t.no_rawat
              WHERE t.no_surat > ? ORDER BY t.no_surat LIMIT ?",
        read: certificate,
    },
];

/// The tables of a kind that the old database lacks. They came with the
/// pandemic, so an older one has none of them.
async fn missing_tables(my: &mut MySqlConnection, kind: &Kind) -> Tgt<Vec<&'static str>> {
    let mut missing = Vec::new();
    for table in kind.tables {
        let n: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM information_schema.tables
             WHERE table_schema = DATABASE() AND table_name = ?",
        )
        .bind(table)
        .fetch_one(&mut *my)
        .await
        .map_err(src)?;
        if n == 0 {
            missing.push(*table);
        }
    }
    Ok(missing)
}

fn months(birth: time::Date, day: time::Date) -> i32 {
    let n = (day.year() - birth.year()) * 12 + i32::from(u8::from(day.month()))
        - i32::from(u8::from(birth.month()));
    (n - i32::from(day.day() < birth.day())).max(0)
}

impl Importer<'_> {
    pub(crate) async fn covid19(&mut self, my: &mut MySqlConnection) -> Tgt<()> {
        // MySQL cuts a list of diagnoses at 1,024 characters by default.
        sqlx::query("SET SESSION group_concat_max_len = 65536")
            .execute(&mut *my)
            .await
            .map_err(src)?;
        for kind in &KINDS {
            let missing = missing_tables(my, kind).await?;
            if !missing.is_empty() {
                self.report.notes.push(format!(
                    "{} records were not looked for: the source has no table {}.",
                    kind.entity,
                    missing.join(", ")
                ));
                continue;
            }
            self.old_forms(my, kind).await?;
        }
        Ok(())
    }

    async fn old_forms(&mut self, my: &mut MySqlConnection, kind: &Kind) -> Tgt<()> {
        let form: Definition = serde_json::from_str(kind.definition)
            .map_err(|e| Error::Setup(format!("{}: {e}", kind.entity)))?;
        let mut after = String::new();
        loop {
            let page = sqlx::query(kind.sql)
                .bind(&after)
                .bind(PAGE)
                .fetch_all(&mut *my)
                .await
                .map_err(src)?;
            let short = (page.len() as i64) < PAGE;
            for row in page.into_iter().map(OldRow) {
                // Untrimmed, because the next page starts after it.
                after = row.0.try_get("record_key").map_err(src)?;
                let key = after.clone();
                if self.is_new(kind.entity, &key).await?
                    && let Err(why) = self.old_form(kind, &form, &row, &key).await?
                {
                    self.report
                        .reject(Stage::Covid19, kind.entity, kind.tables[0], &key, why);
                }
            }
            self.checkpoint().await?;
            if short {
                break;
            }
        }
        Ok(())
    }

    /// Writes a record as a signed form, or says why not.
    async fn old_form(
        &mut self,
        kind: &Kind,
        form: &Definition,
        row: &OldRow,
        key: &str,
    ) -> Tgt<Imported> {
        let patient = match row.text("mrn") {
            Some(mrn) => self.known("patient", &mrn).await?,
            None => None,
        };
        let Some(patient) = patient else {
            return Ok(Err("the patient was not imported"));
        };
        let visit_no = row.text("visit");
        let visit = match &visit_no {
            Some(no) => self.known("visit", no).await?,
            None => None,
        };
        let old = (kind.read)(row);
        let Some(at) = self.moment(&old.when) else {
            return Ok(Err("no valid date"));
        };
        let (birth, sex): (time::Date, String) =
            sqlx::query_as("SELECT birth_date, sex FROM patient.patient WHERE id = $1")
                .bind(patient)
                .fetch_one(self.c())
                .await
                .map_err(tgt)?;
        let subject = Subject {
            age_months: months(birth, at.date()),
            sex: &sex,
        };
        let Ok(checked) = evaluate(form, &old.answers, subject) else {
            return Ok(Err("an answer that the form does not take"));
        };
        if checked.answers.is_empty() {
            return Ok(Err("the record is empty"));
        }
        if let Some(number) = &old.number {
            let taken: bool = sqlx::query_scalar(
                "SELECT EXISTS (SELECT FROM emr.form_record WHERE facility_id = $1 AND number = $2)",
            )
            .bind(self.opts.facility_id)
            .bind(number)
            .fetch_one(self.c())
            .await
            .map_err(tgt)?;
            if taken {
                return Ok(Err("the number of the letter is already used in Rosela"));
            }
        }
        let json = |v: serde_json::Result<Value>| v.map_err(|e| Error::Setup(e.to_string()));
        let digest = digest(form);
        let stored = json(serde_json::to_value(form))?;
        rosela_db::repo::forms::keep_definition(self.c(), &digest, &form.code, &stored)
            .await
            .map_err(tgt)?;
        let author = old
            .author
            .as_deref()
            .and_then(|a| self.staff.get(a))
            .cloned()
            .unwrap_or_else(|| IMPORTED_BY.to_owned());
        let conclusion = checked.result.conclusion.as_ref();
        let id = Uuid::now_v7();
        sqlx::query(
            "INSERT INTO emr.form_record
                (id, facility_id, visit_id, old_reference, patient_id, form_code, category,
                 definition, answers, result, outcome, level, status, author_id, author_name,
                 observed_at, signed_at, number)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, 'signed', $13, $14,
                     $15, $15, $16)",
        )
        .bind(id)
        .bind(self.opts.facility_id)
        .bind(visit)
        // A case without a registration is found by the patient's number.
        .bind(visit_no.unwrap_or_else(|| key.to_owned()))
        .bind(patient)
        .bind(&form.code)
        .bind(form.category.as_str())
        .bind(&digest)
        .bind(json(serde_json::to_value(&checked.answers))?)
        .bind(json(serde_json::to_value(&checked.result))?)
        .bind(conclusion.map(|c| c.label.as_str()))
        .bind(conclusion.map(|c| c.level.as_str()))
        .bind(self.import_user)
        .bind(author)
        .bind(at)
        .bind(&old.number)
        .execute(self.c())
        .await
        .map_err(tgt)?;
        self.remember(kind.entity, key, id).await?;
        self.report.count(kind.entity).written += 1;
        if visit.is_none() {
            self.report
                .count("Covid-19 records without an imported visit")
                .written += 1;
        }
        Ok(Ok(()))
    }

    /// The first of the dates that is one.
    fn moment(&self, when: &[(Option<String>, Option<String>)]) -> Option<OffsetDateTime> {
        when.iter().find_map(|(day, time)| {
            let day = parse_date(day.as_deref())?;
            let time = parse_time(time.as_deref()).unwrap_or(Time::MIDNIGHT);
            Some(PrimitiveDateTime::new(day, time).assume_offset(self.offset))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_of_the_old_reference_lists() {
        assert_eq!(case_status("PDP"), Some("pdp"));
        assert_eq!(case_status("Konfirmasi Covid-19"), Some("confirmed"));
        assert_eq!(case_status("Orang Dalam Pemantauan"), Some("odp"));
        assert_eq!(case_status("lain"), None);
        assert_eq!(ending("Meninggal Dunia"), Some("died"));
        assert_eq!(ending("Sembuh"), Some("recovered"));
        assert_eq!(ending("Masih Dirawat"), Some("in_care"));
        assert_eq!(ending("-"), None);
    }

    /// Nothing is required of an old record, and every option that the
    /// reading above gives is in its form.
    #[test]
    fn old_forms_take_what_is_there() {
        let options = [
            (0, "old_conclusion", vec!["odp", "pdp", "otg", "none"]),
            (0, "follow_up", vec!["referred", "inpatient", "outpatient"]),
            (
                1,
                "case_status",
                vec![
                    "odp",
                    "pdp",
                    "otg",
                    "confirmed",
                    "probable",
                    "suspected",
                    "close_contact",
                    "discarded",
                ],
            ),
            (
                1,
                "ending",
                vec!["died", "recovered", "referred", "against_advice", "in_care"],
            ),
            (2, "case_status", vec!["odp", "pdp", "confirmed"]),
            (3, "igm", vec!["reactive", "nonreactive"]),
        ];
        let forms: Vec<Definition> = KINDS
            .iter()
            .map(|k| serde_json::from_str(k.definition).expect(k.entity))
            .collect();
        for form in &forms {
            let current = rosela_clinical_forms::find(&form.code).expect("a current form");
            assert_eq!(current.title, form.title);
            assert_eq!(current.category, form.category);
            let empty = evaluate(
                form,
                &Answers::new(),
                Subject {
                    age_months: 400,
                    sex: "female",
                },
            )
            .expect("no answers");
            assert!(empty.missing.is_empty(), "{}", form.code);
        }
        for (form, item, values) in options {
            for v in values {
                let given = Answers::from([(item.to_owned(), Value::from(v))]);
                let subject = Subject {
                    age_months: 400,
                    sex: "male",
                };
                let checked = evaluate(&forms[form], &given, subject)
                    .unwrap_or_else(|_| panic!("{item} {v}"));
                assert_eq!(checked.answers[item], v);
            }
        }
    }
}
