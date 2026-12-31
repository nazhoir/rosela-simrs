// SPDX-License-Identifier: AGPL-3.0-or-later
//! Mandiri Inhealth: the connection, codes and guarantee letters.

use rust_decimal::Decimal;
use sqlx::PgConnection;
use time::{Date, OffsetDateTime};
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct SettingRow {
    pub enabled: bool,
    pub base_url: String,
    pub provider_code: String,
    /// Encrypted.
    pub token: Vec<u8>,
}

pub async fn setting(c: &mut PgConnection, facility_id: Uuid) -> sqlx::Result<Option<SettingRow>> {
    sqlx::query_as!(
        SettingRow,
        "SELECT enabled, base_url, provider_code, token
         FROM integration.inhealth_setting WHERE facility_id = $1",
        facility_id
    )
    .fetch_optional(c)
    .await
}

pub async fn save_setting(
    c: &mut PgConnection,
    facility_id: Uuid,
    s: &SettingRow,
    by: Uuid,
) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO integration.inhealth_setting
                (facility_id, enabled, base_url, provider_code, token, updated_by)
         VALUES ($1, $2, $3, $4, $5, $6)
         ON CONFLICT (facility_id) DO UPDATE SET enabled = $2, base_url = $3, provider_code = $4,
                token = $5, updated_by = $6, updated_at = now()",
        facility_id,
        s.enabled,
        s.base_url,
        s.provider_code,
        s.token,
        by
    )
    .execute(c)
    .await?;
    Ok(())
}

#[derive(Debug, Clone)]
pub struct CodeRow {
    pub id: Uuid,
    pub name: String,
    pub code: Option<String>,
    pub code_name: Option<String>,
    pub price: Option<Decimal>,
    pub own_price: Option<Decimal>,
}

/// What of a kind the facility has, with its code; what has none comes
/// first.
pub async fn codes(
    c: &mut PgConnection,
    facility_id: Uuid,
    kind: &str,
    q: &str,
    limit: i64,
) -> sqlx::Result<Vec<CodeRow>> {
    sqlx::query_as!(
        CodeRow,
        r#"SELECT x.id AS "id!", x.name AS "name!", m.code AS "code?", m.name AS "code_name?",
                  m.price AS "price?", x.amount AS own_price
         FROM (
             SELECT 'doctor' AS kind, e.id, e.full_name AS name, NULL::numeric AS amount
             FROM core.employee e
             WHERE e.facility_id = $1 AND e.is_active
               AND e.practitioner_kind IN ('doctor', 'specialist', 'dentist')
             UNION ALL
             SELECT 'polyclinic', u.id, u.name, NULL FROM core.unit u
             WHERE u.facility_id = $1 AND u.is_active AND u.kind IN ('outpatient', 'emergency')
             UNION ALL
             SELECT 'tariff', t.id, t.name, t.amount FROM core.tariff t
             WHERE t.facility_id = $1 AND t.is_active
         ) x
         LEFT JOIN integration.inhealth_code m
             ON m.facility_id = $1 AND m.kind = x.kind AND m.local_id = x.id
         WHERE x.kind = $2 AND ($3 = '' OR x.name ILIKE '%' || $3 || '%' OR m.code = $3)
         ORDER BY (m.code IS NOT NULL), x.name
         LIMIT $4"#,
        facility_id,
        kind,
        q,
        limit
    )
    .fetch_all(c)
    .await
}

