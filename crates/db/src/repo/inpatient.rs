// SPDX-License-Identifier: AGPL-3.0-or-later
//! Inpatient care: rooms, beds, class tariffs, admissions and bed stays.

use rust_decimal::Decimal;
use sqlx::PgConnection;
use time::{Date, OffsetDateTime};
use uuid::Uuid;

// ----- rooms and beds ----------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct RoomRow {
    pub id: Uuid,
    pub facility_id: Uuid,
    pub unit_id: Uuid,
    pub unit_name: String,
    pub code: String,
    pub name: String,
    pub care_class: String,
    pub sex: String,
    pub is_active: bool,
}

pub struct NewRoom<'a> {
    pub id: Uuid,
    pub facility_id: Uuid,
    pub unit_id: Uuid,
    pub code: &'a str,
    pub name: &'a str,
    pub care_class: &'a str,
    pub sex: &'a str,
}

pub async fn insert_room(c: &mut PgConnection, r: &NewRoom<'_>) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO inpatient.room (id, facility_id, unit_id, code, name, care_class, sex)
         VALUES ($1, $2, $3, $4, $5, $6, $7)",
        r.id,
        r.facility_id,
        r.unit_id,
        r.code,
        r.name,
        r.care_class,
        r.sex
    )
    .execute(c)
    .await?;
    Ok(())
}

pub async fn update_room(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Uuid,
    name: &str,
    care_class: &str,
    sex: &str,
    is_active: bool,
) -> sqlx::Result<bool> {
    let done = sqlx::query!(
        "UPDATE inpatient.room SET name = $3, care_class = $4, sex = $5, is_active = $6
         WHERE facility_id = $1 AND id = $2",
        facility_id,
        id,
        name,
        care_class,
        sex,
        is_active
    )
    .execute(c)
    .await?;
    Ok(done.rows_affected() == 1)
}

pub async fn get_room(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Uuid,
) -> sqlx::Result<Option<RoomRow>> {
    sqlx::query_as!(
        RoomRow,
        "SELECT r.id, r.facility_id, r.unit_id, u.name AS unit_name, r.code, r.name,
                r.care_class, r.sex, r.is_active
         FROM inpatient.room r JOIN core.unit u ON u.id = r.unit_id
         WHERE r.facility_id = $1 AND r.id = $2",
        facility_id,
        id
    )
    .fetch_optional(c)
    .await
}

pub async fn list_rooms(c: &mut PgConnection, facility_id: Uuid) -> sqlx::Result<Vec<RoomRow>> {
    sqlx::query_as!(
        RoomRow,
        "SELECT r.id, r.facility_id, r.unit_id, u.name AS unit_name, r.code, r.name,
                r.care_class, r.sex, r.is_active
         FROM inpatient.room r JOIN core.unit u ON u.id = r.unit_id
         WHERE r.facility_id = $1
         ORDER BY u.code, r.code",
        facility_id
    )
    .fetch_all(c)
    .await
}

/// True when another active bed of the room still holds a patient.
pub async fn room_has_patient(
    c: &mut PgConnection,
    facility_id: Uuid,
    room_id: Uuid,
) -> sqlx::Result<bool> {
    Ok(sqlx::query_scalar!(
        r#"SELECT count(*) AS "n!" FROM inpatient.bed
           WHERE facility_id = $1 AND room_id = $2 AND status = 'occupied'"#,
        facility_id,
        room_id
    )
    .fetch_one(c)
    .await?
        > 0)
}

#[derive(Debug, Clone)]
pub struct BedRow {
    pub id: Uuid,
    pub facility_id: Uuid,
    pub room_id: Uuid,
    pub room_name: String,
    pub room_active: bool,
    pub unit_id: Uuid,
    pub unit_name: String,
    pub care_class: String,
    pub room_sex: String,
    pub code: String,
    pub status: String,
    pub status_at: OffsetDateTime,
    pub is_active: bool,
}

