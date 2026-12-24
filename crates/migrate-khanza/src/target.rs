// SPDX-License-Identifier: AGPL-3.0-or-later
//! Writing into the Rosela facility. Every row goes in with its old key in
//! `integration.import_key`; a row whose key is there already is skipped.
//! A dry run keeps one transaction and rolls it back at the end; a real
//! run commits after each page, so a stopped run can be started again.

use crate::source::{self, PAGE};
use crate::{Error, ImportReport, Options, Stage, map};
use rust_decimal::Decimal;
use sqlx::mysql::MySqlConnection;
use sqlx::postgres::{PgConnection, Postgres};
use sqlx::{PgPool, Row, Transaction};
use std::collections::HashMap;
use std::str::FromStr;
use time::macros::format_description;
use time::{Date, OffsetDateTime, PrimitiveDateTime, Time, UtcOffset};
use uuid::Uuid;

const SOURCE: &str = "khanza";
const IMPORT_USER: &str = "khanza-import";
const NOT_IN_ICD10: &str = "the ICD-10 code is not in Rosela's ICD-10 list";

type Tgt<T> = Result<T, Error>;

fn tgt(e: sqlx::Error) -> Error {
    Error::Target(e)
}

fn src(e: sqlx::Error) -> Error {
    Error::Source(e)
}

pub(crate) struct Importer<'a> {
    pool: &'a PgPool,
    opts: Options,
    tx: Option<Transaction<'static, Postgres>>,
    offset: UtcOffset,
    import_user: Uuid,
    report: ImportReport,
    payers: HashMap<String, String>,
    staff: HashMap<String, String>,
}

