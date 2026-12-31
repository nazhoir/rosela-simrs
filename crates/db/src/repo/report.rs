// SPDX-License-Identifier: AGPL-3.0-or-later
//! Records read for the hospital reports: bed stays and admissions of a
//! period, beds per ward, diagnoses for morbidity and outpatient visits by
//! new and returning patients.

use sqlx::PgConnection;
use time::Date;
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct WardRow {
    pub unit_id: Uuid,
    pub name: String,
    pub beds: i64,
}

/// The wards of a facility with their beds in use.
pub async fn wards(c: &mut PgConnection, facility_id: Uuid) -> sqlx::Result<Vec<WardRow>> {
    sqlx::query_as!(
        WardRow,
        r#"SELECT u.id AS unit_id, u.name,
                  count(b.id) FILTER (WHERE b.is_active AND r.is_active) AS "beds!"
           FROM core.unit u
           LEFT JOIN inpatient.room r ON r.unit_id = u.id
           LEFT JOIN inpatient.bed b ON b.room_id = r.id
           WHERE u.facility_id = $1 AND u.kind = 'inpatient'
           GROUP BY u.id, u.name
           ORDER BY u.name"#,
        facility_id
    )
    .fetch_all(c)
    .await
}

#[derive(Debug, Clone)]
pub struct BedRow {
    pub unit_id: Uuid,
    pub unit_name: String,
    pub care_class: String,
    pub beds: i64,
    pub occupied: i64,
    pub out_of_use: i64,
}

/// The beds of each ward and care class as they are now.
pub async fn beds(c: &mut PgConnection, facility_id: Uuid) -> sqlx::Result<Vec<BedRow>> {
    sqlx::query_as!(
        BedRow,
        r#"SELECT u.id AS unit_id, u.name AS unit_name, r.care_class, count(*) AS "beds!",
                  count(*) FILTER (WHERE b.status = 'occupied') AS "occupied!",
                  count(*) FILTER (WHERE b.status = 'maintenance') AS "out_of_use!"
           FROM inpatient.bed b
           JOIN inpatient.room r ON r.id = b.room_id
           JOIN core.unit u ON u.id = r.unit_id
           WHERE b.facility_id = $1 AND b.is_active AND r.is_active
           GROUP BY u.id, u.name, r.care_class
           ORDER BY u.name, r.care_class"#,
        facility_id
    )
    .fetch_all(c)
    .await
}

#[derive(Debug, Clone)]
pub struct StayRow {
    pub visit_id: Uuid,
    pub unit_id: Uuid,
    pub start_day: Date,
    pub end_day: Option<Date>,
}

/// Every bed stay of the admissions that overlap the period, by admission
/// and start, in the facility's days.
pub async fn stays(
    c: &mut PgConnection,
    facility_id: Uuid,
    from: Date,
    to: Date,
) -> sqlx::Result<Vec<StayRow>> {
    sqlx::query_as!(
        StayRow,
        r#"SELECT s.visit_id, r.unit_id,
                  (s.started_at AT TIME ZONE f.time_zone)::date AS "start_day!",
                  (s.ended_at AT TIME ZONE f.time_zone)::date AS "end_day?"
           FROM inpatient.bed_stay s
           JOIN inpatient.admission a ON a.visit_id = s.visit_id
           JOIN inpatient.bed b ON b.id = s.bed_id
           JOIN inpatient.room r ON r.id = b.room_id
           JOIN core.facility f ON f.id = a.facility_id
           WHERE a.facility_id = $1
             AND (a.admitted_at AT TIME ZONE f.time_zone)::date <= $3
             AND (a.discharged_at IS NULL OR (a.discharged_at AT TIME ZONE f.time_zone)::date >= $2)
           ORDER BY s.visit_id, s.started_at"#,
        facility_id,
        from,
        to
    )
    .fetch_all(c)
    .await
}

#[derive(Debug, Clone)]
pub struct AdmissionRow {
    pub visit_id: Uuid,
    pub admitted_day: Date,
    pub discharged_day: Option<Date>,
    pub died: bool,
    pub died_after_48h: bool,
}

pub async fn admissions(
    c: &mut PgConnection,
    facility_id: Uuid,
    from: Date,
    to: Date,
) -> sqlx::Result<Vec<AdmissionRow>> {
    sqlx::query_as!(
        AdmissionRow,
        r#"SELECT a.visit_id,
                  (a.admitted_at AT TIME ZONE f.time_zone)::date AS "admitted_day!",
                  (a.discharged_at AT TIME ZONE f.time_zone)::date AS "discharged_day?",
                  (a.discharge_kind = 'died') IS TRUE AS "died!",
                  (a.discharge_kind = 'died'
                   AND COALESCE(a.time_of_death, a.discharged_at) - a.admitted_at
                       >= interval '48 hours') IS TRUE AS "died_after_48h!"
           FROM inpatient.admission a
           JOIN core.facility f ON f.id = a.facility_id
           WHERE a.facility_id = $1
             AND (a.admitted_at AT TIME ZONE f.time_zone)::date <= $3
             AND (a.discharged_at IS NULL OR (a.discharged_at AT TIME ZONE f.time_zone)::date >= $2)"#,
        facility_id,
        from,
        to
    )
    .fetch_all(c)
    .await
}