pub async fn insert_bed(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Uuid,
    room_id: Uuid,
    code: &str,
) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO inpatient.bed (id, facility_id, room_id, code) VALUES ($1, $2, $3, $4)",
        id,
        facility_id,
        room_id,
        code
    )
    .execute(c)
    .await?;
    Ok(())
}

pub async fn set_bed_active(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Uuid,
    is_active: bool,
) -> sqlx::Result<bool> {
    let done = sqlx::query!(
        "UPDATE inpatient.bed SET is_active = $3
         WHERE facility_id = $1 AND id = $2 AND (status <> 'occupied' OR $3)",
        facility_id,
        id,
        is_active
    )
    .execute(c)
    .await?;
    Ok(done.rows_affected() == 1)
}

pub async fn get_bed(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Uuid,
) -> sqlx::Result<Option<BedRow>> {
    sqlx::query_as!(
        BedRow,
        "SELECT b.id, b.facility_id, b.room_id, r.name AS room_name, r.is_active AS room_active,
                r.unit_id, u.name AS unit_name, r.care_class, r.sex AS room_sex, b.code, b.status,
                b.status_at, b.is_active
         FROM inpatient.bed b
         JOIN inpatient.room r ON r.id = b.room_id
         JOIN core.unit u ON u.id = r.unit_id
         WHERE b.facility_id = $1 AND b.id = $2",
        facility_id,
        id
    )
    .fetch_optional(c)
    .await
}

/// Changes a bed's status when it still has `from`.
pub async fn set_bed_status(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Uuid,
    from: &str,
    to: &str,
) -> sqlx::Result<bool> {
    let done = sqlx::query!(
        "UPDATE inpatient.bed SET status = $4, status_at = now()
         WHERE facility_id = $1 AND id = $2 AND status = $3",
        facility_id,
        id,
        from,
        to
    )
    .execute(c)
    .await?;
    Ok(done.rows_affected() == 1)
}

/// Every active bed with its room, ward and the patient in it.
#[derive(Debug, Clone)]
pub struct BoardRow {
    pub bed_id: Uuid,
    pub bed_code: String,
    pub status: String,
    pub status_at: OffsetDateTime,
    pub room_id: Uuid,
    pub room_code: String,
    pub room_name: String,
    pub care_class: String,
    pub room_sex: String,
    pub unit_id: Uuid,
    pub unit_name: String,
    pub visit_id: Option<Uuid>,
    pub patient_id: Option<Uuid>,
    pub mrn: Option<String>,
    pub patient_name: Option<String>,
    pub patient_sex: Option<String>,
    pub admitted_at: Option<OffsetDateTime>,
    pub attending_name: Option<String>,
    pub payer: Option<String>,
    pub admitted_day: Option<Date>,
}

pub async fn board(
    c: &mut PgConnection,
    facility_id: Uuid,
    unit_id: Option<Uuid>,
) -> sqlx::Result<Vec<BoardRow>> {
    sqlx::query_as!(
        BoardRow,
        r#"SELECT b.id AS bed_id, b.code AS bed_code, b.status, b.status_at,
                  r.id AS room_id, r.code AS room_code, r.name AS room_name, r.care_class,
                  r.sex AS room_sex, u.id AS unit_id, u.name AS unit_name,
                  a.visit_id AS "visit_id?", p.id AS "patient_id?", p.mrn AS "mrn?",
                  p.full_name AS "patient_name?", p.sex AS "patient_sex?",
                  a.admitted_at AS "admitted_at?", e.full_name AS "attending_name?",
                  v.payer AS "payer?",
                  (a.admitted_at AT TIME ZONE f.time_zone)::date AS "admitted_day?"
           FROM inpatient.bed b
           JOIN core.facility f ON f.id = b.facility_id
           JOIN inpatient.room r ON r.id = b.room_id
           JOIN core.unit u ON u.id = r.unit_id
           LEFT JOIN inpatient.bed_stay s ON s.bed_id = b.id AND s.ended_at IS NULL
           LEFT JOIN inpatient.admission a ON a.visit_id = s.visit_id
           LEFT JOIN visit.visit v ON v.id = a.visit_id
           LEFT JOIN patient.patient p ON p.id = a.patient_id
           LEFT JOIN core.employee e ON e.id = a.attending_id
           WHERE b.facility_id = $1 AND b.is_active AND r.is_active
             AND ($2::uuid IS NULL OR r.unit_id = $2)
           ORDER BY u.code, r.code, b.code"#,
        facility_id,
        unit_id
    )
    .fetch_all(c)
    .await
}

