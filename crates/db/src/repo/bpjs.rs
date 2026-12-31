// SPDX-License-Identifier: AGPL-3.0-or-later
//! BPJS VClaim: settings, code mappings, SEP and control letters.

use sqlx::PgConnection;
use time::{Date, OffsetDateTime};
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct SettingRow {
    pub facility_id: Uuid,
    pub enabled: bool,
    pub environment: String,
    pub vclaim_url: String,
    pub cons_id: String,
    /// Encrypted; see the migration.
    pub secret: Vec<u8>,
    /// Encrypted.
    pub user_key: Vec<u8>,
    pub ppk_code: String,
    pub updated_at: OffsetDateTime,
}

pub async fn get_setting(
    c: &mut PgConnection,
    facility_id: Uuid,
) -> sqlx::Result<Option<SettingRow>> {
    sqlx::query_as!(
        SettingRow,
        "SELECT facility_id, enabled, environment, vclaim_url, cons_id, secret, user_key,
                ppk_code, updated_at
         FROM integration.bpjs_setting WHERE facility_id = $1",
        facility_id
    )
    .fetch_optional(c)
    .await
}

pub async fn save_setting(c: &mut PgConnection, s: &SettingRow, by: Uuid) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO integration.bpjs_setting (facility_id, enabled, environment, vclaim_url,
                cons_id, secret, user_key, ppk_code, updated_by)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
         ON CONFLICT (facility_id) DO UPDATE SET enabled = $2, environment = $3, vclaim_url = $4,
                cons_id = $5, secret = $6, user_key = $7, ppk_code = $8, updated_by = $9,
                updated_at = now()",
        s.facility_id,
        s.enabled,
        s.environment,
        s.vclaim_url,
        s.cons_id,
        s.secret,
        s.user_key,
        s.ppk_code,
        by
    )
    .execute(c)
    .await?;
    Ok(())
}

#[derive(Debug, Clone)]
pub struct MappingRow {
    pub id: Uuid,
    pub name: String,
    pub code: Option<String>,
}

/// Outpatient and emergency units with their BPJS polyclinic code.
pub async fn list_poli(c: &mut PgConnection, facility_id: Uuid) -> sqlx::Result<Vec<MappingRow>> {
    sqlx::query_as!(
        MappingRow,
        r#"SELECT u.id, u.name, b.poli_code AS "code?"
           FROM core.unit u
           LEFT JOIN integration.bpjs_poli b ON b.unit_id = u.id
           WHERE u.facility_id = $1 AND u.kind IN ('outpatient', 'emergency') AND u.is_active
           ORDER BY u.code"#,
        facility_id
    )
    .fetch_all(c)
    .await
}

/// Active doctors with their BPJS doctor code.
pub async fn list_doctors(
    c: &mut PgConnection,
    facility_id: Uuid,
) -> sqlx::Result<Vec<MappingRow>> {
    sqlx::query_as!(
        MappingRow,
        r#"SELECT e.id, e.full_name AS name, b.dpjp_code AS "code?"
           FROM core.employee e
           LEFT JOIN integration.bpjs_doctor b ON b.employee_id = e.id
           WHERE e.facility_id = $1 AND e.is_active
             AND e.practitioner_kind IN ('doctor', 'specialist', 'dentist')
           ORDER BY e.full_name"#,
        facility_id
    )
    .fetch_all(c)
    .await
}

pub async fn set_poli(
    c: &mut PgConnection,
    facility_id: Uuid,
    unit_id: Uuid,
    code: Option<&str>,
) -> sqlx::Result<()> {
    match code {
        Some(code) => {
            sqlx::query!(
                "INSERT INTO integration.bpjs_poli (unit_id, facility_id, poli_code)
                 VALUES ($1, $2, $3)
                 ON CONFLICT (unit_id) DO UPDATE SET poli_code = $3",
                unit_id,
                facility_id,
                code
            )
            .execute(c)
            .await?;
        }
        None => {
            sqlx::query!(
                "DELETE FROM integration.bpjs_poli WHERE facility_id = $1 AND unit_id = $2",
                facility_id,
                unit_id
            )
            .execute(c)
            .await?;
        }
    }
    Ok(())
}

