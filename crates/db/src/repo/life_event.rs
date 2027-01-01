// SPDX-License-Identifier: AGPL-3.0-or-later
//! Births, deaths and immunisations.

use rust_decimal::Decimal;
use sqlx::PgConnection;
use time::{Date, OffsetDateTime};
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct BirthRow {
    pub id: Uuid,
    pub visit_id: Uuid,
    pub mother_id: Uuid,
    pub mother_mrn: String,
    pub mother_name: String,
    pub child_id: Option<Uuid>,
    pub child_mrn: Option<String>,
    pub child_name: Option<String>,
    pub outcome: String,
    pub born_at: OffsetDateTime,
    pub sex: String,
    pub delivery: String,
    pub gestation_weeks: Option<i16>,
    pub child_number: Option<i16>,
    pub birth_order: i16,
    pub weight_g: Option<i32>,
    pub length_cm: Option<Decimal>,
    pub head_cm: Option<Decimal>,
    pub apgar_1: Option<i16>,
    pub apgar_5: Option<i16>,
    pub apgar_10: Option<i16>,
    pub father_name: Option<String>,
    pub attendant_id: Option<Uuid>,
    pub attendant_name: Option<String>,
    pub complication: Option<String>,
    pub note: Option<String>,
    pub recorded_by_name: String,
    pub recorded_at: OffsetDateTime,
}

#[derive(Debug, Default)]
pub struct BirthFilter {
    pub id: Option<Uuid>,
    pub visit_id: Option<Uuid>,
    pub from: Option<Date>,
    pub to: Option<Date>,
}

pub async fn births(
    c: &mut PgConnection,
    facility_id: Uuid,
    f: &BirthFilter,
) -> sqlx::Result<Vec<BirthRow>> {
    sqlx::query_as!(
        BirthRow,
        r#"SELECT b.id, b.visit_id, v.patient_id AS mother_id, m.mrn AS mother_mrn,
                  m.full_name AS mother_name, b.child_id, k.mrn AS "child_mrn?",
                  k.full_name AS "child_name?", b.outcome, b.born_at, b.sex, b.delivery,
                  b.gestation_weeks, b.child_number, b.birth_order, b.weight_g, b.length_cm,
                  b.head_cm, b.apgar_1, b.apgar_5, b.apgar_10, b.father_name, b.attendant_id,
                  e.full_name AS "attendant_name?", b.complication, b.note,
                  u.display_name AS recorded_by_name, b.recorded_at
           FROM patient.birth b
           JOIN core.facility f ON f.id = b.facility_id
           JOIN visit.visit v ON v.id = b.visit_id
           JOIN patient.patient m ON m.id = v.patient_id
           JOIN iam.user_account u ON u.id = b.recorded_by
           LEFT JOIN patient.patient k ON k.id = b.child_id
           LEFT JOIN core.employee e ON e.id = b.attendant_id
           WHERE b.facility_id = $1 AND b.voided_at IS NULL AND ($2::uuid IS NULL OR b.id = $2)
             AND ($3::uuid IS NULL OR b.visit_id = $3)
             AND ($4::date IS NULL OR (b.born_at AT TIME ZONE f.time_zone)::date >= $4)
             AND ($5::date IS NULL OR (b.born_at AT TIME ZONE f.time_zone)::date <= $5)
           ORDER BY b.born_at DESC, b.birth_order DESC LIMIT 2000"#,
        facility_id,
        f.id,
        f.visit_id,
        f.from,
        f.to
    )
    .fetch_all(c)
    .await
}

#[derive(Debug, Clone)]
pub struct NewBirth<'a> {
    pub id: Uuid,
    pub visit_id: Uuid,
    pub child_id: Option<Uuid>,
    pub outcome: &'a str,
    pub born_at: OffsetDateTime,
    pub sex: &'a str,
    pub delivery: &'a str,
    pub gestation_weeks: Option<i16>,
    pub child_number: Option<i16>,
    pub birth_order: i16,
    pub weight_g: Option<i32>,
    pub length_cm: Option<Decimal>,
    pub head_cm: Option<Decimal>,
    pub apgar_1: Option<i16>,
    pub apgar_5: Option<i16>,
    pub apgar_10: Option<i16>,
    pub father_name: Option<&'a str>,
    pub attendant_id: Option<Uuid>,
    pub complication: Option<&'a str>,
    pub note: Option<&'a str>,
}

