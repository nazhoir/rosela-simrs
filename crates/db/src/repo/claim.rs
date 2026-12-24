// SPDX-License-Identifier: AGPL-3.0-or-later
//! INA-CBG claims: the connection to E-Klaim, the claims and the BPJS
//! visits that are ready to be claimed.

use rust_decimal::Decimal;
use serde_json::Value;
use sqlx::PgConnection;
use time::{Date, OffsetDateTime};
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct SettingRow {
    pub facility_id: Uuid,
    pub enabled: bool,
    pub url: String,
    pub encryption_key: Vec<u8>,
    pub coder_nik: String,
    pub tariff_code: String,
    pub updated_at: OffsetDateTime,
}

pub async fn get_setting(
    c: &mut PgConnection,
    facility_id: Uuid,
) -> sqlx::Result<Option<SettingRow>> {
    sqlx::query_as!(
        SettingRow,
        "SELECT facility_id, enabled, url, encryption_key, coder_nik, tariff_code, updated_at
         FROM claim.eklaim_setting WHERE facility_id = $1",
        facility_id
    )
    .fetch_optional(c)
    .await
}

pub async fn save_setting(c: &mut PgConnection, s: &SettingRow, by: Uuid) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO claim.eklaim_setting (facility_id, enabled, url, encryption_key, coder_nik,
                tariff_code, updated_by)
         VALUES ($1, $2, $3, $4, $5, $6, $7)
         ON CONFLICT (facility_id) DO UPDATE SET enabled = EXCLUDED.enabled,
             url = EXCLUDED.url, encryption_key = EXCLUDED.encryption_key,
             coder_nik = EXCLUDED.coder_nik, tariff_code = EXCLUDED.tariff_code,
             updated_by = EXCLUDED.updated_by, updated_at = now()",
        s.facility_id,
        s.enabled,
        s.url,
        s.encryption_key,
        s.coder_nik,
        s.tariff_code,
        by
    )
    .execute(c)
    .await?;
    Ok(())
}

#[derive(Debug, Clone)]
pub struct ClaimRow {
    pub id: Uuid,
    pub facility_id: Uuid,
    pub visit_id: Uuid,
    pub patient_id: Uuid,
    pub patient_name: String,
    pub mrn: String,
    pub birth_date: Date,
    pub sex: String,
    pub sep_number: String,
    pub card_number: String,
    pub care_kind: String,
    pub status: String,
    pub registered: bool,
    pub admitted_on: Date,
    pub discharged_on: Date,
    pub care_class: i16,
    pub discharge_status: i16,
    pub dpjp_name: String,
    pub diagnoses: String,
    pub procedures: String,
    pub tariffs: Value,
    pub total: Decimal,
    pub cbg_code: Option<String>,
    pub cbg_description: Option<String>,
    pub cbg_tariff: Option<Decimal>,
    pub grouped_at: Option<OffsetDateTime>,
    pub final_at: Option<OffsetDateTime>,
    pub sent_at: Option<OffsetDateTime>,
    pub updated_at: OffsetDateTime,
}

/// Claim data taken from the record.
#[derive(Debug, Clone)]
pub struct ClaimData {
    pub id: Uuid,
    pub facility_id: Uuid,
    pub visit_id: Uuid,
    pub patient_id: Uuid,
    pub sep_number: String,
    pub card_number: String,
    pub care_kind: String,
    pub admitted_on: Date,
    pub discharged_on: Date,
    pub care_class: i16,
    pub discharge_status: i16,
    pub dpjp_name: String,
    pub diagnoses: String,
    pub procedures: String,
    pub tariffs: Value,
    pub total: Decimal,
    pub created_by: Uuid,
}