/// Every bed of the facility, also those out of use, for the room list.
#[derive(Debug, Clone)]
pub struct BedListRow {
    pub id: Uuid,
    pub room_id: Uuid,
    pub code: String,
    pub status: String,
    pub status_at: OffsetDateTime,
    pub is_active: bool,
}

pub async fn board_beds_all(
    c: &mut PgConnection,
    facility_id: Uuid,
) -> sqlx::Result<Vec<BedListRow>> {
    sqlx::query_as!(
        BedListRow,
        "SELECT id, room_id, code, status, status_at, is_active FROM inpatient.bed
         WHERE facility_id = $1 ORDER BY room_id, code",
        facility_id
    )
    .fetch_all(c)
    .await
}

// ----- class tariffs -----------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct ClassTariffRow {
    pub care_class: String,
    pub tariff_id: Uuid,
    pub tariff_name: String,
    pub amount: Decimal,
}

pub async fn list_class_tariffs(
    c: &mut PgConnection,
    facility_id: Uuid,
) -> sqlx::Result<Vec<ClassTariffRow>> {
    sqlx::query_as!(
        ClassTariffRow,
        "SELECT ct.care_class, t.id AS tariff_id, t.name AS tariff_name, t.amount
         FROM inpatient.class_tariff ct JOIN core.tariff t ON t.id = ct.tariff_id
         WHERE ct.facility_id = $1
         ORDER BY ct.care_class",
        facility_id
    )
    .fetch_all(c)
    .await
}

pub async fn set_class_tariff(
    c: &mut PgConnection,
    facility_id: Uuid,
    care_class: &str,
    tariff_id: Option<Uuid>,
) -> sqlx::Result<()> {
    match tariff_id {
        Some(t) => {
            sqlx::query!(
                "INSERT INTO inpatient.class_tariff (facility_id, care_class, tariff_id)
                 VALUES ($1, $2, $3)
                 ON CONFLICT (facility_id, care_class)
                 DO UPDATE SET tariff_id = $3, updated_at = now()",
                facility_id,
                care_class,
                t
            )
            .execute(c)
            .await?;
        }
        None => {
            sqlx::query!(
                "DELETE FROM inpatient.class_tariff WHERE facility_id = $1 AND care_class = $2",
                facility_id,
                care_class
            )
            .execute(c)
            .await?;
        }
    }
    Ok(())
}

// ----- admissions --------------------------------------------------------------------

pub struct NewAdmission<'a> {
    pub visit_id: Uuid,
    pub facility_id: Uuid,
    pub patient_id: Uuid,
    pub origin: &'a str,
    pub origin_visit_id: Option<Uuid>,
    pub attending_id: Uuid,
    pub care_class: &'a str,
    pub entitled_class: Option<&'a str>,
    pub admission_diagnosis: &'a str,
    pub admission_note: Option<&'a str>,
    pub admitted_by: Uuid,
}

pub async fn insert_admission(c: &mut PgConnection, a: &NewAdmission<'_>) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO inpatient.admission (visit_id, facility_id, patient_id, origin,
                origin_visit_id, attending_id, care_class, entitled_class, admission_diagnosis,
                admission_note, admitted_by)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)",
        a.visit_id,
        a.facility_id,
        a.patient_id,
        a.origin,
        a.origin_visit_id,
        a.attending_id,
        a.care_class,
        a.entitled_class,
        a.admission_diagnosis,
        a.admission_note,
        a.admitted_by
    )
    .execute(c)
    .await?;
    Ok(())
}