/// Gives something its code; false when the facility has no such thing.
pub async fn set_code(
    c: &mut PgConnection,
    facility_id: Uuid,
    kind: &str,
    local_id: Uuid,
    code: Option<(&str, Option<&str>, Option<Decimal>)>,
    by: Uuid,
) -> sqlx::Result<bool> {
    let known = sqlx::query_scalar!(
        r#"SELECT (CASE $2
             WHEN 'doctor' THEN EXISTS (SELECT 1 FROM core.employee
                                        WHERE facility_id = $1 AND id = $3)
             WHEN 'polyclinic' THEN EXISTS (SELECT 1 FROM core.unit
                                            WHERE facility_id = $1 AND id = $3)
             ELSE EXISTS (SELECT 1 FROM core.tariff WHERE facility_id = $1 AND id = $3)
         END) AS "known!""#,
        facility_id,
        kind,
        local_id
    )
    .fetch_one(&mut *c)
    .await?;
    if !known {
        return Ok(false);
    }
    match code {
        Some((code, name, price)) => {
            sqlx::query!(
                "INSERT INTO integration.inhealth_code
                        (facility_id, kind, local_id, code, name, price, updated_by)
                 VALUES ($1, $2, $3, $4, $5, $6, $7)
                 ON CONFLICT (facility_id, kind, local_id) DO UPDATE SET code = $4, name = $5,
                        price = $6, updated_by = $7, updated_at = now()",
                facility_id,
                kind,
                local_id,
                code,
                name,
                price,
                by
            )
            .execute(c)
            .await?;
        }
        None => {
            sqlx::query!(
                "DELETE FROM integration.inhealth_code
                 WHERE facility_id = $1 AND kind = $2 AND local_id = $3",
                facility_id,
                kind,
                local_id
            )
            .execute(c)
            .await?;
        }
    }
    Ok(true)
}

#[derive(Debug, Clone)]
pub struct TariffCode {
    pub tariff_id: Uuid,
    pub code: String,
    pub name: Option<String>,
    pub price: Option<Decimal>,
}

pub async fn tariff_codes(
    c: &mut PgConnection,
    facility_id: Uuid,
    tariffs: &[Uuid],
) -> sqlx::Result<Vec<TariffCode>> {
    sqlx::query_as!(
        TariffCode,
        "SELECT local_id AS tariff_id, code, name, price FROM integration.inhealth_code
         WHERE facility_id = $1 AND kind = 'tariff' AND local_id = ANY($2)",
        facility_id,
        tariffs
    )
    .fetch_all(c)
    .await
}

/// What of a visit a letter needs.
#[derive(Debug, Clone)]
pub struct VisitFacts {
    pub mrn: String,
    pub inpatient: bool,
    pub polyclinic_code: Option<String>,
    pub diagnosis_code: Option<String>,
}

pub async fn visit_facts(
    c: &mut PgConnection,
    facility_id: Uuid,
    visit_id: Uuid,
) -> sqlx::Result<Option<VisitFacts>> {
    sqlx::query_as!(
        VisitFacts,
        r#"SELECT p.mrn,
                  EXISTS (SELECT 1 FROM inpatient.admission a WHERE a.visit_id = v.id)
                      AS "inpatient!",
                  (SELECT m.code FROM integration.inhealth_code m
                   WHERE m.facility_id = $1 AND m.kind = 'polyclinic' AND m.local_id = v.unit_id)
                      AS polyclinic_code,
                  (SELECT d.code FROM emr.diagnosis d
                   WHERE d.visit_id = v.id AND d.removed_at IS NULL
                   ORDER BY (d.kind <> 'primary'), d.recorded_at LIMIT 1) AS diagnosis_code
           FROM visit.visit v JOIN patient.patient p ON p.id = v.patient_id
           WHERE v.facility_id = $1 AND v.id = $2"#,
        facility_id,
        visit_id
    )
    .fetch_optional(c)
    .await
}

#[derive(Debug, Clone)]
pub struct LetterRow {
    pub id: Uuid,
    pub visit_id: Uuid,
    pub number: String,
    pub care: String,
    pub card_number: String,
    pub member_name: String,
    pub mrn: String,
    pub patient_name: String,
    pub unit_name: String,
    pub served_on: Date,
    pub polyclinic_code: String,
    pub referral_number: Option<String>,
    pub referral_provider: Option<String>,
    pub referred_on: Option<Date>,
    pub diagnosis_code: String,
    pub second_diagnosis: Option<String>,
    pub class_code: String,
    pub room_service_code: Option<String>,
    pub accident: String,
    pub note: Option<String>,
    pub plan: Option<String>,
    pub company: Option<String>,
    pub created_by_name: String,
    pub created_at: OffsetDateTime,
}

#[derive(Debug, Default)]
pub struct LetterFilter {
    pub id: Option<Uuid>,
    pub visit_id: Option<Uuid>,
    pub from: Option<Date>,
    pub to: Option<Date>,
}