/// False when this child of the birth is recorded already.
pub async fn insert_birth(
    c: &mut PgConnection,
    facility_id: Uuid,
    b: &NewBirth<'_>,
    by: Uuid,
) -> sqlx::Result<bool> {
    let n = sqlx::query!(
        "INSERT INTO patient.birth (id, facility_id, visit_id, child_id, outcome, born_at, sex,
                delivery, gestation_weeks, child_number, birth_order, weight_g, length_cm, head_cm,
                apgar_1, apgar_5, apgar_10, father_name, attendant_id, complication, note,
                recorded_by)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16, $17, $18,
                 $19, $20, $21, $22)
         ON CONFLICT (visit_id, birth_order) WHERE voided_at IS NULL DO NOTHING",
        b.id,
        facility_id,
        b.visit_id,
        b.child_id,
        b.outcome,
        b.born_at,
        b.sex,
        b.delivery,
        b.gestation_weeks,
        b.child_number,
        b.birth_order,
        b.weight_g,
        b.length_cm,
        b.head_cm,
        b.apgar_1,
        b.apgar_5,
        b.apgar_10,
        b.father_name,
        b.attendant_id,
        b.complication,
        b.note,
        by
    )
    .execute(c)
    .await?
    .rows_affected();
    Ok(n == 1)
}

/// Takes back a birth. The child's record stays, because it may be in use.
pub async fn void_birth(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Uuid,
    reason: &str,
    by: Uuid,
) -> sqlx::Result<bool> {
    let n = sqlx::query!(
        "UPDATE patient.birth SET voided_at = now(), voided_by = $4, void_reason = $3
         WHERE facility_id = $1 AND id = $2 AND voided_at IS NULL",
        facility_id,
        id,
        reason,
        by
    )
    .execute(c)
    .await?
    .rows_affected();
    Ok(n == 1)
}

// ----- deaths ---------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct DeathRow {
    pub patient_id: Uuid,
    pub mrn: String,
    pub patient_name: String,
    pub sex: String,
    pub birth_date: Date,
    pub visit_id: Option<Uuid>,
    pub unit_name: Option<String>,
    pub died_at: OffsetDateTime,
    pub place: String,
    pub immediate_cause: Option<String>,
    pub antecedent_cause: Option<String>,
    pub underlying_cause: Option<String>,
    pub underlying_code: Option<String>,
    pub other_conditions: Option<String>,
    pub note: Option<String>,
    pub recorded_by_name: String,
    pub recorded_at: OffsetDateTime,
}

pub async fn deaths(
    c: &mut PgConnection,
    facility_id: Uuid,
    patient_id: Option<Uuid>,
    from: Option<Date>,
    to: Option<Date>,
) -> sqlx::Result<Vec<DeathRow>> {
    sqlx::query_as!(
        DeathRow,
        r#"SELECT d.patient_id, p.mrn, p.full_name AS patient_name, p.sex, p.birth_date, d.visit_id,
                  un.name AS "unit_name?", d.died_at, d.place, d.immediate_cause,
                  d.antecedent_cause, d.underlying_cause, d.underlying_code, d.other_conditions,
                  d.note, u.display_name AS recorded_by_name, d.recorded_at
           FROM patient.death d
           JOIN core.facility f ON f.id = d.facility_id
           JOIN patient.patient p ON p.id = d.patient_id
           JOIN iam.user_account u ON u.id = d.updated_by
           LEFT JOIN visit.visit v ON v.id = d.visit_id
           LEFT JOIN core.unit un ON un.id = v.unit_id
           WHERE d.facility_id = $1 AND ($2::uuid IS NULL OR d.patient_id = $2)
             AND ($3::date IS NULL OR (d.died_at AT TIME ZONE f.time_zone)::date >= $3)
             AND ($4::date IS NULL OR (d.died_at AT TIME ZONE f.time_zone)::date <= $4)
           ORDER BY d.died_at DESC LIMIT 2000"#,
        facility_id,
        patient_id,
        from,
        to
    )
    .fetch_all(c)
    .await
}

