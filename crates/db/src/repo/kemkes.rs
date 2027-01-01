// SPDX-License-Identifier: AGPL-3.0-or-later
//! Sisrute and SIRS Online: connections, referrals sent and rooms sent.

use serde_json::Value;
use sqlx::PgConnection;
use time::{Date, OffsetDateTime};
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct ServiceRow {
    pub service: String,
    pub enabled: bool,
    pub base_url: String,
    pub user_code: String,
    /// Encrypted.
    pub password: Vec<u8>,
}

pub async fn services(c: &mut PgConnection, facility_id: Uuid) -> sqlx::Result<Vec<ServiceRow>> {
    sqlx::query_as!(
        ServiceRow,
        "SELECT service, enabled, base_url, user_code, password
         FROM integration.kemkes_service WHERE facility_id = $1",
        facility_id
    )
    .fetch_all(c)
    .await
}

pub async fn save_service(
    c: &mut PgConnection,
    facility_id: Uuid,
    s: &ServiceRow,
    by: Uuid,
) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO integration.kemkes_service
                (facility_id, service, enabled, base_url, user_code, password, updated_by)
         VALUES ($1, $2, $3, $4, $5, $6, $7)
         ON CONFLICT (facility_id, service) DO UPDATE SET enabled = $3, base_url = $4,
                user_code = $5, password = $6, updated_by = $7, updated_at = now()",
        facility_id,
        s.service,
        s.enabled,
        s.base_url,
        s.user_code,
        s.password,
        by
    )
    .execute(c)
    .await?;
    Ok(())
}

pub async fn is_enabled(
    c: &mut PgConnection,
    facility_id: Uuid,
    service: &str,
) -> sqlx::Result<bool> {
    Ok(sqlx::query_scalar!(
        "SELECT enabled FROM integration.kemkes_service WHERE facility_id = $1 AND service = $2",
        facility_id,
        service
    )
    .fetch_optional(c)
    .await?
    .unwrap_or(false))
}

// ----- Sisrute --------------------------------------------------------------------

/// Who is referred and what is known of them, to fill the form with.
#[derive(Debug, Clone)]
pub struct ReferralContext {
    pub referral_id: Uuid,
    pub visit_id: Uuid,
    pub direction: String,
    pub other_facility: String,
    pub diagnosis: String,
    pub reason: Option<String>,
    pub mrn: String,
    pub nik: Option<String>,
    pub card_number: Option<String>,
    pub full_name: String,
    pub sex: String,
    pub birth_date: Date,
    pub birth_place: Option<String>,
    pub address: Option<String>,
    pub phone: Option<String>,
    pub doctor_name: Option<String>,
    pub doctor_nik: Option<String>,
    pub systolic: Option<i16>,
    pub diastolic: Option<i16>,
    pub pulse: Option<i16>,
    pub temperature: Option<rust_decimal::Decimal>,
    pub respiratory_rate: Option<i16>,
    pub subjective: Option<String>,
    pub objective: Option<String>,
    pub plan: Option<String>,
    pub allergies: Option<String>,
    pub sisrute_number: Option<String>,
    pub cancelled: bool,
}

pub async fn referral_context(
    c: &mut PgConnection,
    facility_id: Uuid,
    referral_id: Uuid,
) -> sqlx::Result<Option<ReferralContext>> {
    sqlx::query_as!(
        ReferralContext,
        r#"SELECT r.id AS referral_id, r.visit_id, r.direction, r.other_facility, r.diagnosis,
                  r.reason, p.mrn, p.nik, sep.card_number AS "card_number?", p.full_name, p.sex,
                  p.birth_date, p.birth_place, p.address, p.phone,
                  e.full_name AS "doctor_name?", e.nik AS "doctor_nik?",
                  vs.systolic AS "systolic?", vs.diastolic AS "diastolic?", vs.pulse AS "pulse?",
                  vs.temperature AS "temperature?", vs.respiratory_rate AS "respiratory_rate?",
                  n.subjective AS "subjective?", n.objective AS "objective?", n.plan AS "plan?",
                  (SELECT string_agg(a.substance, ', ' ORDER BY a.substance)
                   FROM emr.allergy a
                   WHERE a.patient_id = p.id AND a.removed_at IS NULL) AS allergies,
                  s.number AS "sisrute_number?",
                  (s.cancelled_at IS NOT NULL) AS "cancelled!"
           FROM visit.referral r
           JOIN visit.visit v ON v.id = r.visit_id
           JOIN patient.patient p ON p.id = v.patient_id
           LEFT JOIN core.employee e ON e.id = v.practitioner_id
           LEFT JOIN integration.sisrute_referral s ON s.referral_id = r.id
           LEFT JOIN LATERAL (
               SELECT card_number FROM integration.bpjs_sep
               WHERE visit_id = v.id LIMIT 1) sep ON true
           LEFT JOIN LATERAL (
               SELECT * FROM emr.vital_sign
               WHERE visit_id = v.id AND replaced_by IS NULL
               ORDER BY recorded_at DESC LIMIT 1) vs ON true
           LEFT JOIN LATERAL (
               SELECT * FROM emr.progress_note
               WHERE visit_id = v.id AND status = 'signed' AND replaced_by IS NULL
               ORDER BY created_at DESC LIMIT 1) n ON true
           WHERE r.facility_id = $1 AND r.id = $2 AND r.voided_at IS NULL"#,
        facility_id,
        referral_id
    )
    .fetch_optional(c)
    .await
}

