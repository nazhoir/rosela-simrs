// SPDX-License-Identifier: AGPL-3.0-or-later
//! Appointments for a later day, and referrals from and to other facilities.

use sqlx::PgConnection;
use time::{Date, OffsetDateTime};
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct AppointmentRow {
    pub id: Uuid,
    pub patient_id: Option<Uuid>,
    pub mrn: Option<String>,
    pub full_name: String,
    pub phone: Option<String>,
    pub unit_id: Uuid,
    pub unit_name: String,
    pub schedule_id: Option<Uuid>,
    pub practitioner_id: Option<Uuid>,
    pub practitioner_name: Option<String>,
    pub day: Date,
    pub payer: String,
    pub note: Option<String>,
    pub status: String,
    pub visit_id: Option<Uuid>,
    pub cancelled_reason: Option<String>,
    pub created_by_name: String,
    pub created_at: OffsetDateTime,
}

#[derive(Debug, Default)]
pub struct AppointmentFilter<'a> {
    pub id: Option<Uuid>,
    pub from: Option<Date>,
    pub to: Option<Date>,
    pub unit_id: Option<Uuid>,
    pub q: Option<&'a str>,
}

pub async fn appointments(
    c: &mut PgConnection,
    facility_id: Uuid,
    f: &AppointmentFilter<'_>,
) -> sqlx::Result<Vec<AppointmentRow>> {
    sqlx::query_as!(
        AppointmentRow,
        r#"SELECT a.id, a.patient_id, p.mrn AS "mrn?", coalesce(p.full_name, a.full_name) AS "full_name!",
                  coalesce(a.phone, p.phone) AS phone, a.unit_id, u.name AS unit_name, a.schedule_id,
                  a.practitioner_id, e.full_name AS "practitioner_name?", a.day, a.payer, a.note,
                  a.status, a.visit_id, a.cancelled_reason, by.display_name AS created_by_name,
                  a.created_at
           FROM visit.appointment a
           JOIN core.unit u ON u.id = a.unit_id
           JOIN iam.user_account by ON by.id = a.created_by
           LEFT JOIN patient.patient p ON p.id = a.patient_id
           LEFT JOIN core.employee e ON e.id = a.practitioner_id
           WHERE a.facility_id = $1 AND ($2::uuid IS NULL OR a.id = $2)
             AND ($3::date IS NULL OR a.day >= $3) AND ($4::date IS NULL OR a.day <= $4)
             AND ($5::uuid IS NULL OR a.unit_id = $5)
             AND ($6::text IS NULL OR coalesce(p.full_name, a.full_name) ILIKE '%' || $6 || '%'
                  OR p.mrn = $6 OR coalesce(a.phone, p.phone) LIKE '%' || $6 || '%')
           ORDER BY a.day, u.name, a.created_at LIMIT 1000"#,
        facility_id,
        f.id,
        f.from,
        f.to,
        f.unit_id,
        f.q
    )
    .fetch_all(c)
    .await
}

#[derive(Debug, Clone)]
pub struct NewAppointment<'a> {
    pub id: Uuid,
    pub patient_id: Option<Uuid>,
    pub full_name: &'a str,
    pub phone: Option<&'a str>,
    pub unit_id: Uuid,
    pub schedule_id: Option<Uuid>,
    pub practitioner_id: Option<Uuid>,
    pub day: Date,
    pub payer: &'a str,
    pub note: Option<&'a str>,
}

/// False when the patient is booked in the unit that day already.
pub async fn insert_appointment(
    c: &mut PgConnection,
    facility_id: Uuid,
    a: &NewAppointment<'_>,
    by: Uuid,
) -> sqlx::Result<bool> {
    let n = sqlx::query!(
        "INSERT INTO visit.appointment (id, facility_id, patient_id, full_name, phone, unit_id,
                schedule_id, practitioner_id, day, payer, note, created_by)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12)
         ON CONFLICT (patient_id, unit_id, day) WHERE status = 'booked' DO NOTHING",
        a.id,
        facility_id,
        a.patient_id,
        a.full_name,
        a.phone,
        a.unit_id,
        a.schedule_id,
        a.practitioner_id,
        a.day,
        a.payer,
        a.note,
        by
    )
    .execute(c)
    .await?
    .rows_affected();
    Ok(n == 1)
}