impl<'a> Importer<'a> {
    pub(crate) async fn new(pool: &'a PgPool, opts: &Options) -> Tgt<Importer<'a>> {
        let mut me = Importer {
            pool,
            opts: opts.clone(),
            tx: None,
            offset: UtcOffset::UTC,
            import_user: Uuid::nil(),
            report: ImportReport {
                dry_run: !opts.apply,
                ..ImportReport::default()
            },
            payers: HashMap::new(),
            staff: HashMap::new(),
        };
        me.begin().await?;
        let tz: Option<String> =
            sqlx::query_scalar("SELECT time_zone FROM core.facility WHERE id = $1")
                .bind(opts.facility_id)
                .fetch_optional(me.c())
                .await
                .map_err(tgt)?;
        let Some(tz) = tz else {
            return Err(Error::Setup(format!(
                "facility {} does not exist",
                opts.facility_id
            )));
        };
        let hours = match tz.as_str() {
            "Asia/Makassar" => 8,
            "Asia/Jayapura" => 9,
            _ => 7,
        };
        me.offset = UtcOffset::from_hms(hours, 0, 0).map_err(|e| Error::Setup(e.to_string()))?;
        me.import_user = me.import_account().await?;
        Ok(me)
    }

    fn c(&mut self) -> &mut PgConnection {
        self.tx.as_deref_mut().expect("transaction is open")
    }

    async fn begin(&mut self) -> Tgt<()> {
        let mut tx = self.pool.begin().await.map_err(tgt)?;
        sqlx::query("SELECT set_config('rosela.facility_id', $1, true)")
            .bind(self.opts.facility_id.to_string())
            .execute(&mut *tx)
            .await
            .map_err(tgt)?;
        self.tx = Some(tx);
        Ok(())
    }

    /// Keeps the work so far in a real run.
    async fn checkpoint(&mut self) -> Tgt<()> {
        if self.opts.apply {
            if let Some(tx) = self.tx.take() {
                tx.commit().await.map_err(tgt)?;
            }
            self.begin().await?;
        }
        Ok(())
    }

    /// The account imported entries are recorded under; it cannot sign in.
    /// The original author's name is kept on each note.
    async fn import_account(&mut self) -> Tgt<Uuid> {
        let found: Option<Uuid> =
            sqlx::query_scalar("SELECT id FROM iam.user_account WHERE username = $1")
                .bind(IMPORT_USER)
                .fetch_optional(self.c())
                .await
                .map_err(tgt)?;
        if let Some(id) = found {
            return Ok(id);
        }
        let id = Uuid::now_v7();
        sqlx::query(
            "INSERT INTO iam.user_account (id, username, display_name, password_hash, is_active)
             VALUES ($1, $2, 'Impor SIMRS-Khanza', '!', false)",
        )
        .bind(id)
        .bind(IMPORT_USER)
        .execute(self.c())
        .await
        .map_err(tgt)?;
        Ok(id)
    }

    async fn known(&mut self, entity: &str, key: &str) -> Tgt<Option<Uuid>> {
        let f = self.opts.facility_id;
        sqlx::query_scalar(
            "SELECT target_id FROM integration.import_key
             WHERE facility_id = $1 AND source = $2 AND entity = $3 AND source_key = $4",
        )
        .bind(f)
        .bind(SOURCE)
        .bind(entity)
        .bind(key)
        .fetch_optional(self.c())
        .await
        .map_err(tgt)
    }

    async fn remember(&mut self, entity: &str, key: &str, id: Uuid) -> Tgt<()> {
        let f = self.opts.facility_id;
        sqlx::query(
            "INSERT INTO integration.import_key (facility_id, source, entity, source_key, target_id)
             VALUES ($1, $2, $3, $4, $5)",
        )
        .bind(f)
        .bind(SOURCE)
        .bind(entity)
        .bind(key)
        .bind(id)
        .execute(self.c())
        .await
        .map_err(tgt)?;
        Ok(())
    }

    pub(crate) async fn run(mut self, my: &mut MySqlConnection) -> Tgt<ImportReport> {
        self.payers = source::payers(my).await.map_err(src)?.into_iter().collect();
        self.staff = source::staff_names(my)
            .await
            .map_err(src)?
            .into_iter()
            .collect();
        for stage in crate::STAGES {
            if !self.opts.stages.contains(&stage) {
                continue;
            }
            match stage {
                Stage::Master => self.master(my).await?,
                Stage::Patients => self.patients(my).await?,
                Stage::Encounters => self.encounters(my).await?,
                Stage::MedicalRecords => self.medical_records(my).await?,
            }
            self.checkpoint().await?;
        }
        if let Some(tx) = self.tx.take() {
            if self.opts.apply {
                tx.commit().await.map_err(tgt)?;
            } else {
                tx.rollback().await.map_err(tgt)?;
            }
        }
        if self.opts.apply {
            self.audit().await?;
        }
        Ok(self.report)
    }

    async fn audit(&mut self) -> Tgt<()> {
        let mut r = rosela_audit::AuditRecord::now("migration.khanza.import", "facility");
        r.facility_id = Some(self.opts.facility_id);
        r.resource_id = Some(self.opts.facility_id.to_string());
        r.details = serde_json::json!({
            "stages": self.opts.stages,
            "counts": self.report.counts,
            "rejected": self.report.rejected.len(),
        });
        let mut tx = self.pool.begin().await.map_err(tgt)?;
        rosela_db::repo::audit::append(&mut tx, &r)
            .await
            .map_err(tgt)?;
        tx.commit().await.map_err(tgt)
    }

    // ----- master data -------------------------------------------------------

    async fn master(&mut self, my: &mut MySqlConnection) -> Tgt<()> {
        let f = self.opts.facility_id;
        for p in source::polis(my).await.map_err(src)? {
            self.report.count("unit").read += 1;
            if self.known("unit", &p.code).await?.is_some() {
                self.report.count("unit").already += 1;
                continue;
            }
            // A unit set up in Rosela with the same code is used as it is.
            let existing: Option<Uuid> = sqlx::query_scalar(
                "SELECT id FROM core.unit WHERE facility_id = $1 AND lower(code) = lower($2)",
            )
            .bind(f)
            .bind(&p.code)
            .fetch_optional(self.c())
            .await
            .map_err(tgt)?;
            let id = match existing {
                Some(id) => id,
                None => {
                    let id = Uuid::now_v7();
                    sqlx::query(
                        "INSERT INTO core.unit (id, facility_id, code, name, kind, is_active, queue_prefix)
                         VALUES ($1, $2, $3, $4, 'outpatient', $5, $6)",
                    )
                    .bind(id)
                    .bind(f)
                    .bind(p.code.trim())
                    .bind(p.name.trim())
                    .bind(p.active)
                    .bind(map::queue_prefix(&p.code))
                    .execute(self.c())
                    .await
                    .map_err(tgt)?;
                    self.report.count("unit").written += 1;
                    id
                }
            };
            self.remember("unit", &p.code, id).await?;
        }
        for d in source::doctors(my).await.map_err(src)? {
            self.report.count("employee").read += 1;
            if self.known("employee", &d.code).await?.is_some() {
                self.report.count("employee").already += 1;
                continue;
            }
            let existing: Option<Uuid> = sqlx::query_scalar(
                "SELECT id FROM core.employee WHERE facility_id = $1 AND employee_number = $2",
            )
            .bind(f)
            .bind(d.code.trim())
            .fetch_optional(self.c())
            .await
            .map_err(tgt)?;
            let id = match existing {
                Some(id) => id,
                None => {
                    let id = Uuid::now_v7();
                    let profession = d.speciality.clone().unwrap_or_else(|| "Dokter".to_owned());
                    sqlx::query(
                        "INSERT INTO core.employee
                            (id, facility_id, employee_number, full_name, profession,
                             practitioner_kind, is_active)
                         VALUES ($1, $2, $3, $4, $5, $6, $7)",
                    )
                    .bind(id)
                    .bind(f)
                    .bind(d.code.trim())
                    .bind(d.name.trim())
                    .bind(profession)
                    .bind(map::practitioner_kind(d.speciality.as_deref()))
                    .bind(d.active)
                    .execute(self.c())
                    .await
                    .map_err(tgt)?;
                    self.report.count("employee").written += 1;
                    id
                }
            };
            self.remember("employee", &d.code, id).await?;
        }
        for d in source::drugs(my).await.map_err(src)? {
            self.report.count("drug").read += 1;
            if self.known("drug", &d.code).await?.is_some() {
                self.report.count("drug").already += 1;
                continue;
            }
            let existing: Option<Uuid> = sqlx::query_scalar(
                "SELECT id FROM pharmacy.drug WHERE facility_id = $1 AND code = $2",
            )
            .bind(f)
            .bind(d.code.trim())
            .fetch_optional(self.c())
            .await
            .map_err(tgt)?;
            let id = match existing {
                Some(id) => id,
                None => {
                    let unit = map::text(d.unit.as_deref()).unwrap_or_else(|| "unit".into());
                    let price = d
                        .price
                        .as_deref()
                        .and_then(|p| Decimal::from_str(p.trim()).ok())
                        .filter(|p| !p.is_sign_negative())
                        .unwrap_or_default()
                        .round_dp(2);
                    let id = Uuid::now_v7();
                    sqlx::query(
                        "INSERT INTO pharmacy.drug
                            (id, facility_id, code, name, form, unit, price, is_active)
                         VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
                    )
                    .bind(id)
                    .bind(f)
                    .bind(d.code.trim())
                    .bind(d.name.trim())
                    .bind(map::drug_form(&unit))
                    .bind(unit.to_lowercase())
                    .bind(price)
                    .bind(d.active)
                    .execute(self.c())
                    .await
                    .map_err(tgt)?;
                    self.report.count("drug").written += 1;
                    id
                }
            };
            self.remember("drug", &d.code, id).await?;
        }
        Ok(())
    }

    // ----- patients ----------------------------------------------------------

    async fn patients(&mut self, my: &mut MySqlConnection) -> Tgt<()> {
        let f = self.opts.facility_id;
        let mut after = String::new();
        loop {
            let page = source::patients(my, &after).await.map_err(src)?;
            let Some(last) = page.last() else { break };
            after.clone_from(&last.mrn);
            let short = (page.len() as i64) < PAGE;
            for p in page {
                self.report.count("patient").read += 1;
                if self.known("patient", &p.mrn).await?.is_some() {
                    self.report.count("patient").already += 1;
                    continue;
                }
                let reject = |me: &mut Self, why: &str| {
                    me.report
                        .reject(Stage::Patients, "patient", "pasien", &p.mrn, why);
                };
                let mrn = match map::mrn(&p.mrn) {
                    Ok(m) => m,
                    Err(why) => {
                        reject(self, why);
                        continue;
                    }
                };
                let Some(birth) = parse_date(p.birth_date.as_deref()) else {
                    reject(self, "no valid birth date");
                    continue;
                };
                let name = map::text(Some(&p.name)).map(|n| map::name_case(&n));
                let Some(name) = name else {
                    reject(self, "no name");
                    continue;
                };
                let taken: bool = sqlx::query_scalar(
                    "SELECT EXISTS (SELECT 1 FROM patient.patient WHERE facility_id = $1 AND mrn = $2)",
                )
                .bind(f)
                .bind(&mrn)
                .fetch_one(self.c())
                .await
                .map_err(tgt)?;
                if taken {
                    reject(self, "the record number is already used in Rosela");
                    continue;
                }
                let nik = map::nik(p.nik.as_deref());
                if let Some(n) = &nik {
                    let dup: bool = sqlx::query_scalar(
                        "SELECT EXISTS (SELECT 1 FROM patient.patient WHERE facility_id = $1 AND nik = $2)",
                    )
                    .bind(f)
                    .bind(n)
                    .fetch_one(self.c())
                    .await
                    .map_err(tgt)?;
                    if dup {
                        reject(
                            self,
                            "the NIK belongs to another patient already imported or registered",
                        );
                        continue;
                    }
                }
                let id = Uuid::now_v7();
                sqlx::query(
                    "INSERT INTO patient.patient
                        (id, facility_id, mrn, nik, nik_absent_reason, full_name, birth_place,
                         birth_date, sex, religion, occupation, education, marital_status, phone,
                         address, village, district, regency, province, mother_name,
                         emergency_name)
                     VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15,
                             $16, $17, $18, $19, $20, $21)",
                )
                .bind(id)
                .bind(f)
                .bind(&mrn)
                .bind(&nik)
                .bind(nik.is_none().then_some("not_recorded"))
                .bind(&name)
                .bind(map::text(p.birth_place.as_deref()).map(|s| map::name_case(&s)))
                .bind(birth)
                .bind(map::sex(&p.sex).as_str())
                .bind(map::religion(p.religion.as_deref()).map(|r| r.as_str()))
                .bind(map::text(p.occupation.as_deref()).map(|s| map::name_case(&s)))
                .bind(map::education(p.education.as_deref()).map(|e| e.as_str()))
                .bind(map::marital(p.marital.as_deref()).map(|m| m.as_str()))
                .bind(map::phone(p.phone.as_deref()))
                .bind(map::text(p.address.as_deref()))
                .bind(map::text(p.village.as_deref()).map(|s| map::name_case(&s)))
                .bind(map::text(p.district.as_deref()).map(|s| map::name_case(&s)))
                .bind(map::text(p.regency.as_deref()).map(|s| map::name_case(&s)))
                .bind(map::text(p.province.as_deref()).map(|s| map::name_case(&s)))
                .bind(map::text(p.mother.as_deref()).map(|s| map::name_case(&s)))
                .bind(map::text(p.family_name.as_deref()).map(|s| map::name_case(&s)))
                .execute(self.c())
                .await
                .map_err(tgt)?;
                self.remember("patient", &p.mrn, id).await?;
                self.report.count("patient").written += 1;
                if nik.is_none() {
                    self.report.count("patient without NIK").written += 1;
                }
            }
            self.checkpoint().await?;
            if short {
                break;
            }
        }
        // New registrations continue after the highest imported number.
        sqlx::query(
            "INSERT INTO patient.mrn_sequence (facility_id, last_value)
             SELECT $1, coalesce(max(replace(mrn, '-', '')::bigint), 0)
             FROM patient.patient WHERE facility_id = $1
             ON CONFLICT (facility_id) DO UPDATE
                SET last_value = GREATEST(patient.mrn_sequence.last_value, EXCLUDED.last_value)",
        )
        .bind(f)
        .execute(self.c())
        .await
        .map_err(tgt)?;
        Ok(())
    }

