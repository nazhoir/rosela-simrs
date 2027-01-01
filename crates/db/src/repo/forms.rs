// SPDX-License-Identifier: AGPL-3.0-or-later
//! Clinical forms: the definitions records were filled with, the records,
//! and the register of signed ones.

use sqlx::PgConnection;
use time::{Date, OffsetDateTime};
use uuid::Uuid;

/// Keeps a definition the first time a record is filled with it.
pub async fn keep_definition(
    c: &mut PgConnection,
    digest: &str,
    code: &str,
    definition: &serde_json::Value,
) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO emr.form_definition (digest, code, definition) VALUES ($1, $2, $3)
         ON CONFLICT (digest) DO NOTHING",
        digest,
        code,
        definition
    )
    .execute(c)
    .await?;
    Ok(())
}

pub async fn definition(
    c: &mut PgConnection,
    digest: &str,
) -> sqlx::Result<Option<serde_json::Value>> {
    sqlx::query_scalar!(
        "SELECT definition FROM emr.form_definition WHERE digest = $1",
        digest
    )
    .fetch_optional(c)
    .await
}

#[derive(Debug, Clone)]
pub struct RecordRow {
    pub id: Uuid,
    pub facility_id: Uuid,
    /// Empty when the record was imported and its visit was not.
    pub visit_id: Option<Uuid>,
    /// The visit's number in the system the record was imported from.
    pub old_reference: Option<String>,
    pub patient_id: Uuid,
    pub form_code: String,
    pub category: String,
    pub definition: String,
    pub answers: serde_json::Value,
    pub result: serde_json::Value,
    pub outcome: Option<String>,
    pub level: Option<String>,
    pub status: String,
    pub author_id: Uuid,
    pub author_name: String,
    pub author_profession: Option<String>,
    pub observed_at: OffsetDateTime,
    pub created_at: OffsetDateTime,
    pub updated_at: OffsetDateTime,
    pub signed_at: Option<OffsetDateTime>,
    pub replaces: Option<Uuid>,
    pub replaced_by: Option<Uuid>,
    pub correction_reason: Option<String>,
    pub voided_at: Option<OffsetDateTime>,
    pub voided_by_name: Option<String>,
    pub void_reason: Option<String>,
    pub number: Option<String>,
    /// `[{"role", "name", "drawing"}]`
    pub signatures: serde_json::Value,
}

pub async fn insert(c: &mut PgConnection, r: &RecordRow) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO emr.form_record (id, facility_id, visit_id, patient_id, form_code, category,
                definition, answers, result, outcome, level, status, author_id, author_name,
                author_profession, signed_at, replaces, correction_reason, observed_at,
                number, signatures)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16, $17, $18, $19,
                 $20, $21)",
        r.id,
        r.facility_id,
        r.visit_id,
        r.patient_id,
        r.form_code,
        r.category,
        r.definition,
        r.answers,
        r.result,
        r.outcome,
        r.level,
        r.status,
        r.author_id,
        r.author_name,
        r.author_profession,
        r.signed_at,
        r.replaces,
        r.correction_reason,
        r.observed_at,
        r.number,
        r.signatures
    )
    .execute(c)
    .await?;
    Ok(())
}

/// Saves a draft, and signs it when `signed_at` is given. False when the
/// record is no longer a draft.
pub async fn update_draft(c: &mut PgConnection, r: &RecordRow) -> sqlx::Result<bool> {
    let done = sqlx::query!(
        "UPDATE emr.form_record
         SET answers = $3, result = $4, outcome = $5, level = $6, status = $7, signed_at = $8,
             observed_at = $9, number = $10, signatures = $11, updated_at = now()
         WHERE facility_id = $1 AND id = $2 AND status = 'draft'",
        r.facility_id,
        r.id,
        r.answers,
        r.result,
        r.outcome,
        r.level,
        r.status,
        r.signed_at,
        r.observed_at,
        r.number,
        r.signatures
    )
    .execute(c)
    .await?;
    Ok(done.rows_affected() == 1)
}