pub async fn set_doctor(
    c: &mut PgConnection,
    facility_id: Uuid,
    employee_id: Uuid,
    code: Option<&str>,
) -> sqlx::Result<()> {
    match code {
        Some(code) => {
            sqlx::query!(
                "INSERT INTO integration.bpjs_doctor (employee_id, facility_id, dpjp_code)
                 VALUES ($1, $2, $3)
                 ON CONFLICT (employee_id) DO UPDATE SET dpjp_code = $3",
                employee_id,
                facility_id,
                code
            )
            .execute(c)
            .await?;
        }
        None => {
            sqlx::query!(
                "DELETE FROM integration.bpjs_doctor WHERE facility_id = $1 AND employee_id = $2",
                facility_id,
                employee_id
            )
            .execute(c)
            .await?;
        }
    }
    Ok(())
}

pub async fn poli_code(
    c: &mut PgConnection,
    facility_id: Uuid,
    unit_id: Uuid,
) -> sqlx::Result<Option<String>> {
    sqlx::query_scalar!(
        "SELECT poli_code FROM integration.bpjs_poli WHERE facility_id = $1 AND unit_id = $2",
        facility_id,
        unit_id
    )
    .fetch_optional(c)
    .await
}

pub async fn dpjp_code(
    c: &mut PgConnection,
    facility_id: Uuid,
    employee_id: Uuid,
) -> sqlx::Result<Option<String>> {
    sqlx::query_scalar!(
        "SELECT dpjp_code FROM integration.bpjs_doctor WHERE facility_id = $1 AND employee_id = $2",
        facility_id,
        employee_id
    )
    .fetch_optional(c)
    .await
}

#[derive(Debug, Clone)]
pub struct SepRow {
    pub id: Uuid,
    pub facility_id: Uuid,
    pub visit_id: Uuid,
    pub number: String,
    pub card_number: String,
    pub sep_date: Date,
    pub service: String,
    pub basis: String,
    pub referral_number: Option<String>,
    pub referral_date: Option<Date>,
    pub referral_ppk: Option<String>,
    pub control_number: Option<String>,
    pub poli_code: String,
    pub dpjp_code: String,
    pub diagnosis_code: String,
    pub class_entitled: Option<String>,
    pub participant_name: String,
    pub participant_kind: Option<String>,
    pub created_by: Uuid,
    pub created_at: OffsetDateTime,
    pub deleted_at: Option<OffsetDateTime>,
    pub delete_reason: Option<String>,
}

pub async fn insert_sep(c: &mut PgConnection, s: &SepRow) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO integration.bpjs_sep (id, facility_id, visit_id, number, card_number,
                sep_date, service, basis, referral_number, referral_date, referral_ppk,
                control_number, poli_code, dpjp_code, diagnosis_code, class_entitled,
                participant_name, participant_kind, created_by)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16, $17,
                 $18, $19)",
        s.id,
        s.facility_id,
        s.visit_id,
        s.number,
        s.card_number,
        s.sep_date,
        s.service,
        s.basis,
        s.referral_number,
        s.referral_date,
        s.referral_ppk,
        s.control_number,
        s.poli_code,
        s.dpjp_code,
        s.diagnosis_code,
        s.class_entitled,
        s.participant_name,
        s.participant_kind,
        s.created_by
    )
    .execute(c)
    .await?;
    Ok(())
}

/// The SEP of a visit that was not deleted.
pub async fn active_sep(
    c: &mut PgConnection,
    facility_id: Uuid,
    visit_id: Uuid,
) -> sqlx::Result<Option<SepRow>> {
    sqlx::query_as!(
        SepRow,
        "SELECT id, facility_id, visit_id, number, card_number, sep_date, service, basis,
                referral_number, referral_date, referral_ppk, control_number, poli_code,
                dpjp_code, diagnosis_code, class_entitled, participant_name, participant_kind,
                created_by, created_at, deleted_at, delete_reason
         FROM integration.bpjs_sep
         WHERE facility_id = $1 AND visit_id = $2 AND deleted_at IS NULL",
        facility_id,
        visit_id
    )
    .fetch_optional(c)
    .await
}

pub async fn delete_sep(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Uuid,
    by: Uuid,
    reason: &str,
) -> sqlx::Result<bool> {
    let done = sqlx::query!(
        "UPDATE integration.bpjs_sep SET deleted_at = now(), deleted_by = $3, delete_reason = $4
         WHERE facility_id = $1 AND id = $2 AND deleted_at IS NULL",
        facility_id,
        id,
        by,
        reason
    )
    .execute(c)
    .await?;
    Ok(done.rows_affected() == 1)
}