    // ----- visits ------------------------------------------------------------

    async fn encounters(&mut self, my: &mut MySqlConnection) -> Tgt<()> {
        let f = self.opts.facility_id;
        let mut other_insurers = 0u64;
        let mut after = String::new();
        loop {
            let page = source::visits(my, &after).await.map_err(src)?;
            let Some(last) = page.last() else { break };
            after.clone_from(&last.key);
            let short = (page.len() as i64) < PAGE;
            for v in page {
                self.report.count("visit").read += 1;
                if self.known("visit", &v.key).await?.is_some() {
                    self.report.count("visit").already += 1;
                    continue;
                }
                let reject = |me: &mut Self, why: &str| {
                    me.report
                        .reject(Stage::Encounters, "visit", "reg_periksa", &v.key, why);
                };
                if v.care.as_deref() == Some("Ranap") {
                    reject(self, "inpatient stays are not imported yet");
                    continue;
                }
                let Some(patient) = self.known("patient", &v.mrn).await? else {
                    reject(self, "the patient was not imported");
                    continue;
                };
                let Some(unit) = self.known("unit", &v.poli).await? else {
                    reject(self, "the polyclinic was not imported");
                    continue;
                };
                let Some(date) = parse_date(v.date.as_deref()) else {
                    reject(self, "no valid registration date");
                    continue;
                };
                let time = parse_time(v.time.as_deref()).unwrap_or(Time::MIDNIGHT);
                let at = PrimitiveDateTime::new(date, time).assume_offset(self.offset);
                let doctor = match v.doctor.as_deref().and_then(|d| map::text(Some(d))) {
                    Some(d) => self.known("employee", &d).await?,
                    None => None,
                };
                let cancelled = map::visit_cancelled(v.status.as_deref());
                let payer_name = v.payer.as_ref().and_then(|p| self.payers.get(p)).cloned();
                let (payer, other) = map::payer(payer_name.as_deref());
                if other {
                    other_insurers += 1;
                }
                if !cancelled {
                    let twice: bool = sqlx::query_scalar(
                        "SELECT EXISTS (SELECT 1 FROM visit.visit
                         WHERE patient_id = $1 AND unit_id = $2 AND visit_date = $3
                           AND status NOT IN ('cancelled', 'skipped'))",
                    )
                    .bind(patient)
                    .bind(unit)
                    .bind(date)
                    .fetch_one(self.c())
                    .await
                    .map_err(tgt)?;
                    if twice {
                        reject(
                            self,
                            "a second visit of the patient to the same polyclinic on the same day",
                        );
                        continue;
                    }
                }
                let wanted = v
                    .queue
                    .as_deref()
                    .and_then(|q| q.trim().parse::<i32>().ok())
                    .filter(|n| *n > 0);
                let free: i32 = sqlx::query_scalar(
                    "SELECT CASE WHEN $4::int IS NOT NULL AND NOT EXISTS (
                                SELECT 1 FROM visit.visit WHERE facility_id = $1 AND unit_id = $2
                                  AND visit_date = $3 AND queue_number = $4)
                            THEN $4::int
                            ELSE (SELECT coalesce(max(queue_number), 0) + 1 FROM visit.visit
                                  WHERE facility_id = $1 AND unit_id = $2 AND visit_date = $3) END",
                )
                .bind(f)
                .bind(unit)
                .bind(date)
                .bind(wanted)
                .fetch_one(self.c())
                .await
                .map_err(tgt)?;
                let prefix: String = sqlx::query_scalar(
                    "SELECT coalesce(queue_prefix, upper(left(code, 4))) FROM core.unit WHERE id = $1",
                )
                .bind(unit)
                .fetch_one(self.c())
                .await
                .map_err(tgt)?;
                let id = Uuid::now_v7();
                sqlx::query(
                    "INSERT INTO visit.visit
                        (id, facility_id, patient_id, unit_id, practitioner_id, visit_date, payer,
                         queue_number, queue_code, status, source, registered_at, finished_at,
                         cancelled_reason)
                     VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, 'import', $11, $12, $13)",
                )
                .bind(id)
                .bind(f)
                .bind(patient)
                .bind(unit)
                .bind(doctor)
                .bind(date)
                .bind(payer.as_str())
                .bind(free)
                .bind(format!("{prefix}-{free:03}"))
                .bind(if cancelled { "cancelled" } else { "finished" })
                .bind(at)
                .bind((!cancelled).then_some(at))
                .bind(cancelled.then_some("Batal di sistem lama"))
                .execute(self.c())
                .await
                .map_err(tgt)?;
                self.remember("visit", &v.key, id).await?;
                self.report.count("visit").written += 1;
            }
            self.checkpoint().await?;
            if short {
                break;
            }
        }
        if other_insurers > 0 {
            self.report.notes.push(format!(
                "Visits of payers other than BPJS and general patients, imported as self-pay because Rosela has no other insurers yet: {other_insurers}."
            ));
        }
        Ok(())
    }

    // ----- medical records ---------------------------------------------------

    async fn visit_of(&mut self, key: &str) -> Tgt<Option<(Uuid, Uuid, OffsetDateTime)>> {
        let Some(id) = self.known("visit", key).await? else {
            return Ok(None);
        };
        let row = sqlx::query("SELECT patient_id, registered_at FROM visit.visit WHERE id = $1")
            .bind(id)
            .fetch_one(self.c())
            .await
            .map_err(tgt)?;
        Ok(Some((id, row.get(0), row.get(1))))
    }

    async fn medical_records(&mut self, my: &mut MySqlConnection) -> Tgt<()> {
        self.diagnoses(my).await?;
        if self
            .report
            .rejected
            .iter()
            .any(|r| r.reason == NOT_IN_ICD10)
        {
            self.report.notes.push(
                "Some diagnoses were refused because their code is not in Rosela's ICD-10 list: import the list first (roselactl import-icd10) and run the medical_records stage again.".into(),
            );
        }
        self.exams(my).await
    }

    async fn diagnoses(&mut self, my: &mut MySqlConnection) -> Tgt<()> {
        let f = self.opts.facility_id;
        let user = self.import_user;
        let mut after = (String::new(), String::new(), String::new());
        loop {
            let page = source::diagnoses(my, &after).await.map_err(src)?;
            let Some(last) = page.last() else { break };
            after = (last.visit.clone(), last.code.clone(), last.care.clone());
            let short = (page.len() as i64) < PAGE;
            for d in page {
                let key = format!("{}|{}|{}", d.visit, d.code, d.care);
                self.report.count("diagnosis").read += 1;
                if self.known("diagnosis", &key).await?.is_some() {
                    self.report.count("diagnosis").already += 1;
                    continue;
                }
                let reject = |me: &mut Self, why: &str| {
                    me.report.reject(
                        Stage::MedicalRecords,
                        "diagnosis",
                        "diagnosa_pasien",
                        &key,
                        why,
                    );
                };
                if d.care == "Ranap" {
                    reject(self, "inpatient diagnoses are not imported yet");
                    continue;
                }
                let Some((visit, patient, at)) = self.visit_of(&d.visit).await? else {
                    reject(self, "the visit was not imported");
                    continue;
                };
                let code = d.code.trim().to_uppercase();
                let found = sqlx::query(
                    "SELECT i.version, i.display FROM terminology.icd10 i
                     JOIN terminology.active_version a ON a.system = 'icd10' AND a.version = i.version
                     WHERE i.code = $1",
                )
                .bind(&code)
                .fetch_optional(self.c())
                .await
                .map_err(tgt)?;
                let Some(found) = found else {
                    reject(self, NOT_IN_ICD10);
                    continue;
                };
                let version: String = found.get(0);
                let display: String = found.get(1);
                let has_primary: bool = sqlx::query_scalar(
                    "SELECT EXISTS (SELECT 1 FROM emr.diagnosis
                     WHERE visit_id = $1 AND kind = 'primary' AND removed_at IS NULL)",
                )
                .bind(visit)
                .fetch_one(self.c())
                .await
                .map_err(tgt)?;
                let kind = if d.priority == 1 && !has_primary {
                    "primary"
                } else {
                    "secondary"
                };
                let case = if d.case_status.as_deref() == Some("Lama") {
                    "old"
                } else {
                    "new"
                };
                let id = Uuid::now_v7();
                sqlx::query(
                    "INSERT INTO emr.diagnosis
                        (id, facility_id, visit_id, patient_id, code_version, code, display, kind,
                         case_status, recorded_at, recorded_by)
                     VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)",
                )
                .bind(id)
                .bind(f)
                .bind(visit)
                .bind(patient)
                .bind(version)
                .bind(&code)
                .bind(display)
                .bind(kind)
                .bind(case)
                .bind(at)
                .bind(user)
                .execute(self.c())
                .await
                .map_err(tgt)?;
                self.remember("diagnosis", &key, id).await?;
                self.report.count("diagnosis").written += 1;
            }
            self.checkpoint().await?;
            if short {
                break;
            }
        }
        Ok(())
    }

    async fn exams(&mut self, my: &mut MySqlConnection) -> Tgt<()> {
        let f = self.opts.facility_id;
        let user = self.import_user;
        let mut after = (String::new(), String::new(), String::new());
        loop {
            let page = source::exams(my, &after).await.map_err(src)?;
            let Some(last) = page.last() else { break };
            after = (
                last.visit.clone(),
                last.date.clone().unwrap_or_default(),
                last.time.clone().unwrap_or_default(),
            );
            let short = (page.len() as i64) < PAGE;
            for e in page {
                let key = format!(
                    "{}|{}|{}",
                    e.visit,
                    e.date.as_deref().unwrap_or_default(),
                    e.time.as_deref().unwrap_or_default()
                );
                self.report.count("examination").read += 1;
                if self.known("examination", &key).await?.is_some() {
                    self.report.count("examination").already += 1;
                    continue;
                }
                let Some((visit, patient, visit_at)) = self.visit_of(&e.visit).await? else {
                    self.report.reject(
                        Stage::MedicalRecords,
                        "examination",
                        "pemeriksaan_ralan",
                        &key,
                        "the visit was not imported",
                    );
                    continue;
                };
                let at = match (parse_date(e.date.as_deref()), parse_time(e.time.as_deref())) {
                    (Some(d), t) => PrimitiveDateTime::new(d, t.unwrap_or(Time::MIDNIGHT))
                        .assume_offset(self.offset),
                    _ => visit_at,
                };
                let bp = map::blood_pressure(e.blood_pressure.as_deref());
                let vitals = (
                    bp.map(|b| b.0),
                    bp.map(|b| b.1),
                    map::vital_int("pulse", e.pulse.as_deref()),
                    map::vital_int("respiratory_rate", e.respiration.as_deref()),
                    map::vital_decimal("temperature", e.temperature.as_deref()),
                    map::vital_int("oxygen_saturation", e.spo2.as_deref()),
                    map::vital_decimal("weight", e.weight.as_deref()),
                    map::vital_decimal("height", e.height.as_deref()),
                );
                let any_vital = vitals.0.is_some()
                    || vitals.2.is_some()
                    || vitals.3.is_some()
                    || vitals.4.is_some()
                    || vitals.5.is_some()
                    || vitals.6.is_some()
                    || vitals.7.is_some();
                let mut first = None;
                if any_vital {
                    let id = Uuid::now_v7();
                    sqlx::query(
                        "INSERT INTO emr.vital_sign
                            (id, facility_id, visit_id, patient_id, systolic, diastolic, pulse,
                             respiratory_rate, temperature, oxygen_saturation, weight, height,
                             recorded_at, recorded_by)
                         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14)",
                    )
                    .bind(id)
                    .bind(f)
                    .bind(visit)
                    .bind(patient)
                    .bind(vitals.0)
                    .bind(vitals.1)
                    .bind(vitals.2)
                    .bind(vitals.3)
                    .bind(vitals.4)
                    .bind(vitals.5)
                    .bind(vitals.6)
                    .bind(vitals.7)
                    .bind(at)
                    .bind(user)
                    .execute(self.c())
                    .await
                    .map_err(tgt)?;
                    self.report.count("vital signs").written += 1;
                    first = Some(id);
                }
                let plan = match (
                    map::text(e.plan.as_deref()),
                    map::text(e.instruction.as_deref()),
                ) {
                    (Some(p), Some(i)) => Some(format!("{p}\n{i}")),
                    (p, i) => p.or(i),
                };
                let soap = (
                    map::text(e.complaint.as_deref()),
                    map::text(e.examination.as_deref()),
                    map::text(e.assessment.as_deref()),
                    plan,
                );
                if soap.0.is_some() || soap.1.is_some() || soap.2.is_some() || soap.3.is_some() {
                    let author = e
                        .author
                        .as_deref()
                        .and_then(|a| self.staff.get(a.trim()))
                        .cloned()
                        .unwrap_or_else(|| "Impor SIMRS-Khanza".to_owned());
                    let id = Uuid::now_v7();
                    sqlx::query(
                        "INSERT INTO emr.progress_note
                            (id, facility_id, visit_id, patient_id, author_id, author_name,
                             subjective, objective, assessment, plan, status, created_at,
                             updated_at, signed_at)
                         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, 'signed', $11, $11, $11)",
                    )
                    .bind(id)
                    .bind(f)
                    .bind(visit)
                    .bind(patient)
                    .bind(user)
                    .bind(author)
                    .bind(soap.0)
                    .bind(soap.1)
                    .bind(soap.2)
                    .bind(soap.3)
                    .bind(at)
                    .execute(self.c())
                    .await
                    .map_err(tgt)?;
                    self.report.count("CPPT note").written += 1;
                    first = first.or(Some(id));
                }
                if let Some(substance) = map::allergy(e.allergy.as_deref()) {
                    let akey = format!("{patient}|{}", substance.to_lowercase());
                    if self.known("allergy", &akey).await?.is_none() {
                        let id = Uuid::now_v7();
                        sqlx::query(
                            "INSERT INTO emr.allergy
                                (id, facility_id, patient_id, substance, recorded_at, recorded_by)
                             VALUES ($1, $2, $3, $4, $5, $6)",
                        )
                        .bind(id)
                        .bind(f)
                        .bind(patient)
                        .bind(&substance)
                        .bind(at)
                        .bind(user)
                        .execute(self.c())
                        .await
                        .map_err(tgt)?;
                        self.remember("allergy", &akey, id).await?;
                        self.report.count("allergy").written += 1;
                    }
                }
                // Remembered even when empty, so it is not read again.
                self.remember("examination", &key, first.unwrap_or(visit))
                    .await?;
                self.report.count("examination").written += 1;
            }
            self.checkpoint().await?;
            if short {
                break;
            }
        }
        Ok(())
    }
}

fn parse_date(v: Option<&str>) -> Option<Date> {
    let t = v?.trim();
    Date::parse(t.get(..10)?, format_description!("[year]-[month]-[day]")).ok()
}

fn parse_time(v: Option<&str>) -> Option<Time> {
    let t = v?.trim();
    Time::parse(t.get(..8)?, format_description!("[hour]:[minute]:[second]")).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn old_dates() {
        assert!(parse_date(Some("0000-00-00")).is_none());
        assert!(parse_date(Some("2024-05-02")).is_some());
        assert!(parse_time(Some("08:15:00")).is_some());
        assert!(parse_time(Some("")).is_none());
    }
}