/// Moves an open appointment, or changes its contact. False when it is no
/// longer open.
pub async fn update_appointment(
    c: &mut PgConnection,
    facility_id: Uuid,
    a: &NewAppointment<'_>,
) -> sqlx::Result<bool> {
    let n = sqlx::query!(
        "UPDATE visit.appointment SET patient_id = $3, full_name = $4, phone = $5, unit_id = $6,
                schedule_id = $7, practitioner_id = $8, day = $9, payer = $10, note = $11,
                updated_at = now()
         WHERE facility_id = $1 AND id = $2 AND status = 'booked'",
        facility_id,
        a.id,
        a.patient_id,
        a.full_name,
        a.phone,
        a.unit_id,
        a.schedule_id,
        a.practitioner_id,
        a.day,
        a.payer,
        a.note
    )
    .execute(c)
    .await?
    .rows_affected();
    Ok(n == 1)
}

/// Another open appointment of the patient in the unit that day.
pub async fn has_appointment(
    c: &mut PgConnection,
    patient_id: Uuid,
    unit_id: Uuid,
    day: Date,
    except: Uuid,
) -> sqlx::Result<bool> {
    sqlx::query_scalar!(
        r#"SELECT EXISTS (SELECT 1 FROM visit.appointment
                          WHERE patient_id = $1 AND unit_id = $2 AND day = $3 AND id <> $4
                            AND status = 'booked') AS "x!""#,
        patient_id,
        unit_id,
        day,
        except
    )
    .fetch_one(c)
    .await
}

/// Takes an open appointment off the schedule while its visit is made, so
/// that it does not count twice; `mark_arrived` completes it. False when it
/// is no longer open.
pub async fn release(c: &mut PgConnection, facility_id: Uuid, id: Uuid) -> sqlx::Result<bool> {
    let n = sqlx::query!(
        "UPDATE visit.appointment SET schedule_id = NULL
         WHERE facility_id = $1 AND id = $2 AND status = 'booked'",
        facility_id,
        id
    )
    .execute(c)
    .await?
    .rows_affected();
    Ok(n == 1)
}

pub async fn mark_arrived(
    c: &mut PgConnection,
    id: Uuid,
    patient_id: Uuid,
    schedule_id: Option<Uuid>,
    visit_id: Uuid,
) -> sqlx::Result<()> {
    sqlx::query!(
        "UPDATE visit.appointment SET status = 'arrived', patient_id = $2, schedule_id = $3,
                visit_id = $4, updated_at = now()
         WHERE id = $1",
        id,
        patient_id,
        schedule_id,
        visit_id
    )
    .execute(c)
    .await?;
    Ok(())
}

/// The appointment a patient registered without mentioning.
pub async fn open_appointment(
    c: &mut PgConnection,
    facility_id: Uuid,
    patient_id: Uuid,
    unit_id: Uuid,
    day: Date,
) -> sqlx::Result<Option<Uuid>> {
    sqlx::query_scalar!(
        "SELECT id FROM visit.appointment
         WHERE facility_id = $1 AND patient_id = $2 AND unit_id = $3 AND day = $4
           AND status = 'booked'
         FOR UPDATE",
        facility_id,
        patient_id,
        unit_id,
        day
    )
    .fetch_optional(c)
    .await
}

pub async fn cancel_appointment(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Uuid,
    reason: &str,
) -> sqlx::Result<bool> {
    let n = sqlx::query!(
        "UPDATE visit.appointment SET status = 'cancelled', cancelled_reason = $3, updated_at = now()
         WHERE facility_id = $1 AND id = $2 AND status = 'booked'",
        facility_id,
        id,
        reason
    )
    .execute(c)
    .await?
    .rows_affected();
    Ok(n == 1)
}

