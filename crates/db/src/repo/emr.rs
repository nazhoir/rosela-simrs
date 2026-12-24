// SPDX-License-Identifier: AGPL-3.0-or-later
//! Electronic medical record entries. Nothing is deleted; a correction is a
//! new entry and the old one points to it.

use rust_decimal::Decimal;
use sqlx::PgConnection;
use time::{Date, OffsetDateTime};
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct VitalSignRow {
    pub id: Uuid,
    pub facility_id: Uuid,
    pub visit_id: Uuid,
    pub patient_id: Uuid,
    pub systolic: Option<i16>,
    pub diastolic: Option<i16>,
    pub pulse: Option<i16>,
    pub respiratory_rate: Option<i16>,
    pub temperature: Option<Decimal>,
    pub oxygen_saturation: Option<i16>,
    pub weight: Option<Decimal>,
    pub height: Option<Decimal>,
    pub pain_score: Option<i16>,
    pub note: Option<String>,
    pub recorded_at: OffsetDateTime,
    pub recorded_by: Uuid,
    pub recorded_by_name: String,
}

/// Records vital signs; the visit's earlier entry, if any, is marked as
/// replaced by this one.
pub async fn insert_vitals(c: &mut PgConnection, v: &VitalSignRow) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO emr.vital_sign (id, facility_id, visit_id, patient_id, systolic, diastolic,
                pulse, respiratory_rate, temperature, oxygen_saturation, weight, height,
                pain_score, note, recorded_by)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15)",
        v.id,
        v.facility_id,
        v.visit_id,
        v.patient_id,
        v.systolic,
        v.diastolic,
        v.pulse,
        v.respiratory_rate,
        v.temperature,
        v.oxygen_saturation,
        v.weight,
        v.height,
        v.pain_score,
        v.note,
        v.recorded_by
    )
    .execute(&mut *c)
    .await?;
    sqlx::query!(
        "UPDATE emr.vital_sign SET replaced_by = $3
         WHERE facility_id = $1 AND visit_id = $2 AND id <> $3 AND replaced_by IS NULL",
        v.facility_id,
        v.visit_id,
        v.id
    )
    .execute(c)
    .await?;
    Ok(())
}

/// Every entry of a visit, newest first (corrected ones included).
pub async fn vitals_of_visit(
    c: &mut PgConnection,
    facility_id: Uuid,
    visit_id: Uuid,
) -> sqlx::Result<Vec<VitalSignRow>> {
    sqlx::query_as!(
        VitalSignRow,
        "SELECT s.id, s.facility_id, s.visit_id, s.patient_id, s.systolic, s.diastolic, s.pulse,
                s.respiratory_rate, s.temperature, s.oxygen_saturation, s.weight, s.height,
                s.pain_score, s.note, s.recorded_at, s.recorded_by,
                u.display_name AS recorded_by_name
         FROM emr.vital_sign s
         JOIN iam.user_account u ON u.id = s.recorded_by
         WHERE s.facility_id = $1 AND s.visit_id = $2
         ORDER BY s.recorded_at DESC",
        facility_id,
        visit_id
    )
    .fetch_all(c)
    .await
}

/// The current entry of every visit of a day.
pub async fn current_vitals_of_day(
    c: &mut PgConnection,
    facility_id: Uuid,
    day: Date,
) -> sqlx::Result<Vec<VitalSignRow>> {
    sqlx::query_as!(
        VitalSignRow,
        "SELECT s.id, s.facility_id, s.visit_id, s.patient_id, s.systolic, s.diastolic, s.pulse,
                s.respiratory_rate, s.temperature, s.oxygen_saturation, s.weight, s.height,
                s.pain_score, s.note, s.recorded_at, s.recorded_by,
                u.display_name AS recorded_by_name
         FROM emr.vital_sign s
         JOIN visit.visit v ON v.id = s.visit_id
         JOIN iam.user_account u ON u.id = s.recorded_by
         WHERE s.facility_id = $1 AND v.visit_date = $2 AND s.replaced_by IS NULL",
        facility_id,
        day
    )
    .fetch_all(c)
    .await
}