/// The name of a user and the NIK of the employee they are.
pub async fn officer(
    c: &mut PgConnection,
    facility_id: Uuid,
    user_id: Uuid,
) -> sqlx::Result<(String, Option<String>)> {
    let r = sqlx::query!(
        r#"SELECT u.display_name, e.nik AS "nik?"
           FROM iam.user_account u
           LEFT JOIN iam.user_employee l ON l.user_id = u.id AND l.facility_id = $1
           LEFT JOIN core.employee e ON e.id = l.employee_id
           WHERE u.id = $2"#,
        facility_id,
        user_id
    )
    .fetch_one(c)
    .await?;
    Ok((r.display_name, r.nik))
}

/// The time at the facility, as `2026-12-31 08:15:00`.
pub async fn local_now(c: &mut PgConnection, facility_id: Uuid) -> sqlx::Result<String> {
    sqlx::query_scalar!(
        r#"SELECT to_char(now() AT TIME ZONE time_zone, 'YYYY-MM-DD HH24:MI:SS') AS "now!"
           FROM core.facility WHERE id = $1"#,
        facility_id
    )
    .fetch_one(c)
    .await
}

#[derive(Debug, Clone)]
pub struct SentReferralRow {
    pub referral_id: Uuid,
    pub number: String,
    pub sent_at: OffsetDateTime,
    pub cancelled_at: Option<OffsetDateTime>,
}

pub async fn sent_referrals(
    c: &mut PgConnection,
    facility_id: Uuid,
    from: Date,
    to: Date,
) -> sqlx::Result<Vec<SentReferralRow>> {
    sqlx::query_as!(
        SentReferralRow,
        "SELECT s.referral_id, s.number, s.sent_at, s.cancelled_at
         FROM integration.sisrute_referral s
         JOIN visit.referral r ON r.id = s.referral_id
         WHERE s.facility_id = $1 AND r.referred_on BETWEEN $2 AND $3",
        facility_id,
        from,
        to
    )
    .fetch_all(c)
    .await
}

pub async fn record_referral(
    c: &mut PgConnection,
    facility_id: Uuid,
    referral_id: Uuid,
    number: &str,
    sent: &Value,
    by: Uuid,
) -> sqlx::Result<SentReferralRow> {
    sqlx::query_as!(
        SentReferralRow,
        "INSERT INTO integration.sisrute_referral (referral_id, facility_id, number, sent, sent_by)
         VALUES ($1, $2, $3, $4, $5)
         ON CONFLICT (referral_id) DO UPDATE SET number = $3, sent = $4, sent_by = $5,
                sent_at = now(), cancelled_at = NULL, cancelled_by = NULL
         RETURNING referral_id, number, sent_at, cancelled_at",
        referral_id,
        facility_id,
        number,
        sent,
        by
    )
    .fetch_one(c)
    .await
}

pub async fn cancel_referral(
    c: &mut PgConnection,
    facility_id: Uuid,
    referral_id: Uuid,
    by: Uuid,
) -> sqlx::Result<()> {
    sqlx::query!(
        "UPDATE integration.sisrute_referral SET cancelled_at = now(), cancelled_by = $3
         WHERE facility_id = $1 AND referral_id = $2 AND cancelled_at IS NULL",
        facility_id,
        referral_id,
        by
    )
    .execute(c)
    .await?;
    Ok(())
}

#[derive(Debug, Clone)]
pub struct KnownPatient {
    pub id: Uuid,
    pub nik: Option<String>,
    pub mrn: String,
}