// ----- referrals -----------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct ReferralRow {
    pub id: Uuid,
    pub visit_id: Uuid,
    pub visit_date: Date,
    pub unit_name: String,
    pub patient_id: Uuid,
    pub mrn: String,
    pub patient_name: String,
    pub direction: String,
    pub number: Option<String>,
    pub referred_on: Date,
    pub other_facility: String,
    pub other_address: Option<String>,
    pub other_doctor: Option<String>,
    pub kind: String,
    pub diagnosis: String,
    pub reason: Option<String>,
    pub transport: Option<String>,
    pub recorded_by_name: String,
    pub recorded_at: OffsetDateTime,
}

#[derive(Debug, Default)]
pub struct ReferralFilter<'a> {
    pub id: Option<Uuid>,
    pub visit_id: Option<Uuid>,
    pub from: Option<Date>,
    pub to: Option<Date>,
    pub direction: Option<&'a str>,
}

pub async fn referrals(
    c: &mut PgConnection,
    facility_id: Uuid,
    f: &ReferralFilter<'_>,
) -> sqlx::Result<Vec<ReferralRow>> {
    sqlx::query_as!(
        ReferralRow,
        "SELECT r.id, r.visit_id, v.visit_date, u.name AS unit_name, v.patient_id, p.mrn,
                p.full_name AS patient_name, r.direction, r.number, r.referred_on, r.other_facility,
                r.other_address, r.other_doctor, r.kind, r.diagnosis, r.reason, r.transport,
                by.display_name AS recorded_by_name, r.recorded_at
         FROM visit.referral r
         JOIN visit.visit v ON v.id = r.visit_id
         JOIN core.unit u ON u.id = v.unit_id
         JOIN patient.patient p ON p.id = v.patient_id
         JOIN iam.user_account by ON by.id = r.recorded_by
         WHERE r.facility_id = $1 AND r.voided_at IS NULL AND ($2::uuid IS NULL OR r.id = $2)
           AND ($3::uuid IS NULL OR r.visit_id = $3)
           AND ($4::date IS NULL OR r.referred_on >= $4) AND ($5::date IS NULL OR r.referred_on <= $5)
           AND ($6::text IS NULL OR r.direction = $6)
         ORDER BY r.referred_on DESC, r.recorded_at DESC LIMIT 2000",
        facility_id,
        f.id,
        f.visit_id,
        f.from,
        f.to,
        f.direction
    )
    .fetch_all(c)
    .await
}

#[derive(Debug, Clone)]
pub struct NewReferral<'a> {
    pub id: Uuid,
    pub visit_id: Uuid,
    pub direction: &'a str,
    pub number: Option<&'a str>,
    pub referred_on: Date,
    pub other_facility: &'a str,
    pub other_address: Option<&'a str>,
    pub other_doctor: Option<&'a str>,
    pub kind: &'a str,
    pub diagnosis: &'a str,
    pub reason: Option<&'a str>,
    pub transport: Option<&'a str>,
}

/// False when the visit has an incoming referral already.
pub async fn insert_referral(
    c: &mut PgConnection,
    facility_id: Uuid,
    r: &NewReferral<'_>,
    by: Uuid,
) -> sqlx::Result<bool> {
    let n = sqlx::query!(
        "INSERT INTO visit.referral (id, facility_id, visit_id, direction, number, referred_on,
                other_facility, other_address, other_doctor, kind, diagnosis, reason, transport,
                recorded_by)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14)
         ON CONFLICT (visit_id) WHERE direction = 'in' AND voided_at IS NULL DO NOTHING",
        r.id,
        facility_id,
        r.visit_id,
        r.direction,
        r.number,
        r.referred_on,
        r.other_facility,
        r.other_address,
        r.other_doctor,
        r.kind,
        r.diagnosis,
        r.reason,
        r.transport,
        by
    )
    .execute(c)
    .await?
    .rows_affected();
    Ok(n == 1)
}

pub async fn void_referral(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Uuid,
    reason: &str,
    by: Uuid,
) -> sqlx::Result<bool> {
    let n = sqlx::query!(
        "UPDATE visit.referral SET voided_at = now(), voided_by = $4, void_reason = $3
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