/// Letters that were not deleted.
pub async fn letters(
    c: &mut PgConnection,
    facility_id: Uuid,
    f: &LetterFilter,
) -> sqlx::Result<Vec<LetterRow>> {
    sqlx::query_as!(
        LetterRow,
        "SELECT l.id, l.visit_id, l.number, l.care, l.card_number, l.member_name, p.mrn,
                p.full_name AS patient_name, u.name AS unit_name, l.served_on, l.polyclinic_code,
                l.referral_number, l.referral_provider, l.referred_on, l.diagnosis_code,
                l.second_diagnosis, l.class_code, l.room_service_code, l.accident, l.note, l.plan,
                l.company, by.display_name AS created_by_name, l.created_at
         FROM integration.inhealth_letter l
         JOIN visit.visit v ON v.id = l.visit_id
         JOIN core.unit u ON u.id = v.unit_id
         JOIN patient.patient p ON p.id = v.patient_id
         JOIN iam.user_account by ON by.id = l.created_by
         WHERE l.facility_id = $1 AND l.deleted_at IS NULL
           AND ($2::uuid IS NULL OR l.id = $2) AND ($3::uuid IS NULL OR l.visit_id = $3)
           AND ($4::date IS NULL OR l.served_on >= $4) AND ($5::date IS NULL OR l.served_on <= $5)
         ORDER BY l.served_on DESC, l.created_at DESC LIMIT 2000",
        facility_id,
        f.id,
        f.visit_id,
        f.from,
        f.to
    )
    .fetch_all(c)
    .await
}

/// What a letter says, new or changed.
#[derive(Debug, Clone)]
pub struct LetterData {
    pub care: String,
    pub card_number: String,
    pub member_name: String,
    pub served_on: Date,
    pub polyclinic_code: String,
    pub referral_number: Option<String>,
    pub referral_provider: Option<String>,
    pub referred_on: Option<Date>,
    pub diagnosis_code: String,
    pub second_diagnosis: Option<String>,
    pub class_code: String,
    pub room_service_code: Option<String>,
    pub accident: String,
    pub note: Option<String>,
    pub plan: Option<String>,
    pub company: Option<String>,
}

pub async fn insert_letter(
    c: &mut PgConnection,
    facility_id: Uuid,
    (id, visit_id): (Uuid, Uuid),
    number: &str,
    d: &LetterData,
    by: Uuid,
) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO integration.inhealth_letter (id, facility_id, visit_id, number, care,
                card_number, member_name, served_on, polyclinic_code, referral_number,
                referral_provider, referred_on, diagnosis_code, second_diagnosis, class_code,
                room_service_code, accident, note, plan, company, created_by)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16, $17, $18,
                 $19, $20, $21)",
        id,
        facility_id,
        visit_id,
        number,
        d.care,
        d.card_number,
        d.member_name,
        d.served_on,
        d.polyclinic_code,
        d.referral_number,
        d.referral_provider,
        d.referred_on,
        d.diagnosis_code,
        d.second_diagnosis,
        d.class_code,
        d.room_service_code,
        d.accident,
        d.note,
        d.plan,
        d.company,
        by
    )
    .execute(c)
    .await?;
    Ok(())
}

/// Keeps what Inhealth changes in a letter; the rest stays.
pub async fn change_letter(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Uuid,
    d: &LetterData,
) -> sqlx::Result<()> {
    sqlx::query!(
        "UPDATE integration.inhealth_letter SET polyclinic_code = $3, referral_number = $4,
                referral_provider = $5, referred_on = $6, diagnosis_code = $7,
                second_diagnosis = $8, accident = $9, note = $10
         WHERE facility_id = $1 AND id = $2 AND deleted_at IS NULL",
        facility_id,
        id,
        d.polyclinic_code,
        d.referral_number,
        d.referral_provider,
        d.referred_on,
        d.diagnosis_code,
        d.second_diagnosis,
        d.accident,
        d.note
    )
    .execute(c)
    .await?;
    Ok(())
}

pub async fn delete_letter(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Uuid,
    reason: &str,
    by: Uuid,
) -> sqlx::Result<()> {
    sqlx::query!(
        "UPDATE integration.inhealth_letter
         SET deleted_at = now(), deleted_by = $4, delete_reason = $3
         WHERE facility_id = $1 AND id = $2 AND deleted_at IS NULL",
        facility_id,
        id,
        reason,
        by
    )
    .execute(c)
    .await?;
    Ok(())
}