/// Inserts a claim, or replaces the data of one that is not final yet.
/// Its grouping is dropped, since the data changed. Returns the id, or
/// `None` when the claim is final or sent.
pub async fn save_data(c: &mut PgConnection, d: &ClaimData) -> sqlx::Result<Option<Uuid>> {
    sqlx::query_scalar!(
        "INSERT INTO claim.claim (id, facility_id, visit_id, patient_id, sep_number, card_number,
                care_kind, admitted_on, discharged_on, care_class, discharge_status, dpjp_name,
                diagnoses, procedures, tariffs, total, created_by)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16, $17)
         ON CONFLICT (visit_id) DO UPDATE SET sep_number = EXCLUDED.sep_number,
             card_number = EXCLUDED.card_number, care_kind = EXCLUDED.care_kind,
             admitted_on = EXCLUDED.admitted_on, discharged_on = EXCLUDED.discharged_on,
             care_class = EXCLUDED.care_class, discharge_status = EXCLUDED.discharge_status,
             dpjp_name = EXCLUDED.dpjp_name, diagnoses = EXCLUDED.diagnoses,
             procedures = EXCLUDED.procedures, tariffs = EXCLUDED.tariffs,
             total = EXCLUDED.total, status = 'draft', cbg_code = NULL,
             cbg_description = NULL, cbg_tariff = NULL, grouped_at = NULL, updated_at = now()
           WHERE claim.status IN ('draft', 'grouped')
         RETURNING id",
        d.id,
        d.facility_id,
        d.visit_id,
        d.patient_id,
        d.sep_number,
        d.card_number,
        d.care_kind,
        d.admitted_on,
        d.discharged_on,
        d.care_class,
        d.discharge_status,
        d.dpjp_name,
        d.diagnoses,
        d.procedures,
        d.tariffs,
        d.total,
        d.created_by
    )
    .fetch_optional(c)
    .await
}

pub async fn get(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Uuid,
) -> sqlx::Result<Option<ClaimRow>> {
    sqlx::query_as!(
        ClaimRow,
        "SELECT k.id, k.facility_id, k.visit_id, k.patient_id, p.full_name AS patient_name,
                p.mrn, p.birth_date, p.sex, k.sep_number, k.card_number, k.care_kind, k.status,
                k.registered, k.admitted_on, k.discharged_on, k.care_class, k.discharge_status,
                k.dpjp_name, k.diagnoses, k.procedures, k.tariffs, k.total, k.cbg_code,
                k.cbg_description, k.cbg_tariff, k.grouped_at, k.final_at, k.sent_at,
                k.updated_at
         FROM claim.claim k JOIN patient.patient p ON p.id = k.patient_id
         WHERE k.facility_id = $1 AND k.id = $2",
        facility_id,
        id
    )
    .fetch_optional(c)
    .await
}

/// Claims by status and discharge day, newest first.
pub async fn list(
    c: &mut PgConnection,
    facility_id: Uuid,
    status: Option<&str>,
    from: Date,
    to: Date,
) -> sqlx::Result<Vec<ClaimRow>> {
    sqlx::query_as!(
        ClaimRow,
        "SELECT k.id, k.facility_id, k.visit_id, k.patient_id, p.full_name AS patient_name,
                p.mrn, p.birth_date, p.sex, k.sep_number, k.card_number, k.care_kind, k.status,
                k.registered, k.admitted_on, k.discharged_on, k.care_class, k.discharge_status,
                k.dpjp_name, k.diagnoses, k.procedures, k.tariffs, k.total, k.cbg_code,
                k.cbg_description, k.cbg_tariff, k.grouped_at, k.final_at, k.sent_at,
                k.updated_at
         FROM claim.claim k JOIN patient.patient p ON p.id = k.patient_id
         WHERE k.facility_id = $1 AND ($2::text IS NULL OR k.status = $2)
           AND k.discharged_on BETWEEN $3 AND $4
         ORDER BY k.discharged_on DESC, k.updated_at DESC
         LIMIT 500",
        facility_id,
        status,
        from,
        to
    )
    .fetch_all(c)
    .await
}

#[derive(Debug, Clone)]
pub struct CandidateRow {
    pub visit_id: Uuid,
    pub patient_name: String,
    pub mrn: String,
    pub sep_number: String,
    pub service: String,
    pub day: Date,
}