/// Patients of the facility with one of these NIK.
pub async fn patients_by_nik(
    c: &mut PgConnection,
    facility_id: Uuid,
    niks: &[String],
) -> sqlx::Result<Vec<KnownPatient>> {
    sqlx::query_as!(
        KnownPatient,
        "SELECT id, nik, mrn FROM patient.patient WHERE facility_id = $1 AND nik = ANY($2)",
        facility_id,
        niks
    )
    .fetch_all(c)
    .await
}

// ----- rooms ----------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct SirsRoomRow {
    pub room_id: Uuid,
    pub code: String,
    pub name: String,
    pub unit_name: String,
    pub care_class: String,
    pub is_active: bool,
    pub beds: i64,
    /// Beds a patient cannot get now, taken or being cleaned.
    pub occupied: i64,
    pub bed_type: Option<String>,
    pub bed_type_name: Option<String>,
    pub status: Option<String>,
    pub sent_capacity: Option<i32>,
    pub sent_occupied: Option<i32>,
    pub sent_at: Option<OffsetDateTime>,
    pub last_error: Option<String>,
}

pub async fn rooms(
    c: &mut PgConnection,
    facility_id: Uuid,
    room_id: Option<Uuid>,
) -> sqlx::Result<Vec<SirsRoomRow>> {
    sqlx::query_as!(
        SirsRoomRow,
        r#"SELECT r.id AS room_id, r.code, r.name, u.name AS unit_name, r.care_class, r.is_active,
                  (SELECT count(*) FROM inpatient.bed b
                   WHERE b.room_id = r.id AND b.is_active) AS "beds!",
                  (SELECT count(*) FROM inpatient.bed b
                   WHERE b.room_id = r.id AND b.is_active
                     AND b.status <> 'available') AS "occupied!",
                  s.bed_type AS "bed_type?", s.bed_type_name AS "bed_type_name?",
                  s.status AS "status?", s.capacity AS "sent_capacity?",
                  s.occupied AS "sent_occupied?", s.sent_at AS "sent_at?",
                  s.last_error AS "last_error?"
           FROM inpatient.room r
           JOIN core.unit u ON u.id = r.unit_id
           LEFT JOIN integration.sirs_room s ON s.room_id = r.id
           WHERE r.facility_id = $1 AND ($2::uuid IS NULL OR r.id = $2)
           ORDER BY u.code, r.code"#,
        facility_id,
        room_id
    )
    .fetch_all(c)
    .await
}

/// Says which kind of bed a room has there, or that it is not sent.
pub async fn set_bed_type(
    c: &mut PgConnection,
    facility_id: Uuid,
    room_id: Uuid,
    bed_type: Option<(&str, &str)>,
) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO integration.sirs_room (room_id, facility_id, bed_type, bed_type_name)
         VALUES ($1, $2, $3, $4)
         ON CONFLICT (room_id) DO UPDATE SET bed_type = $3, bed_type_name = $4",
        room_id,
        facility_id,
        bed_type.map(|t| t.0),
        bed_type.map(|t| t.1)
    )
    .execute(c)
    .await?;
    Ok(())
}

/// Marks a room that SIRS Online knows or should know; false when it does
/// not have to hear of it.
pub async fn mark_pending(
    c: &mut PgConnection,
    facility_id: Uuid,
    room_id: Uuid,
) -> sqlx::Result<bool> {
    let done = sqlx::query!(
        "UPDATE integration.sirs_room SET status = 'pending'
         WHERE facility_id = $1 AND room_id = $2
           AND (bed_type IS NOT NULL OR status IN ('pending', 'sent', 'failed'))",
        facility_id,
        room_id
    )
    .execute(c)
    .await?;
    Ok(done.rows_affected() == 1)
}

pub async fn record_room(
    c: &mut PgConnection,
    facility_id: Uuid,
    room_id: Uuid,
    status: &str,
    counts: Option<(i32, i32)>,
    error: Option<&str>,
) -> sqlx::Result<()> {
    sqlx::query!(
        "UPDATE integration.sirs_room SET status = $3,
                capacity = coalesce($4, capacity), occupied = coalesce($5, occupied),
                sent_at = CASE WHEN $6::text IS NULL THEN now() ELSE sent_at END, last_error = $6
         WHERE facility_id = $1 AND room_id = $2",
        facility_id,
        room_id,
        status,
        counts.map(|c| c.0),
        counts.map(|c| c.1),
        error
    )
    .execute(c)
    .await?;
    Ok(())
}