/// The next number of a kind of letter in a year. The row stays locked
/// until the transaction ends, so no number is given twice.
pub async fn next_letter(
    c: &mut PgConnection,
    facility_id: Uuid,
    code: &str,
    year: i32,
) -> sqlx::Result<i32> {
    sqlx::query_scalar!(
        "INSERT INTO emr.letter_counter (facility_id, code, year, last_value) VALUES ($1, $2, $3, 1)
         ON CONFLICT (facility_id, code, year)
         DO UPDATE SET last_value = emr.letter_counter.last_value + 1
         RETURNING last_value",
        facility_id,
        code,
        year
    )
    .fetch_one(c)
    .await
}

pub async fn mark_replaced(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Uuid,
    by: Uuid,
) -> sqlx::Result<bool> {
    let done = sqlx::query!(
        "UPDATE emr.form_record SET replaced_by = $3
         WHERE facility_id = $1 AND id = $2 AND status = 'signed' AND replaced_by IS NULL",
        facility_id,
        id,
        by
    )
    .execute(c)
    .await?;
    Ok(done.rows_affected() == 1)
}

/// Marks a record as entered in error. It stays readable.
pub async fn void(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Uuid,
    by_name: &str,
    reason: &str,
) -> sqlx::Result<bool> {
    let done = sqlx::query!(
        "UPDATE emr.form_record
         SET status = 'voided', voided_at = now(), voided_by_name = $3, void_reason = $4
         WHERE facility_id = $1 AND id = $2 AND status <> 'voided' AND replaced_by IS NULL",
        facility_id,
        id,
        by_name,
        reason
    )
    .execute(c)
    .await?;
    Ok(done.rows_affected() == 1)
}

/// Reads `RecordRow`: the columns every query of it shares, then the rest.
macro_rules! select_record {
    ($rest:literal, $($arg:expr),+ $(,)?) => {
        sqlx::query_as!(
            RecordRow,
            "SELECT id, facility_id, visit_id, old_reference, patient_id, form_code, category, definition, answers,
                result, outcome, level, status, author_id, author_name, author_profession,
                observed_at, created_at, updated_at, signed_at, replaces, replaced_by, correction_reason,
                voided_at, voided_by_name, void_reason, number, signatures
             FROM emr.form_record " + $rest,
            $($arg),+
        )
    };
}

pub async fn get(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Uuid,
) -> sqlx::Result<Option<RecordRow>> {
    select_record!("WHERE facility_id = $1 AND id = $2", facility_id, id)
        .fetch_optional(c)
        .await
}

/// The records of a visit; other people's drafts are left out.
pub async fn of_visit(
    c: &mut PgConnection,
    facility_id: Uuid,
    visit_id: Uuid,
    viewer: Uuid,
) -> sqlx::Result<Vec<RecordRow>> {
    select_record!(
        "WHERE facility_id = $1 AND visit_id = $2 AND (status <> 'draft' OR author_id = $3)
         ORDER BY created_at DESC, id DESC",
        facility_id,
        visit_id,
        viewer
    )
    .fetch_all(c)
    .await
}

/// The signed records of one form at a visit, in the order observed.
pub async fn series(
    c: &mut PgConnection,
    facility_id: Uuid,
    visit_id: Uuid,
    form_code: &str,
) -> sqlx::Result<Vec<RecordRow>> {
    select_record!(
        "WHERE facility_id = $1 AND visit_id = $2 AND form_code = $3 AND status = 'signed'
           AND replaced_by IS NULL
         ORDER BY observed_at, id",
        facility_id,
        visit_id,
        form_code
    )
    .fetch_all(c)
    .await
}