#[derive(Debug, Clone)]
pub struct AdmissionRow {
    pub visit_id: Uuid,
    pub facility_id: Uuid,
    pub patient_id: Uuid,
    pub admitted_at: OffsetDateTime,
    pub origin: String,
    pub origin_visit_id: Option<Uuid>,
    pub attending_id: Uuid,
    pub attending_name: String,
    pub care_class: String,
    pub entitled_class: Option<String>,
    pub admission_diagnosis: String,
    pub admission_note: Option<String>,
    pub admitted_by_name: String,
    pub discharged_at: Option<OffsetDateTime>,
    pub discharge_kind: Option<String>,
    pub discharge_condition: Option<String>,
    pub time_of_death: Option<OffsetDateTime>,
    pub referred_to: Option<String>,
    pub discharge_reason: Option<String>,
    pub hospital_course: Option<String>,
    pub discharge_instructions: Option<String>,
    pub follow_up: Option<String>,
    pub discharged_by_name: Option<String>,
    pub bed_id: Option<Uuid>,
    pub bed_code: Option<String>,
    pub room_name: Option<String>,
    /// Calendar days of admission and discharge in the facility's zone.
    pub admitted_day: Date,
    pub discharged_day: Option<Date>,
}

pub async fn get_admission(
    c: &mut PgConnection,
    facility_id: Uuid,
    visit_id: Uuid,
) -> sqlx::Result<Option<AdmissionRow>> {
    sqlx::query_as!(
        AdmissionRow,
        r#"SELECT a.visit_id, a.facility_id, a.patient_id, a.admitted_at, a.origin,
                      a.origin_visit_id, a.attending_id, e.full_name AS attending_name,
                      a.care_class, a.entitled_class, a.admission_diagnosis, a.admission_note,
                      ua.display_name AS admitted_by_name, a.discharged_at, a.discharge_kind,
                      a.discharge_condition, a.time_of_death, a.referred_to, a.discharge_reason,
                      a.hospital_course, a.discharge_instructions, a.follow_up,
                      ud.display_name AS "discharged_by_name?",
                      b.id AS "bed_id?", b.code AS "bed_code?", r.name AS "room_name?",
                      (a.admitted_at AT TIME ZONE f.time_zone)::date AS "admitted_day!",
                      (a.discharged_at AT TIME ZONE f.time_zone)::date AS "discharged_day?"
               FROM inpatient.admission a
               JOIN core.facility f ON f.id = a.facility_id
               JOIN core.employee e ON e.id = a.attending_id
               JOIN iam.user_account ua ON ua.id = a.admitted_by
               LEFT JOIN iam.user_account ud ON ud.id = a.discharged_by
               LEFT JOIN LATERAL (
                   SELECT bed_id FROM inpatient.bed_stay
                   WHERE visit_id = a.visit_id ORDER BY started_at DESC LIMIT 1
               ) cur ON true
               LEFT JOIN inpatient.bed b ON b.id = cur.bed_id
               LEFT JOIN inpatient.room r ON r.id = b.room_id
               WHERE a.facility_id = $1 AND a.visit_id = $2"#,
        facility_id,
        visit_id
    )
    .fetch_optional(c)
    .await
}