#[derive(Debug, Clone)]
pub struct DiagnosisRow {
    pub code: String,
    pub display: String,
    pub sex: String,
    pub birth_date: Date,
    pub day: Date,
    pub died: bool,
}

/// The primary diagnoses of the inpatients discharged in the period.
pub async fn inpatient_diagnoses(
    c: &mut PgConnection,
    facility_id: Uuid,
    from: Date,
    to: Date,
) -> sqlx::Result<Vec<DiagnosisRow>> {
    sqlx::query_as!(
        DiagnosisRow,
        r#"SELECT d.code, d.display, p.sex, p.birth_date,
                  (a.discharged_at AT TIME ZONE f.time_zone)::date AS "day!",
                  (a.discharge_kind = 'died') IS TRUE AS "died!"
           FROM inpatient.admission a
           JOIN core.facility f ON f.id = a.facility_id
           JOIN patient.patient p ON p.id = a.patient_id
           JOIN emr.diagnosis d ON d.visit_id = a.visit_id
                AND d.kind = 'primary' AND d.removed_at IS NULL
           WHERE a.facility_id = $1 AND a.discharged_at IS NOT NULL
             AND (a.discharged_at AT TIME ZONE f.time_zone)::date BETWEEN $2 AND $3"#,
        facility_id,
        from,
        to
    )
    .fetch_all(c)
    .await
}

/// The diagnoses of new cases in outpatient and emergency visits of the
/// period, primary and secondary.
pub async fn outpatient_diagnoses(
    c: &mut PgConnection,
    facility_id: Uuid,
    from: Date,
    to: Date,
) -> sqlx::Result<Vec<DiagnosisRow>> {
    sqlx::query_as!(
        DiagnosisRow,
        r#"SELECT d.code, d.display, p.sex, p.birth_date, v.visit_date AS day,
                  false AS "died!"
           FROM visit.visit v
           JOIN patient.patient p ON p.id = v.patient_id
           JOIN emr.diagnosis d ON d.visit_id = v.id
                AND d.case_status = 'new' AND d.removed_at IS NULL
           WHERE v.facility_id = $1 AND v.visit_date BETWEEN $2 AND $3
             AND v.status <> 'cancelled'
             AND NOT EXISTS (SELECT 1 FROM inpatient.admission a WHERE a.visit_id = v.id)"#,
        facility_id,
        from,
        to
    )
    .fetch_all(c)
    .await
}

#[derive(Debug, Clone)]
pub struct UnitVisitsRow {
    pub unit_id: Uuid,
    pub name: String,
    pub kind: String,
    pub new_patients: i64,
    pub returning: i64,
}

/// Outpatient and emergency visits of the period per unit, split by
/// whether it was the patient's first visit to the facility.
pub async fn unit_visits(
    c: &mut PgConnection,
    facility_id: Uuid,
    from: Date,
    to: Date,
) -> sqlx::Result<Vec<UnitVisitsRow>> {
    sqlx::query_as!(
        UnitVisitsRow,
        r#"SELECT u.id AS unit_id, u.name, u.kind,
                  count(*) FILTER (WHERE NOT EXISTS (
                      SELECT 1 FROM visit.visit e
                      WHERE e.patient_id = v.patient_id AND e.facility_id = v.facility_id
                        AND e.status <> 'cancelled'
                        AND (e.registered_at, e.id) < (v.registered_at, v.id))) AS "new_patients!",
                  count(*) FILTER (WHERE EXISTS (
                      SELECT 1 FROM visit.visit e
                      WHERE e.patient_id = v.patient_id AND e.facility_id = v.facility_id
                        AND e.status <> 'cancelled'
                        AND (e.registered_at, e.id) < (v.registered_at, v.id))) AS "returning!"
           FROM visit.visit v
           JOIN core.unit u ON u.id = v.unit_id
           WHERE v.facility_id = $1 AND v.visit_date BETWEEN $2 AND $3
             AND v.status <> 'cancelled' AND u.kind IN ('outpatient', 'emergency')
           GROUP BY u.id, u.name, u.kind
           ORDER BY u.kind DESC, u.name"#,
        facility_id,
        from,
        to
    )
    .fetch_all(c)
    .await
}
