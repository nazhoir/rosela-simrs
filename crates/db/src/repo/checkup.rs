// SPDX-License-Identifier: AGPL-3.0-or-later
//! Check-ups that a company books for its people.

use sqlx::PgConnection;
use time::{Date, OffsetDateTime};
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct CheckupRow {
    pub id: Uuid,
    pub number: String,
    pub guarantor_id: Uuid,
    pub guarantor_name: String,
    pub unit_id: Uuid,
    pub unit_name: String,
    pub day: Date,
    pub note: Option<String>,
    pub created_by_name: String,
    pub people: i64,
    pub arrived: i64,
    pub ready: i64,
}

pub async fn checkups(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Option<Uuid>,
    guarantor_id: Option<Uuid>,
    period: Option<(Date, Date)>,
) -> sqlx::Result<Vec<CheckupRow>> {
    sqlx::query_as!(
        CheckupRow,
        r#"SELECT k.id, k.number, k.guarantor_id, g.name AS guarantor_name, k.unit_id,
                  n.name AS unit_name, k.day, k.note, u.display_name AS created_by_name,
                  count(a.id) AS "people!",
                  count(a.id) FILTER (WHERE a.status = 'arrived') AS "arrived!",
                  count(a.results_at) AS "ready!"
           FROM visit.checkup k
           JOIN billing.guarantor g ON g.id = k.guarantor_id
           JOIN core.unit n ON n.id = k.unit_id
           JOIN iam.user_account u ON u.id = k.created_by
           LEFT JOIN visit.appointment a ON a.checkup_id = k.id AND a.status <> 'cancelled'
           WHERE k.facility_id = $1 AND ($2::uuid IS NULL OR k.id = $2)
             AND ($3::uuid IS NULL OR k.guarantor_id = $3)
             AND ($4::date IS NULL OR k.day BETWEEN $4 AND $5)
           GROUP BY k.id, g.name, n.name, u.display_name
           ORDER BY k.day DESC, k.number DESC LIMIT 500"#,
        facility_id,
        id,
        guarantor_id,
        period.map(|p| p.0),
        period.map(|p| p.1)
    )
    .fetch_all(c)
    .await
}

#[derive(Debug, Clone)]
pub struct NewCheckup<'a> {
    pub id: Uuid,
    pub number: &'a str,
    pub guarantor_id: Uuid,
    pub unit_id: Uuid,
    pub day: Date,
    pub note: Option<&'a str>,
}

pub async fn insert_checkup(
    c: &mut PgConnection,
    facility_id: Uuid,
    k: &NewCheckup<'_>,
    by: Uuid,
) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO visit.checkup (id, facility_id, number, guarantor_id, unit_id, day, note,
                                    created_by)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
        k.id,
        facility_id,
        k.number,
        k.guarantor_id,
        k.unit_id,
        k.day,
        k.note,
        by
    )
    .execute(c)
    .await?;
    Ok(())
}

#[derive(Debug, Clone)]
pub struct PersonRow {
    pub id: Uuid,
    pub patient_id: Option<Uuid>,
    pub mrn: Option<String>,
    pub full_name: String,
    pub phone: Option<String>,
    pub employee_no: Option<String>,
    pub status: String,
    pub visit_id: Option<Uuid>,
    pub results_at: Option<OffsetDateTime>,
}

pub async fn people(
    c: &mut PgConnection,
    facility_id: Uuid,
    checkup_id: Uuid,
) -> sqlx::Result<Vec<PersonRow>> {
    sqlx::query_as!(
        PersonRow,
        r#"SELECT a.id, a.patient_id, p.mrn AS "mrn?",
                  coalesce(p.full_name, a.full_name) AS "full_name!",
                  coalesce(a.phone, p.phone) AS phone, a.employee_no, a.status, a.visit_id,
                  a.results_at
           FROM visit.appointment a
           LEFT JOIN patient.patient p ON p.id = a.patient_id
           WHERE a.facility_id = $1 AND a.checkup_id = $2
           ORDER BY a.status = 'cancelled', 4"#,
        facility_id,
        checkup_id
    )
    .fetch_all(c)
    .await
}

/// Puts an appointment that was just made in a check-up.
pub async fn join(
    c: &mut PgConnection,
    facility_id: Uuid,
    appointment_id: Uuid,
    checkup_id: Uuid,
    employee_no: Option<&str>,
) -> sqlx::Result<()> {
    sqlx::query!(
        "UPDATE visit.appointment SET checkup_id = $3, employee_no = $4
         WHERE facility_id = $1 AND id = $2",
        facility_id,
        appointment_id,
        checkup_id,
        employee_no
    )
    .execute(c)
    .await?;
    Ok(())
}

/// The results of a person are ready, or not after all. False when the
/// person did not come.
pub async fn set_ready(
    c: &mut PgConnection,
    facility_id: Uuid,
    checkup_id: Uuid,
    appointment_id: Uuid,
    ready: bool,
    by: Uuid,
) -> sqlx::Result<bool> {
    let done = sqlx::query!(
        "UPDATE visit.appointment
         SET results_at = CASE WHEN $4 THEN coalesce(results_at, now()) END,
             results_by = CASE WHEN $4 THEN coalesce(results_by, $5) END
         WHERE facility_id = $1 AND checkup_id = $2 AND id = $3 AND status = 'arrived'",
        facility_id,
        checkup_id,
        appointment_id,
        ready,
        by
    )
    .execute(c)
    .await?;
    Ok(done.rows_affected() == 1)
}