/// Patients in the wards now, and those discharged since `since`, newest
/// admission first.
pub async fn list_admissions(
    c: &mut PgConnection,
    facility_id: Uuid,
    unit_id: Option<Uuid>,
    since: OffsetDateTime,
) -> sqlx::Result<Vec<AdmissionRow>> {
    sqlx::query_as!(
        AdmissionRow,
        r#"SELECT a.visit_id, a.facility_id, a.patient_id, a.admitted_at, a.origin,
                      a.origin_visit_id, a.attending_id, e.full_name AS attending_name,
                      a.care_class, a.entitled_class, a.admission_diagnosis, a.admission_note,
                      ua.display_name AS admitted_by_name, a.discharged_at, a.discharge_kind,
                      a.discharge_condition, a.time_of_death, a.referred_to, a.discharge_reason,
                      a.hospital_course, a.discharge_instructions, a.follow_up,
                      ud.display_name AS "discharged_by_name?",
                      b.id AS "bed_id?", b.code AS "bed_code?", r.name AS "room_name?",
                      (a.admitted_at AT TIME ZONE f.time_zone)::date AS "admitted_day!",
                      (a.discharged_at AT TIME ZONE f.time_zone)::date AS "discharged_day?"
               FROM inpatient.admission a
               JOIN core.facility f ON f.id = a.facility_id
               JOIN core.employee e ON e.id = a.attending_id
               JOIN iam.user_account ua ON ua.id = a.admitted_by
               LEFT JOIN iam.user_account ud ON ud.id = a.discharged_by
               LEFT JOIN LATERAL (
                   SELECT bed_id FROM inpatient.bed_stay
                   WHERE visit_id = a.visit_id ORDER BY started_at DESC LIMIT 1
               ) cur ON true
               LEFT JOIN inpatient.bed b ON b.id = cur.bed_id
               LEFT JOIN inpatient.room r ON r.id = b.room_id
               JOIN visit.visit v ON v.id = a.visit_id
             WHERE a.facility_id = $1 AND ($2::uuid IS NULL OR v.unit_id = $2)
               AND (a.discharged_at IS NULL OR a.discharged_at >= $3)
             ORDER BY a.discharged_at IS NOT NULL, a.admitted_at DESC"#,
        facility_id,
        unit_id,
        since
    )
    .fetch_all(c)
    .await
}

/// The open admission of a patient, if any.
pub async fn open_admission_of(
    c: &mut PgConnection,
    facility_id: Uuid,
    patient_id: Uuid,
) -> sqlx::Result<Option<Uuid>> {
    sqlx::query_scalar!(
        "SELECT visit_id FROM inpatient.admission
         WHERE facility_id = $1 AND patient_id = $2 AND discharged_at IS NULL",
        facility_id,
        patient_id
    )
    .fetch_optional(c)
    .await
}

/// True when the visit is an admission, with whether it is still open.
pub async fn admission_state(
    c: &mut PgConnection,
    facility_id: Uuid,
    visit_id: Uuid,
) -> sqlx::Result<Option<bool>> {
    Ok(sqlx::query_scalar!(
        "SELECT discharged_at FROM inpatient.admission WHERE facility_id = $1 AND visit_id = $2",
        facility_id,
        visit_id
    )
    .fetch_optional(c)
    .await?
    .map(|d| d.is_none()))
}

/// True when another admission already came from this visit.
pub async fn origin_taken(
    c: &mut PgConnection,
    facility_id: Uuid,
    origin_visit_id: Uuid,
) -> sqlx::Result<bool> {
    Ok(sqlx::query_scalar!(
        "SELECT visit_id FROM inpatient.admission WHERE facility_id = $1 AND origin_visit_id = $2",
        facility_id,
        origin_visit_id
    )
    .fetch_optional(c)
    .await?
    .is_some())
}

pub async fn set_attending(
    c: &mut PgConnection,
    facility_id: Uuid,
    visit_id: Uuid,
    attending_id: Uuid,
) -> sqlx::Result<bool> {
    let done = sqlx::query!(
        "UPDATE inpatient.admission SET attending_id = $3
         WHERE facility_id = $1 AND visit_id = $2 AND discharged_at IS NULL",
        facility_id,
        visit_id,
        attending_id
    )
    .execute(c)
    .await?;
    Ok(done.rows_affected() == 1)
}

pub async fn set_care_class(
    c: &mut PgConnection,
    facility_id: Uuid,
    visit_id: Uuid,
    care_class: &str,
) -> sqlx::Result<()> {
    sqlx::query!(
        "UPDATE inpatient.admission SET care_class = $3 WHERE facility_id = $1 AND visit_id = $2",
        facility_id,
        visit_id,
        care_class
    )
    .execute(c)
    .await?;
    Ok(())
}