/// The signed records of a patient, newest first.
pub async fn of_patient(
    c: &mut PgConnection,
    facility_id: Uuid,
    patient_id: Uuid,
    form_code: Option<&str>,
) -> sqlx::Result<Vec<RecordRow>> {
    select_record!(
        "WHERE facility_id = $1 AND patient_id = $2 AND status = 'signed' AND replaced_by IS NULL
           AND ($3::text IS NULL OR form_code = $3)
         ORDER BY signed_at DESC, id DESC LIMIT 500",
        facility_id,
        patient_id,
        form_code
    )
    .fetch_all(c)
    .await
}

/// What the register is narrowed to; days are the facility's own.
#[derive(Debug, Clone, Copy)]
pub struct RegisterFilter<'a> {
    pub facility_id: Uuid,
    pub category: &'a str,
    pub form_code: Option<&'a str>,
    pub level: Option<&'a str>,
    pub from: Date,
    pub to: Date,
}

#[derive(Debug, Clone)]
pub struct RegisterRow {
    pub id: Uuid,
    pub visit_id: Option<Uuid>,
    pub old_reference: Option<String>,
    pub patient_id: Uuid,
    pub mrn: String,
    pub patient_name: String,
    pub sex: String,
    pub birth_date: Date,
    /// Of the visit, or the day an imported record was made.
    pub visit_date: Date,
    pub unit_name: Option<String>,
    pub form_code: String,
    pub outcome: Option<String>,
    pub level: Option<String>,
    pub author_name: String,
    pub signed_at: Option<OffsetDateTime>,
}

/// Signed records in force, newest first.
pub async fn register(
    c: &mut PgConnection,
    f: RegisterFilter<'_>,
    limit: i64,
) -> sqlx::Result<Vec<RegisterRow>> {
    sqlx::query_as!(
        RegisterRow,
        r#"SELECT r.id, r.visit_id, r.old_reference, r.patient_id, p.mrn,
                p.full_name AS patient_name, p.sex, p.birth_date,
                coalesce(v.visit_date, (r.observed_at AT TIME ZONE f.time_zone)::date)
                    AS "visit_date!",
                u.name AS "unit_name?", r.form_code, r.outcome, r.level, r.author_name,
                r.signed_at
         FROM emr.form_record r
         JOIN patient.patient p ON p.id = r.patient_id
         JOIN core.facility f ON f.id = r.facility_id
         LEFT JOIN visit.visit v ON v.id = r.visit_id
         LEFT JOIN core.unit u ON u.id = v.unit_id
         WHERE r.facility_id = $1 AND r.status = 'signed' AND r.replaced_by IS NULL
           AND r.signed_at >= core.day_start($1, $2) AND r.signed_at < core.day_start($1, $3::date + 1)
           AND r.category = $4
           AND ($5::text IS NULL OR r.form_code = $5) AND ($6::text IS NULL OR r.level = $6)
         ORDER BY r.signed_at DESC, r.id DESC LIMIT $7"#,
        f.facility_id,
        f.from,
        f.to,
        f.category,
        f.form_code,
        f.level,
        limit
    )
    .fetch_all(c)
    .await
}

#[derive(Debug, Clone)]
pub struct RecapRow {
    pub form_code: String,
    pub level: Option<String>,
    pub records: i64,
    pub patients: i64,
}

/// How many signed records in force each form has at each level.
pub async fn recap(c: &mut PgConnection, f: RegisterFilter<'_>) -> sqlx::Result<Vec<RecapRow>> {
    sqlx::query_as!(
        RecapRow,
        r#"SELECT form_code, level, count(*) AS "records!",
                  count(DISTINCT patient_id) AS "patients!"
           FROM emr.form_record
           WHERE facility_id = $1 AND status = 'signed' AND replaced_by IS NULL
             AND signed_at >= core.day_start($1, $2) AND signed_at < core.day_start($1, $3::date + 1)
             AND category = $4
             AND ($5::text IS NULL OR form_code = $5) AND ($6::text IS NULL OR level = $6)
           GROUP BY form_code, level ORDER BY form_code, level"#,
        f.facility_id,
        f.from,
        f.to,
        f.category,
        f.form_code,
        f.level
    )
    .fetch_all(c)
    .await
}
