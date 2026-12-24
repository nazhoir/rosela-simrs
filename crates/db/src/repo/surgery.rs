// SPDX-License-Identifier: AGPL-3.0-or-later
//! The operating theatre: theatres, bookings, the safety checklist and
//! operation reports.

use rust_decimal::Decimal;
use sqlx::PgConnection;
use time::OffsetDateTime;
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct TheatreRow {
    pub id: Uuid,
    pub code: String,
    pub name: String,
    pub is_active: bool,
}

pub async fn list_theatres(
    c: &mut PgConnection,
    facility_id: Uuid,
) -> sqlx::Result<Vec<TheatreRow>> {
    sqlx::query_as!(
        TheatreRow,
        "SELECT id, code, name, is_active FROM surgery.theatre WHERE facility_id = $1 ORDER BY code",
        facility_id
    )
    .fetch_all(c)
    .await
}

pub async fn insert_theatre(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Uuid,
    code: &str,
    name: &str,
) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO surgery.theatre (id, facility_id, code, name) VALUES ($1, $2, $3, $4)",
        id,
        facility_id,
        code,
        name
    )
    .execute(c)
    .await?;
    Ok(())
}

pub async fn update_theatre(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Uuid,
    name: &str,
    is_active: bool,
) -> sqlx::Result<bool> {
    let done = sqlx::query!(
        "UPDATE surgery.theatre SET name = $3, is_active = $4 WHERE facility_id = $1 AND id = $2",
        facility_id,
        id,
        name,
        is_active
    )
    .execute(c)
    .await?;
    Ok(done.rows_affected() == 1)
}

pub async fn next_number(c: &mut PgConnection, facility_id: Uuid, year: i32) -> sqlx::Result<i32> {
    sqlx::query_scalar!(
        "INSERT INTO surgery.document_counter (facility_id, year, last_value) VALUES ($1, $2, 1)
         ON CONFLICT (facility_id, year)
         DO UPDATE SET last_value = surgery.document_counter.last_value + 1
         RETURNING last_value",
        facility_id,
        year
    )
    .fetch_one(c)
    .await
}

pub struct NewBooking<'a> {
    pub id: Uuid,
    pub facility_id: Uuid,
    pub number: &'a str,
    pub visit_id: Uuid,
    pub patient_id: Uuid,
    pub theatre_id: Uuid,
    pub scheduled_at: OffsetDateTime,
    pub expected_minutes: i32,
    pub urgency: &'a str,
    pub planned_procedure: &'a str,
    pub diagnosis: &'a str,
    pub surgeon_id: Uuid,
    pub anaesthetist_id: Option<Uuid>,
    pub anaesthesia: &'a str,
    pub asa_class: Option<i16>,
    pub asa_emergency: bool,
    pub tariff_id: Option<Uuid>,
    pub note: Option<&'a str>,
    pub created_by: Uuid,
}

pub async fn insert_booking(c: &mut PgConnection, b: &NewBooking<'_>) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO surgery.booking (id, facility_id, number, visit_id, patient_id, theatre_id,
                scheduled_at, expected_minutes, urgency, planned_procedure, diagnosis, surgeon_id,
                anaesthetist_id, anaesthesia, asa_class, asa_emergency, tariff_id, note, created_by)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16, $17, $18,
                 $19)",
        b.id,
        b.facility_id,
        b.number,
        b.visit_id,
        b.patient_id,
        b.theatre_id,
        b.scheduled_at,
        b.expected_minutes,
        b.urgency,
        b.planned_procedure,
        b.diagnosis,
        b.surgeon_id,
        b.anaesthetist_id,
        b.anaesthesia,
        b.asa_class,
        b.asa_emergency,
        b.tariff_id,
        b.note,
        b.created_by
    )
    .execute(c)
    .await?;
    Ok(())
}

#[derive(Debug, Clone)]
pub struct BookingRow {
    pub id: Uuid,
    pub number: String,
    pub visit_id: Uuid,
    pub patient_id: Uuid,
    pub mrn: String,
    pub patient_name: String,
    pub sex: String,
    pub birth_date: time::Date,
    pub unit_name: String,
    pub theatre_id: Uuid,
    pub theatre_name: String,
    pub scheduled_at: OffsetDateTime,
    pub expected_minutes: i32,
    pub urgency: String,
    pub planned_procedure: String,
    pub diagnosis: String,
    pub surgeon_id: Uuid,
    pub surgeon_name: String,
    pub anaesthetist_id: Option<Uuid>,
    pub anaesthetist_name: Option<String>,
    pub anaesthesia: String,
    pub asa_class: Option<i16>,
    pub asa_emergency: bool,
    pub tariff_id: Option<Uuid>,
    pub tariff_name: Option<String>,
    pub note: Option<String>,
    pub status: String,
    pub started_at: Option<OffsetDateTime>,
    pub ended_at: Option<OffsetDateTime>,
    pub cancelled_reason: Option<String>,
}