pub struct Discharge<'a> {
    pub kind: &'a str,
    pub condition: &'a str,
    pub time_of_death: Option<OffsetDateTime>,
    pub referred_to: Option<&'a str>,
    pub reason: Option<&'a str>,
    pub hospital_course: &'a str,
    pub instructions: Option<&'a str>,
    pub follow_up: Option<&'a str>,
    pub by: Uuid,
}

pub async fn set_discharge(
    c: &mut PgConnection,
    facility_id: Uuid,
    visit_id: Uuid,
    d: &Discharge<'_>,
) -> sqlx::Result<bool> {
    let done = sqlx::query!(
        "UPDATE inpatient.admission SET discharged_at = now(), discharge_kind = $3,
                discharge_condition = $4, time_of_death = $5, referred_to = $6,
                discharge_reason = $7, hospital_course = $8, discharge_instructions = $9,
                follow_up = $10, discharged_by = $11
         WHERE facility_id = $1 AND visit_id = $2 AND discharged_at IS NULL",
        facility_id,
        visit_id,
        d.kind,
        d.condition,
        d.time_of_death,
        d.referred_to,
        d.reason,
        d.hospital_course,
        d.instructions,
        d.follow_up,
        d.by
    )
    .execute(c)
    .await?;
    Ok(done.rows_affected() == 1)
}

// ----- bed stays ---------------------------------------------------------------------

pub async fn insert_stay(
    c: &mut PgConnection,
    facility_id: Uuid,
    visit_id: Uuid,
    bed_id: Uuid,
    care_class: &str,
    reason: Option<&str>,
    by: Uuid,
) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO inpatient.bed_stay (id, facility_id, visit_id, bed_id, care_class, reason,
                created_by)
         VALUES ($1, $2, $3, $4, $5, $6, $7)",
        Uuid::now_v7(),
        facility_id,
        visit_id,
        bed_id,
        care_class,
        reason,
        by
    )
    .execute(c)
    .await?;
    Ok(())
}

/// Ends the open stay of an admission and returns its bed.
pub async fn end_stay(
    c: &mut PgConnection,
    facility_id: Uuid,
    visit_id: Uuid,
) -> sqlx::Result<Option<Uuid>> {
    sqlx::query_scalar!(
        "UPDATE inpatient.bed_stay SET ended_at = now()
         WHERE facility_id = $1 AND visit_id = $2 AND ended_at IS NULL
         RETURNING bed_id",
        facility_id,
        visit_id
    )
    .fetch_optional(c)
    .await
}

#[derive(Debug, Clone)]
pub struct StayRow {
    pub id: Uuid,
    pub bed_id: Uuid,
    pub bed_code: String,
    pub room_name: String,
    pub unit_name: String,
    pub care_class: String,
    pub started_at: OffsetDateTime,
    pub ended_at: Option<OffsetDateTime>,
    pub reason: Option<String>,
    pub created_by_name: String,
    /// The calendar days the stay started and ended (today while open),
    /// in the facility's time zone.
    pub start_day: Date,
    pub end_day: Date,
}

pub async fn stays_of(
    c: &mut PgConnection,
    facility_id: Uuid,
    visit_id: Uuid,
) -> sqlx::Result<Vec<StayRow>> {
    sqlx::query_as!(
        StayRow,
        r#"SELECT s.id, s.bed_id, b.code AS bed_code, r.name AS room_name, un.name AS unit_name,
                  s.care_class, s.started_at, s.ended_at, s.reason,
                  u.display_name AS created_by_name,
                  (s.started_at AT TIME ZONE f.time_zone)::date AS "start_day!",
                  (coalesce(s.ended_at, now()) AT TIME ZONE f.time_zone)::date AS "end_day!"
           FROM inpatient.bed_stay s
           JOIN inpatient.bed b ON b.id = s.bed_id
           JOIN inpatient.room r ON r.id = b.room_id
           JOIN core.unit un ON un.id = r.unit_id
           JOIN iam.user_account u ON u.id = s.created_by
           JOIN core.facility f ON f.id = s.facility_id
           WHERE s.facility_id = $1 AND s.visit_id = $2
           ORDER BY s.started_at"#,
        facility_id,
        visit_id
    )
    .fetch_all(c)
    .await
}

