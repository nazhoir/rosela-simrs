// SPDX-License-Identifier: AGPL-3.0-or-later
//! Patients and their medical record numbers. Rows are never deleted.

use sqlx::PgConnection;
use time::{Date, OffsetDateTime};
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct PatientRow {
    pub id: Uuid,
    pub facility_id: Uuid,
    pub mrn: String,
    pub nik: Option<String>,
    pub nik_absent_reason: Option<String>,
    pub other_identifier: Option<String>,
    pub full_name: String,
    pub birth_place: Option<String>,
    pub birth_date: Date,
    pub sex: String,
    pub religion: Option<String>,
    pub occupation: Option<String>,
    pub education: Option<String>,
    pub marital_status: Option<String>,
    pub phone: Option<String>,
    pub address: Option<String>,
    pub village: Option<String>,
    pub district: Option<String>,
    pub regency: Option<String>,
    pub province: Option<String>,
    pub mother_name: Option<String>,
    pub emergency_name: Option<String>,
    pub emergency_phone: Option<String>,
    pub ihs_number: Option<String>,
    pub created_at: OffsetDateTime,
    pub updated_at: OffsetDateTime,
}

/// Takes the next medical record number of a facility. The counter row is
/// locked until the transaction ends, so two registrations never get the
/// same number.
pub async fn next_mrn_value(c: &mut PgConnection, facility_id: Uuid) -> sqlx::Result<i64> {
    sqlx::query_scalar!(
        "INSERT INTO patient.mrn_sequence (facility_id, last_value) VALUES ($1, 1)
         ON CONFLICT (facility_id) DO UPDATE SET last_value = patient.mrn_sequence.last_value + 1
         RETURNING last_value",
        facility_id
    )
    .fetch_one(c)
    .await
}

pub async fn insert(c: &mut PgConnection, p: &PatientRow, actor: Option<Uuid>) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO patient.patient (
            id, facility_id, mrn, nik, nik_absent_reason, other_identifier, full_name, birth_place,
            birth_date, sex, religion, occupation, education, marital_status, phone, address,
            village, district, regency, province, mother_name, emergency_name, emergency_phone,
            ihs_number, created_by, updated_by)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16,
                 $17, $18, $19, $20, $21, $22, $23, $24, $25, $25)",
        p.id,
        p.facility_id,
        p.mrn,
        p.nik,
        p.nik_absent_reason,
        p.other_identifier,
        p.full_name,
        p.birth_place,
        p.birth_date,
        p.sex,
        p.religion,
        p.occupation,
        p.education,
        p.marital_status,
        p.phone,
        p.address,
        p.village,
        p.district,
        p.regency,
        p.province,
        p.mother_name,
        p.emergency_name,
        p.emergency_phone,
        p.ihs_number,
        actor
    )
    .execute(c)
    .await?;
    Ok(())
}

/// Corrects a patient's identity. The medical record number never changes.
pub async fn update(c: &mut PgConnection, p: &PatientRow, actor: Uuid) -> sqlx::Result<bool> {
    let done = sqlx::query!(
        "UPDATE patient.patient SET
            nik = $3, nik_absent_reason = $4, other_identifier = $5, full_name = $6,
            birth_place = $7, birth_date = $8, sex = $9, religion = $10, occupation = $11,
            education = $12, marital_status = $13, phone = $14, address = $15, village = $16,
            district = $17, regency = $18, province = $19, mother_name = $20,
            emergency_name = $21, emergency_phone = $22, updated_at = now(), updated_by = $23
         WHERE facility_id = $1 AND id = $2",
        p.facility_id,
        p.id,
        p.nik,
        p.nik_absent_reason,
        p.other_identifier,
        p.full_name,
        p.birth_place,
        p.birth_date,
        p.sex,
        p.religion,
        p.occupation,
        p.education,
        p.marital_status,
        p.phone,
        p.address,
        p.village,
        p.district,
        p.regency,
        p.province,
        p.mother_name,
        p.emergency_name,
        p.emergency_phone,
        actor
    )
    .execute(c)
    .await?;
    Ok(done.rows_affected() == 1)
}

pub async fn set_ihs_number(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Uuid,
    ihs_number: &str,
) -> sqlx::Result<()> {
    sqlx::query!(
        "UPDATE patient.patient SET ihs_number = $3 WHERE facility_id = $1 AND id = $2",
        facility_id,
        id,
        ihs_number
    )
    .execute(c)
    .await?;
    Ok(())
}

/// Which of these patients are registered without a NIK for `reason`.
pub async fn without_nik(
    c: &mut PgConnection,
    facility_id: Uuid,
    ids: &[Uuid],
    reason: &str,
) -> sqlx::Result<Vec<Uuid>> {
    sqlx::query_scalar!(
        "SELECT id FROM patient.patient
         WHERE facility_id = $1 AND id = ANY($2) AND nik_absent_reason = $3",
        facility_id,
        ids,
        reason
    )
    .fetch_all(c)
    .await
}

/// Reads `PatientRow`: the columns and tables every query of it shares, then the
/// rest of the query.
macro_rules! select_patient {
    ($rest:literal, $($arg:expr),+ $(,)?) => {
        sqlx::query_as!(
            PatientRow,
            "SELECT id, facility_id, mrn, nik, nik_absent_reason, other_identifier, full_name,
                birth_place, birth_date, sex, religion, occupation, education, marital_status,
                phone, address, village, district, regency, province, mother_name,
                emergency_name, emergency_phone, ihs_number, created_at, updated_at" + $rest,
            $($arg),+
        )
    };
}