/// BPJS visits that have an SEP and no claim yet and are over: an
/// outpatient or emergency visit that finished, or a discharged
/// admission. A visit the patient was admitted from is claimed with the
/// admission.
pub async fn candidates(
    c: &mut PgConnection,
    facility_id: Uuid,
    from: Date,
    to: Date,
) -> sqlx::Result<Vec<CandidateRow>> {
    sqlx::query_as!(
        CandidateRow,
        r#"SELECT v.id AS visit_id, p.full_name AS patient_name, p.mrn, s.number AS sep_number,
                  s.service,
                  COALESCE((a.discharged_at AT TIME ZONE f.time_zone)::date, v.visit_date)
                      AS "day!"
           FROM integration.bpjs_sep s
           JOIN visit.visit v ON v.id = s.visit_id
           JOIN patient.patient p ON p.id = v.patient_id
           JOIN core.facility f ON f.id = v.facility_id
           LEFT JOIN inpatient.admission a ON a.visit_id = v.id
           LEFT JOIN claim.claim k ON k.visit_id = v.id
           WHERE s.facility_id = $1 AND s.deleted_at IS NULL AND k.id IS NULL
             AND NOT EXISTS (SELECT 1 FROM inpatient.admission o WHERE o.origin_visit_id = v.id)
             AND ((a.visit_id IS NULL AND v.status = 'finished') OR a.discharged_at IS NOT NULL)
             AND COALESCE((a.discharged_at AT TIME ZONE f.time_zone)::date, v.visit_date)
                 BETWEEN $2 AND $3
           ORDER BY 6 DESC, p.full_name
           LIMIT 500"#,
        facility_id,
        from,
        to
    )
    .fetch_all(c)
    .await
}

pub async fn set_registered(c: &mut PgConnection, facility_id: Uuid, id: Uuid) -> sqlx::Result<()> {
    sqlx::query!(
        "UPDATE claim.claim SET registered = true WHERE facility_id = $1 AND id = $2",
        facility_id,
        id
    )
    .execute(c)
    .await?;
    Ok(())
}

/// Stores the grouping of a claim whose data has not changed since it
/// was read (`updated_at`).
pub async fn set_grouped(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Uuid,
    read_at: OffsetDateTime,
    code: &str,
    description: &str,
    tariff: Decimal,
) -> sqlx::Result<bool> {
    let done = sqlx::query!(
        "UPDATE claim.claim SET status = 'grouped', cbg_code = $4, cbg_description = $5,
                cbg_tariff = $6, grouped_at = now(), updated_at = now()
         WHERE facility_id = $1 AND id = $2 AND updated_at = $3
           AND status IN ('draft', 'grouped')",
        facility_id,
        id,
        read_at,
        code,
        description,
        tariff
    )
    .execute(c)
    .await?;
    Ok(done.rows_affected() == 1)
}

pub async fn set_final(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Uuid,
    by: Uuid,
) -> sqlx::Result<bool> {
    let done = sqlx::query!(
        "UPDATE claim.claim SET status = 'final', final_at = now(), final_by = $3,
                updated_at = now()
         WHERE facility_id = $1 AND id = $2 AND status = 'grouped'",
        facility_id,
        id,
        by
    )
    .execute(c)
    .await?;
    Ok(done.rows_affected() == 1)
}

/// Opens a final claim for changes again; it keeps its grouping.
pub async fn set_reopened(c: &mut PgConnection, facility_id: Uuid, id: Uuid) -> sqlx::Result<bool> {
    let done = sqlx::query!(
        "UPDATE claim.claim SET status = 'grouped', final_at = NULL, final_by = NULL,
                updated_at = now()
         WHERE facility_id = $1 AND id = $2 AND status = 'final'",
        facility_id,
        id
    )
    .execute(c)
    .await?;
    Ok(done.rows_affected() == 1)
}

pub async fn set_sent(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Uuid,
    by: Uuid,
) -> sqlx::Result<bool> {
    let done = sqlx::query!(
        "UPDATE claim.claim SET status = 'sent', sent_at = now(), sent_by = $3,
                updated_at = now()
         WHERE facility_id = $1 AND id = $2 AND status = 'final'",
        facility_id,
        id,
        by
    )
    .execute(c)
    .await?;
    Ok(done.rows_affected() == 1)
}

/// Claims of a period by status, for the summary on the claims page.
pub async fn totals(
    c: &mut PgConnection,
    facility_id: Uuid,
    from: Date,
    to: Date,
) -> sqlx::Result<Vec<(String, i64, Decimal, Decimal)>> {
    let rows = sqlx::query!(
        r#"SELECT status, count(*) AS "count!", COALESCE(sum(total), 0) AS "total!",
                  COALESCE(sum(cbg_tariff), 0) AS "cbg!"
           FROM claim.claim
           WHERE facility_id = $1 AND discharged_on BETWEEN $2 AND $3
           GROUP BY status"#,
        facility_id,
        from,
        to
    )
    .fetch_all(c)
    .await?;
    Ok(rows
        .into_iter()
        .map(|r| (r.status, r.count, r.total, r.cbg))
        .collect())
}