// ----- charges -----------------------------------------------------------------------

/// Calendar days on which a doctor (doctor, specialist or dentist) signed a
/// CPPT note for the visit, in the facility's time zone, with the doctor.
pub async fn doctor_visit_days(
    c: &mut PgConnection,
    facility_id: Uuid,
    visit_id: Uuid,
) -> sqlx::Result<Vec<(Date, String)>> {
    let rows = sqlx::query!(
        r#"SELECT DISTINCT (n.signed_at AT TIME ZONE f.time_zone)::date AS "day!",
                  n.author_name
           FROM emr.progress_note n
           JOIN core.facility f ON f.id = n.facility_id
           WHERE n.facility_id = $1 AND n.visit_id = $2 AND n.status = 'signed'
             AND n.author_profession IN ('doctor', 'specialist', 'dentist')
           ORDER BY 1, 2"#,
        facility_id,
        visit_id
    )
    .fetch_all(c)
    .await?;
    Ok(rows.into_iter().map(|r| (r.day, r.author_name)).collect())
}

// ----- emergency patients waiting for a bed ------------------------------------------

#[derive(Debug, Clone)]
pub struct PendingRow {
    pub visit_id: Uuid,
    pub patient_id: Uuid,
    pub mrn: String,
    pub patient_name: String,
    pub sex: String,
    pub payer: String,
    pub destination: Option<String>,
    pub disposition_at: OffsetDateTime,
    pub practitioner_id: Option<Uuid>,
    pub practitioner_name: Option<String>,
    pub diagnosis: Option<String>,
}

/// Emergency visits of the last `since` with the disposition "admitted"
/// that no admission came from yet, oldest first.
pub async fn pending_from_emergency(
    c: &mut PgConnection,
    facility_id: Uuid,
    since: OffsetDateTime,
) -> sqlx::Result<Vec<PendingRow>> {
    sqlx::query_as!(
        PendingRow,
        r#"SELECT v.id AS visit_id, p.id AS patient_id, p.mrn, p.full_name AS patient_name, p.sex,
                  v.payer, ea.destination, ea.disposition_at AS "disposition_at!",
                  v.practitioner_id, e.full_name AS "practitioner_name?",
                  (SELECT d.code || ' ' || d.display FROM emr.diagnosis d
                   WHERE d.visit_id = v.id AND d.kind = 'primary' AND d.removed_at IS NULL
                   LIMIT 1) AS diagnosis
           FROM emergency.arrival ea
           JOIN visit.visit v ON v.id = ea.visit_id
           JOIN patient.patient p ON p.id = v.patient_id
           LEFT JOIN core.employee e ON e.id = v.practitioner_id
           WHERE ea.facility_id = $1 AND ea.disposition = 'admitted' AND ea.disposition_at >= $2
             AND NOT EXISTS (SELECT FROM inpatient.admission a WHERE a.origin_visit_id = v.id)
             AND NOT EXISTS (SELECT FROM inpatient.admission a
                             WHERE a.patient_id = v.patient_id AND a.discharged_at IS NULL)
           ORDER BY ea.disposition_at"#,
        facility_id,
        since
    )
    .fetch_all(c)
    .await
}

/// The emergency disposition of a visit and its patient, when it is an
/// emergency arrival.
pub async fn emergency_disposition(
    c: &mut PgConnection,
    facility_id: Uuid,
    visit_id: Uuid,
) -> sqlx::Result<Option<(Uuid, Option<String>)>> {
    Ok(sqlx::query!(
        "SELECT v.patient_id, ea.disposition
         FROM emergency.arrival ea JOIN visit.visit v ON v.id = ea.visit_id
         WHERE ea.facility_id = $1 AND ea.visit_id = $2",
        facility_id,
        visit_id
    )
    .fetch_optional(c)
    .await?
    .map(|r| (r.patient_id, r.disposition)))
}