pub async fn get_booking(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Uuid,
) -> sqlx::Result<Option<BookingRow>> {
    sqlx::query_as!(
        BookingRow,
        r#"SELECT b.id, b.number, b.visit_id, b.patient_id, p.mrn, p.full_name AS patient_name,
                  p.sex, p.birth_date, u.name AS unit_name, b.theatre_id, t.name AS theatre_name,
                  b.scheduled_at, b.expected_minutes, b.urgency, b.planned_procedure, b.diagnosis,
                  b.surgeon_id, s.full_name AS surgeon_name, b.anaesthetist_id,
                  a.full_name AS "anaesthetist_name?", b.anaesthesia, b.asa_class, b.asa_emergency,
                  b.tariff_id, tf.name AS "tariff_name?", b.note, b.status, b.started_at,
                  b.ended_at, b.cancelled_reason
           FROM surgery.booking b
           JOIN patient.patient p ON p.id = b.patient_id
           JOIN visit.visit v ON v.id = b.visit_id
           JOIN core.unit u ON u.id = v.unit_id
           JOIN surgery.theatre t ON t.id = b.theatre_id
           JOIN core.employee s ON s.id = b.surgeon_id
           LEFT JOIN core.employee a ON a.id = b.anaesthetist_id
           LEFT JOIN core.tariff tf ON tf.id = b.tariff_id
           WHERE b.facility_id = $1 AND b.id = $2"#,
        facility_id,
        id
    )
    .fetch_optional(c)
    .await
}

/// Bookings that start on a day in the facility's time zone, and any still
/// in progress, by theatre and time; or every booking of one visit.
pub async fn list_bookings(
    c: &mut PgConnection,
    facility_id: Uuid,
    day: time::Date,
    visit_id: Option<Uuid>,
) -> sqlx::Result<Vec<BookingRow>> {
    sqlx::query_as!(
        BookingRow,
        r#"SELECT b.id, b.number, b.visit_id, b.patient_id, p.mrn, p.full_name AS patient_name,
                  p.sex, p.birth_date, u.name AS unit_name, b.theatre_id, t.name AS theatre_name,
                  b.scheduled_at, b.expected_minutes, b.urgency, b.planned_procedure, b.diagnosis,
                  b.surgeon_id, s.full_name AS surgeon_name, b.anaesthetist_id,
                  a.full_name AS "anaesthetist_name?", b.anaesthesia, b.asa_class, b.asa_emergency,
                  b.tariff_id, tf.name AS "tariff_name?", b.note, b.status, b.started_at,
                  b.ended_at, b.cancelled_reason
           FROM surgery.booking b
           JOIN patient.patient p ON p.id = b.patient_id
           JOIN visit.visit v ON v.id = b.visit_id
           JOIN core.unit u ON u.id = v.unit_id
           JOIN surgery.theatre t ON t.id = b.theatre_id
           JOIN core.employee s ON s.id = b.surgeon_id
           LEFT JOIN core.employee a ON a.id = b.anaesthetist_id
           LEFT JOIN core.tariff tf ON tf.id = b.tariff_id
           JOIN core.facility f ON f.id = b.facility_id
           WHERE b.facility_id = $1
             AND CASE WHEN $3::uuid IS NOT NULL THEN b.visit_id = $3
                      ELSE (b.scheduled_at AT TIME ZONE f.time_zone)::date = $2
                           OR b.status = 'in_progress' END
           ORDER BY t.code, b.scheduled_at"#,
        facility_id,
        day,
        visit_id
    )
    .fetch_all(c)
    .await
}

/// True when another booking of the theatre that is not cancelled or
/// completed overlaps the period.
pub async fn theatre_busy(
    c: &mut PgConnection,
    facility_id: Uuid,
    theatre_id: Uuid,
    from: OffsetDateTime,
    to: OffsetDateTime,
    except: Option<Uuid>,
) -> sqlx::Result<bool> {
    Ok(sqlx::query_scalar!(
        r#"SELECT count(*) AS "n!" FROM surgery.booking
           WHERE facility_id = $1 AND theatre_id = $2 AND status IN ('scheduled', 'in_progress')
             AND ($5::uuid IS NULL OR id <> $5)
             AND scheduled_at < $4
             AND scheduled_at + make_interval(mins => expected_minutes) > $3"#,
        facility_id,
        theatre_id,
        from,
        to,
        except
    )
    .fetch_one(c)
    .await?
        > 0)
}

pub async fn reschedule(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Uuid,
    theatre_id: Uuid,
    at: OffsetDateTime,
    minutes: i32,
) -> sqlx::Result<bool> {
    let done = sqlx::query!(
        "UPDATE surgery.booking SET theatre_id = $3, scheduled_at = $4, expected_minutes = $5
         WHERE facility_id = $1 AND id = $2 AND status = 'scheduled'",
        facility_id,
        id,
        theatre_id,
        at,
        minutes
    )
    .execute(c)
    .await?;
    Ok(done.rows_affected() == 1)
}