pub async fn get(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Uuid,
) -> sqlx::Result<Option<PatientRow>> {
    select_patient!(
        "
         FROM patient.patient WHERE facility_id = $1 AND id = $2",
        facility_id,
        id
    )
    .fetch_optional(c)
    .await
}

/// Finds a patient by medical record number or NIK (exact).
pub async fn find_by_identifier(
    c: &mut PgConnection,
    facility_id: Uuid,
    mrn: Option<&str>,
    nik: Option<&str>,
) -> sqlx::Result<Option<PatientRow>> {
    select_patient!(
        "
         FROM patient.patient
         WHERE facility_id = $1 AND (mrn = $2 OR nik = $3)
         LIMIT 1",
        facility_id,
        mrn,
        nik
    )
    .fetch_optional(c)
    .await
}

/// Search by medical record number, NIK, or a name fragment, optionally
/// with a birth date. Exact identifier matches come first.
pub async fn search(
    c: &mut PgConnection,
    facility_id: Uuid,
    mrn: Option<&str>,
    nik: Option<&str>,
    name: Option<&str>,
    birth_date: Option<Date>,
    limit: i64,
) -> sqlx::Result<Vec<PatientRow>> {
    select_patient!(
        "
         FROM patient.patient
         WHERE facility_id = $1
           -- One lookup per identifier, each with its own index.
           AND id = ANY (ARRAY(
               SELECT x.id FROM patient.patient x WHERE x.facility_id = $1 AND x.mrn = $2
               UNION ALL
               SELECT x.id FROM patient.patient x WHERE x.facility_id = $1 AND x.nik = $3
               UNION ALL
               SELECT patient.ids_by_name($1, $4)))
           AND ($5::date IS NULL OR birth_date = $5)
         ORDER BY (mrn = $2 OR nik = $3) DESC NULLS LAST, similarity(full_name, coalesce($4, '')) DESC, full_name
         LIMIT $6",
        facility_id,
        mrn,
        nik,
        name,
        birth_date,
        limit
    )
    .fetch_all(c)
    .await
}

#[derive(Debug, Clone, Default)]
pub struct DetailRow {
    pub ethnicity: Option<String>,
    pub language: Option<String>,
    pub disabilities: Vec<String>,
    pub employer: Option<String>,
    pub force: Option<String>,
    pub force_status: Option<String>,
    pub force_grade: Option<String>,
    pub force_rank: Option<String>,
    pub force_unit: Option<String>,
    pub force_position: Option<String>,
    pub note: Option<String>,
}

/// What is recorded beyond the identity; empty when nothing is.
pub async fn detail(
    c: &mut PgConnection,
    facility_id: Uuid,
    patient_id: Uuid,
) -> sqlx::Result<DetailRow> {
    Ok(sqlx::query_as!(
        DetailRow,
        "SELECT ethnicity, language, disabilities, employer, force, force_status, force_grade,
                force_rank, force_unit, force_position, note
         FROM patient.detail WHERE facility_id = $1 AND patient_id = $2",
        facility_id,
        patient_id
    )
    .fetch_optional(c)
    .await?
    .unwrap_or_default())
}

pub async fn save_detail(
    c: &mut PgConnection,
    facility_id: Uuid,
    patient_id: Uuid,
    d: &DetailRow,
    by: Uuid,
) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO patient.detail (patient_id, facility_id, ethnicity, language, disabilities,
                employer, force, force_status, force_grade, force_rank, force_unit,
                force_position, note, updated_by)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14)
         ON CONFLICT (patient_id) DO UPDATE SET
             ethnicity = $3, language = $4, disabilities = $5, employer = $6, force = $7,
             force_status = $8, force_grade = $9, force_rank = $10, force_unit = $11,
             force_position = $12, note = $13, updated_by = $14, updated_at = now()",
        patient_id,
        facility_id,
        d.ethnicity,
        d.language,
        &d.disabilities,
        d.employer,
        d.force,
        d.force_status,
        d.force_grade,
        d.force_rank,
        d.force_unit,
        d.force_position,
        d.note,
        by
    )
    .execute(c)
    .await?;
    Ok(())
}

/// Every value typed so far in a field that takes any text, as pairs of the
/// field and the value.
pub async fn detail_values(
    c: &mut PgConnection,
    facility_id: Uuid,
) -> sqlx::Result<Vec<(String, String)>> {
    Ok(sqlx::query!(
        r#"SELECT DISTINCT x.field AS "field!", x.value AS "value!"
           FROM patient.detail d
           CROSS JOIN LATERAL (VALUES
               ('ethnicity', d.ethnicity), ('language', d.language), ('employer', d.employer),
               ('force_grade', d.force_grade), ('force_rank', d.force_rank),
               ('force_unit', d.force_unit), ('force_position', d.force_position)
           ) AS x (field, value)
           WHERE d.facility_id = $1 AND x.value IS NOT NULL
           ORDER BY 1, 2 LIMIT 2000"#,
        facility_id
    )
    .fetch_all(c)
    .await?
    .into_iter()
    .map(|r| (r.field, r.value))
    .collect())
}