#[derive(Debug, Clone)]
pub struct ControlRow {
    pub id: Uuid,
    pub facility_id: Uuid,
    pub visit_id: Uuid,
    pub sep_number: String,
    pub number: String,
    pub planned_date: Date,
    pub unit_id: Uuid,
    pub unit_name: String,
    pub employee_id: Uuid,
    pub doctor_name: String,
    pub created_at: OffsetDateTime,
}

pub struct NewControl<'a> {
    pub facility_id: Uuid,
    pub visit_id: Uuid,
    pub sep_number: &'a str,
    pub number: &'a str,
    pub planned_date: Date,
    pub unit_id: Uuid,
    pub employee_id: Uuid,
    pub poli_code: &'a str,
    pub dpjp_code: &'a str,
    pub created_by: Uuid,
}

pub async fn insert_control(c: &mut PgConnection, n: &NewControl<'_>) -> sqlx::Result<Uuid> {
    let id = Uuid::now_v7();
    sqlx::query!(
        "INSERT INTO integration.bpjs_control_letter (id, facility_id, visit_id, sep_number,
                number, planned_date, unit_id, employee_id, poli_code, dpjp_code, created_by)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)",
        id,
        n.facility_id,
        n.visit_id,
        n.sep_number,
        n.number,
        n.planned_date,
        n.unit_id,
        n.employee_id,
        n.poli_code,
        n.dpjp_code,
        n.created_by
    )
    .execute(c)
    .await?;
    Ok(id)
}

/// Reads `ControlRow`: the columns and tables every query of it shares, then the
/// rest of the query.
macro_rules! select_control {
    ($rest:literal, $($arg:expr),+ $(,)?) => {
        sqlx::query_as!(
            ControlRow,
            "SELECT l.id, l.facility_id, l.visit_id, l.sep_number, l.number, l.planned_date,
                l.unit_id, u.name AS unit_name, l.employee_id, e.full_name AS doctor_name,
                l.created_at
         FROM integration.bpjs_control_letter l" + $rest,
            $($arg),+
        )
    };
}

pub async fn controls_of_visit(
    c: &mut PgConnection,
    facility_id: Uuid,
    visit_id: Uuid,
) -> sqlx::Result<Vec<ControlRow>> {
    select_control!(
        "
         JOIN core.unit u ON u.id = l.unit_id
         JOIN core.employee e ON e.id = l.employee_id
         WHERE l.facility_id = $1 AND l.visit_id = $2
         ORDER BY l.created_at DESC",
        facility_id,
        visit_id
    )
    .fetch_all(c)
    .await
}

/// Control letters of a patient that point to a day on or after `from`.
pub async fn controls_of_patient(
    c: &mut PgConnection,
    facility_id: Uuid,
    patient_id: Uuid,
    from: Date,
) -> sqlx::Result<Vec<ControlRow>> {
    select_control!(
        "
         JOIN visit.visit v ON v.id = l.visit_id
         JOIN core.unit u ON u.id = l.unit_id
         JOIN core.employee e ON e.id = l.employee_id
         WHERE l.facility_id = $1 AND v.patient_id = $2 AND l.planned_date >= $3
         ORDER BY l.planned_date",
        facility_id,
        patient_id,
        from
    )
    .fetch_all(c)
    .await
}

// ----- other letters -----------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct LetterRow {
    pub id: Uuid,
    pub visit_id: Uuid,
    pub kind: String,
    pub number: String,
    pub card_number: String,
    pub planned_date: Option<Date>,
    pub content: serde_json::Value,
    pub created_at: OffsetDateTime,
    pub created_by_name: String,
}

pub struct NewLetter<'a> {
    pub id: Uuid,
    pub visit_id: Uuid,
    pub kind: &'a str,
    pub number: &'a str,
    pub card_number: &'a str,
    pub planned_date: Option<Date>,
    pub content: &'a serde_json::Value,
}

pub async fn insert_letter(
    c: &mut PgConnection,
    facility_id: Uuid,
    n: &NewLetter<'_>,
    by: Uuid,
) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO integration.bpjs_letter (id, facility_id, visit_id, kind, number,
                card_number, planned_date, content, created_by)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)",
        n.id,
        facility_id,
        n.visit_id,
        n.kind,
        n.number,
        n.card_number,
        n.planned_date,
        n.content,
        by
    )
    .execute(c)
    .await?;
    Ok(())
}