pub async fn set_status(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Uuid,
    from: &str,
    to: &str,
    reason: Option<&str>,
) -> sqlx::Result<bool> {
    let done = sqlx::query!(
        "UPDATE surgery.booking SET status = $4,
                started_at = CASE WHEN $4 = 'in_progress' THEN now() ELSE started_at END,
                ended_at = CASE WHEN $4 = 'completed' THEN now() ELSE ended_at END,
                cancelled_reason = CASE WHEN $4 = 'cancelled' THEN $5 ELSE cancelled_reason END
         WHERE facility_id = $1 AND id = $2 AND status = $3",
        facility_id,
        id,
        from,
        to,
        reason
    )
    .execute(c)
    .await?;
    Ok(done.rows_affected() == 1)
}

// ----- checklist and report ----------------------------------------------------------

#[derive(Debug, Clone)]
pub struct ChecklistRow {
    pub phase: String,
    pub answers: serde_json::Value,
    pub note: Option<String>,
    pub recorded_by_name: String,
    pub recorded_at: OffsetDateTime,
}

pub async fn checklist_of(
    c: &mut PgConnection,
    facility_id: Uuid,
    booking_id: Uuid,
) -> sqlx::Result<Vec<ChecklistRow>> {
    sqlx::query_as!(
        ChecklistRow,
        "SELECT k.phase, k.answers, k.note, u.display_name AS recorded_by_name, k.recorded_at
         FROM surgery.checklist k JOIN iam.user_account u ON u.id = k.recorded_by
         WHERE k.facility_id = $1 AND k.booking_id = $2
         ORDER BY k.recorded_at",
        facility_id,
        booking_id
    )
    .fetch_all(c)
    .await
}

pub async fn insert_checklist(
    c: &mut PgConnection,
    facility_id: Uuid,
    booking_id: Uuid,
    phase: &str,
    answers: &serde_json::Value,
    note: Option<&str>,
    by: Uuid,
) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO surgery.checklist (booking_id, facility_id, phase, answers, note, recorded_by)
         VALUES ($1, $2, $3, $4, $5, $6)",
        booking_id,
        facility_id,
        phase,
        answers,
        note,
        by
    )
    .execute(c)
    .await?;
    Ok(())
}

#[derive(Debug, Clone)]
pub struct ReportRow {
    pub preoperative_diagnosis: String,
    pub postoperative_diagnosis: String,
    pub procedure_performed: String,
    pub findings: Option<String>,
    pub complications: Option<String>,
    pub blood_loss_ml: Option<i32>,
    pub specimen: Option<String>,
    pub implant: Option<String>,
    pub author_name: String,
    pub written_at: OffsetDateTime,
}

pub async fn report_of(
    c: &mut PgConnection,
    facility_id: Uuid,
    booking_id: Uuid,
) -> sqlx::Result<Option<ReportRow>> {
    sqlx::query_as!(
        ReportRow,
        "SELECT preoperative_diagnosis, postoperative_diagnosis, procedure_performed, findings,
                complications, blood_loss_ml, specimen, implant, author_name, written_at
         FROM surgery.report WHERE facility_id = $1 AND booking_id = $2",
        facility_id,
        booking_id
    )
    .fetch_optional(c)
    .await
}

pub async fn insert_report(
    c: &mut PgConnection,
    facility_id: Uuid,
    booking_id: Uuid,
    r: &ReportRow,
    by: Uuid,
) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO surgery.report (booking_id, facility_id, preoperative_diagnosis,
                postoperative_diagnosis, procedure_performed, findings, complications,
                blood_loss_ml, specimen, implant, written_by, author_name)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12)",
        booking_id,
        facility_id,
        r.preoperative_diagnosis,
        r.postoperative_diagnosis,
        r.procedure_performed,
        r.findings,
        r.complications,
        r.blood_loss_ml,
        r.specimen,
        r.implant,
        by,
        r.author_name
    )
    .execute(c)
    .await?;
    Ok(())
}

// ----- charges -----------------------------------------------------------------------

/// Completed operations of a visit with a fee, as (booking, description,
/// fee).
pub async fn charges(
    c: &mut PgConnection,
    facility_id: Uuid,
    visit_id: Uuid,
) -> sqlx::Result<Vec<(Uuid, String, Decimal)>> {
    let rows = sqlx::query!(
        "SELECT b.id, t.name, b.number, t.amount
         FROM surgery.booking b JOIN core.tariff t ON t.id = b.tariff_id
         WHERE b.facility_id = $1 AND b.visit_id = $2 AND b.status = 'completed'
         ORDER BY b.ended_at",
        facility_id,
        visit_id
    )
    .fetch_all(c)
    .await?;
    Ok(rows
        .into_iter()
        .map(|r| (r.id, format!("{} · {}", r.name, r.number), r.amount))
        .collect())
}

/// True while an operation of the visit is booked or in progress.
pub async fn has_open_booking(
    c: &mut PgConnection,
    facility_id: Uuid,
    visit_id: Uuid,
) -> sqlx::Result<bool> {
    Ok(sqlx::query_scalar!(
        r#"SELECT count(*) AS "n!" FROM surgery.booking
           WHERE facility_id = $1 AND visit_id = $2 AND status IN ('scheduled', 'in_progress')"#,
        facility_id,
        visit_id
    )
    .fetch_one(c)
    .await?
        > 0)
}