#[derive(Debug, Clone)]
pub struct NewDeath<'a> {
    pub patient_id: Uuid,
    pub visit_id: Option<Uuid>,
    pub died_at: OffsetDateTime,
    pub place: &'a str,
    pub immediate_cause: Option<&'a str>,
    pub antecedent_cause: Option<&'a str>,
    pub underlying_cause: Option<&'a str>,
    pub underlying_code: Option<&'a str>,
    pub other_conditions: Option<&'a str>,
    pub note: Option<&'a str>,
}

/// Records a death, or completes what is recorded.
pub async fn save_death(
    c: &mut PgConnection,
    facility_id: Uuid,
    d: &NewDeath<'_>,
    by: Uuid,
) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO patient.death (patient_id, facility_id, visit_id, died_at, place,
                immediate_cause, antecedent_cause, underlying_cause, underlying_code,
                other_conditions, note, recorded_by, updated_by)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $12)
         ON CONFLICT (patient_id) DO UPDATE SET
             visit_id = coalesce(patient.death.visit_id, $3), died_at = $4, place = $5,
             immediate_cause = $6, antecedent_cause = $7, underlying_cause = $8,
             underlying_code = $9, other_conditions = $10, note = $11, updated_by = $12,
             updated_at = now()",
        d.patient_id,
        facility_id,
        d.visit_id,
        d.died_at,
        d.place,
        d.immediate_cause,
        d.antecedent_cause,
        d.underlying_cause,
        d.underlying_code,
        d.other_conditions,
        d.note,
        by
    )
    .execute(c)
    .await?;
    Ok(())
}

/// Records a death that a visit ended with; keeps what is there already.
pub async fn died_in_visit(
    c: &mut PgConnection,
    facility_id: Uuid,
    visit_id: Uuid,
    died_at: OffsetDateTime,
    place: &str,
    by: Uuid,
) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO patient.death (patient_id, facility_id, visit_id, died_at, place, recorded_by,
                updated_by)
         SELECT v.patient_id, v.facility_id, v.id, $3, $4, $5, $5
         FROM visit.visit v WHERE v.facility_id = $1 AND v.id = $2
         ON CONFLICT (patient_id) DO NOTHING",
        facility_id,
        visit_id,
        died_at,
        place,
        by
    )
    .execute(c)
    .await?;
    Ok(())
}

/// When the patient died, if they did.
pub async fn died_at(
    c: &mut PgConnection,
    facility_id: Uuid,
    patient_id: Uuid,
) -> sqlx::Result<Option<OffsetDateTime>> {
    sqlx::query_scalar!(
        "SELECT died_at FROM patient.death WHERE facility_id = $1 AND patient_id = $2",
        facility_id,
        patient_id
    )
    .fetch_optional(c)
    .await
}

/// Takes back a death recorded for the wrong patient. The audit trail keeps
/// that it was there.
pub async fn delete_death(
    c: &mut PgConnection,
    facility_id: Uuid,
    patient_id: Uuid,
) -> sqlx::Result<bool> {
    let n = sqlx::query!(
        "DELETE FROM patient.death WHERE facility_id = $1 AND patient_id = $2",
        facility_id,
        patient_id
    )
    .execute(c)
    .await?
    .rows_affected();
    Ok(n == 1)
}

// ----- immunisations ----------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct ImmunizationRow {
    pub id: Uuid,
    pub vaccine: String,
    pub given_on: Date,
    pub dose_number: Option<i16>,
    pub batch_no: Option<String>,
    pub site: Option<String>,
    pub elsewhere: bool,
    pub given_by: Option<String>,
    pub reaction: Option<String>,
    pub expires_on: Option<Date>,
    pub programme: Option<String>,
    pub recorded_by_name: String,
    pub recorded_at: OffsetDateTime,
}