/// The letters of a visit, or one letter, that were not deleted, newest
/// first.
pub async fn letters(
    c: &mut PgConnection,
    facility_id: Uuid,
    visit_id: Option<Uuid>,
    id: Option<Uuid>,
) -> sqlx::Result<Vec<LetterRow>> {
    sqlx::query_as!(
        LetterRow,
        "SELECT l.id, l.visit_id, l.kind, l.number, l.card_number, l.planned_date, l.content,
                l.created_at, u.display_name AS created_by_name
         FROM integration.bpjs_letter l
         JOIN iam.user_account u ON u.id = l.created_by
         WHERE l.facility_id = $1 AND l.deleted_at IS NULL
           AND ($2::uuid IS NULL OR l.visit_id = $2) AND ($3::uuid IS NULL OR l.id = $3)
           AND NOT ($2::uuid IS NULL AND $3::uuid IS NULL)
         ORDER BY l.created_at DESC",
        facility_id,
        visit_id,
        id
    )
    .fetch_all(c)
    .await
}

pub async fn delete_letter(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Uuid,
    by: Uuid,
    reason: &str,
) -> sqlx::Result<bool> {
    let done = sqlx::query!(
        "UPDATE integration.bpjs_letter SET deleted_at = now(), deleted_by = $3, delete_reason = $4
         WHERE facility_id = $1 AND id = $2 AND deleted_at IS NULL",
        facility_id,
        id,
        by,
        reason
    )
    .execute(c)
    .await?;
    Ok(done.rows_affected() == 1)
}

// ----- the other gateways --------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct ServiceRow {
    pub facility_id: Uuid,
    pub service: String,
    pub enabled: bool,
    pub base_url: String,
    pub cons_id: Option<String>,
    pub secret: Option<Vec<u8>>,
    pub user_key: Vec<u8>,
    pub username: Option<String>,
    pub password: Option<Vec<u8>>,
    pub ppk_code: Option<String>,
    pub updated_at: OffsetDateTime,
}

pub async fn services(c: &mut PgConnection, facility_id: Uuid) -> sqlx::Result<Vec<ServiceRow>> {
    sqlx::query_as!(
        ServiceRow,
        "SELECT facility_id, service, enabled, base_url, cons_id, secret, user_key, username,
                password, ppk_code, updated_at
         FROM integration.bpjs_service WHERE facility_id = $1 ORDER BY service",
        facility_id
    )
    .fetch_all(c)
    .await
}

pub async fn save_service(c: &mut PgConnection, s: &ServiceRow, by: Uuid) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO integration.bpjs_service (facility_id, service, enabled, base_url, cons_id,
                secret, user_key, username, password, ppk_code, updated_by)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)
         ON CONFLICT (facility_id, service) DO UPDATE SET enabled = $3, base_url = $4,
                cons_id = $5, secret = $6, user_key = $7, username = $8, password = $9,
                ppk_code = $10, updated_by = $11, updated_at = now()",
        s.facility_id,
        s.service,
        s.enabled,
        s.base_url,
        s.cons_id,
        s.secret,
        s.user_key,
        s.username,
        s.password,
        s.ppk_code,
        by
    )
    .execute(c)
    .await?;
    Ok(())
}

/// Order letters for admission of a patient planned for `from` or later.
pub async fn admission_orders_of_patient(
    c: &mut PgConnection,
    facility_id: Uuid,
    patient_id: Uuid,
    from: Date,
) -> sqlx::Result<Vec<LetterRow>> {
    sqlx::query_as!(
        LetterRow,
        "SELECT l.id, l.visit_id, l.kind, l.number, l.card_number, l.planned_date, l.content,
                l.created_at, u.display_name AS created_by_name
         FROM integration.bpjs_letter l
         JOIN visit.visit v ON v.id = l.visit_id
         JOIN iam.user_account u ON u.id = l.created_by
         WHERE l.facility_id = $1 AND v.patient_id = $2 AND l.kind = 'admission_order'
           AND l.deleted_at IS NULL AND l.planned_date >= $3
         ORDER BY l.planned_date, l.created_at",
        facility_id,
        patient_id,
        from
    )
    .fetch_all(c)
    .await
}