pub async fn immunizations(
    c: &mut PgConnection,
    facility_id: Uuid,
    patient_id: Uuid,
) -> sqlx::Result<Vec<ImmunizationRow>> {
    sqlx::query_as!(
        ImmunizationRow,
        "SELECT i.id, i.vaccine, i.given_on, i.dose_number, i.batch_no, i.site, i.elsewhere,
                i.given_by, i.reaction, i.expires_on, i.programme,
                u.display_name AS recorded_by_name, i.recorded_at
         FROM emr.immunization i JOIN iam.user_account u ON u.id = i.recorded_by
         WHERE i.facility_id = $1 AND i.patient_id = $2 AND i.removed_at IS NULL
         ORDER BY i.given_on, i.recorded_at",
        facility_id,
        patient_id
    )
    .fetch_all(c)
    .await
}

#[derive(Debug, Clone)]
pub struct NewImmunization<'a> {
    pub id: Uuid,
    pub patient_id: Uuid,
    pub vaccine: &'a str,
    pub given_on: Date,
    pub dose_number: Option<i16>,
    pub batch_no: Option<&'a str>,
    pub site: Option<&'a str>,
    pub elsewhere: bool,
    pub given_by: Option<&'a str>,
    pub reaction: Option<&'a str>,
    pub expires_on: Option<Date>,
    pub programme: Option<&'a str>,
}

pub async fn insert_immunization(
    c: &mut PgConnection,
    facility_id: Uuid,
    i: &NewImmunization<'_>,
    by: Uuid,
) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO emr.immunization (id, facility_id, patient_id, vaccine, given_on, dose_number,
                batch_no, site, elsewhere, given_by, reaction, recorded_by, expires_on, programme)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14)",
        i.id,
        facility_id,
        i.patient_id,
        i.vaccine,
        i.given_on,
        i.dose_number,
        i.batch_no,
        i.site,
        i.elsewhere,
        i.given_by,
        i.reaction,
        by,
        i.expires_on,
        i.programme
    )
    .execute(c)
    .await?;
    Ok(())
}

pub async fn remove_immunization(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Uuid,
    reason: &str,
    by: Uuid,
) -> sqlx::Result<bool> {
    let n = sqlx::query!(
        "UPDATE emr.immunization SET removed_at = now(), removed_by = $4, removed_reason = $3
         WHERE facility_id = $1 AND id = $2 AND removed_at IS NULL",
        facility_id,
        id,
        reason,
        by
    )
    .execute(c)
    .await?
    .rows_affected();
    Ok(n == 1)
}

/// The names of vaccines used here so far.
pub async fn vaccines(c: &mut PgConnection, facility_id: Uuid) -> sqlx::Result<Vec<String>> {
    sqlx::query_scalar!(
        "SELECT DISTINCT vaccine FROM emr.immunization
         WHERE facility_id = $1 AND removed_at IS NULL ORDER BY 1 LIMIT 500",
        facility_id
    )
    .fetch_all(c)
    .await
}

/// True when a visit of the patient here ended in death.
pub async fn ended_in_death(
    c: &mut PgConnection,
    facility_id: Uuid,
    patient_id: Uuid,
) -> sqlx::Result<bool> {
    sqlx::query_scalar!(
        r#"SELECT EXISTS (SELECT 1 FROM inpatient.admission
                          WHERE facility_id = $1 AND patient_id = $2 AND discharge_kind = 'died')
               OR EXISTS (SELECT 1 FROM emergency.arrival er JOIN visit.visit v ON v.id = er.visit_id
                          WHERE er.facility_id = $1 AND v.patient_id = $2
                            AND er.disposition IN ('died', 'dead_on_arrival')) AS "x!""#,
        facility_id,
        patient_id
    )
    .fetch_one(c)
    .await
}
