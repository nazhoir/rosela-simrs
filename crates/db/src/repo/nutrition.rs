// SPDX-License-Identifier: AGPL-3.0-or-later
//! Nutrition for inpatients: diets, diet orders, the meal list, meals
//! served, malnutrition screening and nutrition care notes.

use sqlx::PgConnection;
use time::{Date, OffsetDateTime, Time};
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct DietRow {
    pub id: Uuid,
    pub facility_id: Uuid,
    pub code: String,
    pub name: String,
    pub kind: String,
    pub energy_kcal: Option<i32>,
    pub description: Option<String>,
    pub is_active: bool,
}

pub async fn list_diets(c: &mut PgConnection, facility_id: Uuid) -> sqlx::Result<Vec<DietRow>> {
    sqlx::query_as!(
        DietRow,
        "SELECT id, facility_id, code, name, kind, energy_kcal, description, is_active
         FROM nutrition.diet WHERE facility_id = $1 ORDER BY is_active DESC, name",
        facility_id
    )
    .fetch_all(c)
    .await
}

pub async fn get_diet(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Uuid,
) -> sqlx::Result<Option<DietRow>> {
    sqlx::query_as!(
        DietRow,
        "SELECT id, facility_id, code, name, kind, energy_kcal, description, is_active
         FROM nutrition.diet WHERE facility_id = $1 AND id = $2",
        facility_id,
        id
    )
    .fetch_optional(c)
    .await
}

pub async fn insert_diet(c: &mut PgConnection, d: &DietRow) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO nutrition.diet (id, facility_id, code, name, kind, energy_kcal, description,
                                     is_active)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
        d.id,
        d.facility_id,
        d.code,
        d.name,
        d.kind,
        d.energy_kcal,
        d.description,
        d.is_active
    )
    .execute(c)
    .await?;
    Ok(())
}

pub async fn update_diet(c: &mut PgConnection, d: &DietRow) -> sqlx::Result<()> {
    sqlx::query!(
        "UPDATE nutrition.diet SET name = $3, kind = $4, energy_kcal = $5, description = $6,
                is_active = $7
         WHERE facility_id = $1 AND id = $2",
        d.facility_id,
        d.id,
        d.name,
        d.kind,
        d.energy_kcal,
        d.description,
        d.is_active
    )
    .execute(c)
    .await?;
    Ok(())
}

// ----- orders ------------------------------------------------------------------------

pub struct NewOrder<'a> {
    pub id: Uuid,
    pub facility_id: Uuid,
    pub visit_id: Uuid,
    pub diet_id: Uuid,
    pub starts_on: Date,
    pub starts_meal: &'a str,
    pub restrictions: Option<&'a str>,
    pub note: Option<&'a str>,
    pub ordered_by: Uuid,
    pub ordered_by_name: &'a str,
}

pub async fn insert_order(c: &mut PgConnection, o: &NewOrder<'_>) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO nutrition.diet_order (id, facility_id, visit_id, diet_id, starts_on,
                starts_meal, restrictions, note, ordered_by, ordered_by_name)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)",
        o.id,
        o.facility_id,
        o.visit_id,
        o.diet_id,
        o.starts_on,
        o.starts_meal,
        o.restrictions,
        o.note,
        o.ordered_by,
        o.ordered_by_name
    )
    .execute(c)
    .await?;
    Ok(())
}

#[derive(Debug, Clone)]
pub struct OrderRow {
    pub id: Uuid,
    pub diet_id: Uuid,
    pub diet_name: String,
    pub diet_kind: String,
    pub starts_on: Date,
    pub starts_meal: String,
    pub restrictions: Option<String>,
    pub note: Option<String>,
    pub ordered_by_name: String,
    pub ordered_at: OffsetDateTime,
}

/// The diet orders of a stay, the latest start first.
pub async fn orders_of(
    c: &mut PgConnection,
    facility_id: Uuid,
    visit_id: Uuid,
) -> sqlx::Result<Vec<OrderRow>> {
    sqlx::query_as!(
        OrderRow,
        "SELECT o.id, o.diet_id, d.name AS diet_name, d.kind AS diet_kind, o.starts_on,
                o.starts_meal, o.restrictions, o.note, o.ordered_by_name, o.ordered_at
         FROM nutrition.diet_order o JOIN nutrition.diet d ON d.id = o.diet_id
         WHERE o.facility_id = $1 AND o.visit_id = $2
         ORDER BY o.starts_on DESC,
                  array_position(ARRAY['breakfast', 'lunch', 'dinner'], o.starts_meal) DESC,
                  o.ordered_at DESC",
        facility_id,
        visit_id
    )
    .fetch_all(c)
    .await
}

// ----- the meal list -----------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct MealListRow {
    pub visit_id: Uuid,
    pub mrn: String,
    pub patient_name: String,
    pub sex: String,
    pub birth_date: Date,
    pub ward_name: String,
    pub room_name: Option<String>,
    pub bed_code: Option<String>,
    pub diet_id: Option<Uuid>,
    pub diet_name: Option<String>,
    pub diet_kind: Option<String>,
    pub restrictions: Option<String>,
    pub diet_note: Option<String>,
    pub status: Option<String>,
    pub intake: Option<String>,
    pub served_at: Option<OffsetDateTime>,
    pub at_risk: Option<bool>,
}

/// Every patient in a bed on a day in the facility's time zone, with the
/// diet in force for the meal, the tray if one was recorded and the latest
/// screening result; by ward, room and bed.
pub async fn meal_list(
    c: &mut PgConnection,
    facility_id: Uuid,
    day: Date,
    meal: &str,
) -> sqlx::Result<Vec<MealListRow>> {
    sqlx::query_as!(
        MealListRow,
        r#"SELECT a.visit_id, p.mrn, p.full_name AS patient_name, p.sex, p.birth_date,
                  u.name AS ward_name, s.room_name AS "room_name?", s.bed_code AS "bed_code?",
                  o.diet_id AS "diet_id?", o.diet_name AS "diet_name?",
                  o.diet_kind AS "diet_kind?", o.restrictions AS "restrictions?",
                  o.note AS "diet_note?", m.status AS "status?", m.intake AS "intake?",
                  m.served_at AS "served_at?", sc.at_risk AS "at_risk?"
           FROM inpatient.admission a
           JOIN core.facility f ON f.id = a.facility_id
           JOIN patient.patient p ON p.id = a.patient_id
           JOIN visit.visit v ON v.id = a.visit_id
           JOIN core.unit u ON u.id = v.unit_id
           LEFT JOIN LATERAL (
               SELECT r.name AS room_name, b.code AS bed_code
               FROM inpatient.bed_stay bs
               JOIN inpatient.bed b ON b.id = bs.bed_id
               JOIN inpatient.room r ON r.id = b.room_id
               WHERE bs.visit_id = a.visit_id
               ORDER BY bs.started_at DESC LIMIT 1
           ) s ON true
           LEFT JOIN LATERAL (
               SELECT o.diet_id, d.name AS diet_name, d.kind AS diet_kind, o.restrictions, o.note
               FROM nutrition.diet_order o JOIN nutrition.diet d ON d.id = o.diet_id
               WHERE o.visit_id = a.visit_id
                 AND (o.starts_on < $2
                      OR (o.starts_on = $2
                          AND array_position(ARRAY['breakfast', 'lunch', 'dinner'], o.starts_meal)
                              <= array_position(ARRAY['breakfast', 'lunch', 'dinner'], $3)))
               ORDER BY o.starts_on DESC,
                        array_position(ARRAY['breakfast', 'lunch', 'dinner'], o.starts_meal) DESC,
                        o.ordered_at DESC
               LIMIT 1
           ) o ON true
           LEFT JOIN nutrition.meal m
                  ON m.visit_id = a.visit_id AND m.day = $2 AND m.meal = $3
           LEFT JOIN LATERAL (
               SELECT at_risk FROM nutrition.screening x
               WHERE x.visit_id = a.visit_id ORDER BY x.recorded_at DESC LIMIT 1
           ) sc ON true
           WHERE a.facility_id = $1
             AND (a.admitted_at AT TIME ZONE f.time_zone)::date <= $2
             AND (a.discharged_at IS NULL OR (a.discharged_at AT TIME ZONE f.time_zone)::date >= $2)
           ORDER BY u.name, s.room_name, s.bed_code, p.full_name"#,
        facility_id,
        day,
        meal
    )
    .fetch_all(c)
    .await
}

/// True when the stay covers the day in the facility's time zone.
pub async fn admitted_on(
    c: &mut PgConnection,
    facility_id: Uuid,
    visit_id: Uuid,
    day: Date,
) -> sqlx::Result<bool> {
    Ok(sqlx::query_scalar!(
        r#"SELECT count(*) AS "n!" FROM inpatient.admission a
           JOIN core.facility f ON f.id = a.facility_id
           WHERE a.facility_id = $1 AND a.visit_id = $2
             AND (a.admitted_at AT TIME ZONE f.time_zone)::date <= $3
             AND (a.discharged_at IS NULL OR (a.discharged_at AT TIME ZONE f.time_zone)::date >= $3)"#,
        facility_id,
        visit_id,
        day
    )
    .fetch_one(c)
    .await?
        > 0)
}

pub struct NewMeal<'a> {
    pub facility_id: Uuid,
    pub visit_id: Uuid,
    pub day: Date,
    pub meal: &'a str,
    pub diet_id: Uuid,
    pub status: &'a str,
    pub served_by: Uuid,
}

/// Records the tray of a meal, or changes it; the intake stays only while
/// the tray counts as served.
pub async fn set_meal(c: &mut PgConnection, m: &NewMeal<'_>) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO nutrition.meal (visit_id, facility_id, day, meal, diet_id, status, served_by)
         VALUES ($1, $2, $3, $4, $5, $6, $7)
         ON CONFLICT (visit_id, day, meal) DO UPDATE
         SET diet_id = EXCLUDED.diet_id, status = EXCLUDED.status,
             served_by = EXCLUDED.served_by, served_at = now(),
             intake = CASE WHEN EXCLUDED.status = 'served' THEN nutrition.meal.intake END,
             intake_at = CASE WHEN EXCLUDED.status = 'served' THEN nutrition.meal.intake_at END",
        m.visit_id,
        m.facility_id,
        m.day,
        m.meal,
        m.diet_id,
        m.status,
        m.served_by
    )
    .execute(c)
    .await?;
    Ok(())
}

/// Records how much of a served tray was eaten; false when no tray was
/// served for that meal.
pub async fn set_intake(
    c: &mut PgConnection,
    facility_id: Uuid,
    visit_id: Uuid,
    day: Date,
    meal: &str,
    intake: &str,
) -> sqlx::Result<bool> {
    let done = sqlx::query!(
        "UPDATE nutrition.meal SET intake = $5, intake_at = now()
         WHERE facility_id = $1 AND visit_id = $2 AND day = $3 AND meal = $4
           AND status = 'served'",
        facility_id,
        visit_id,
        day,
        meal,
        intake
    )
    .execute(c)
    .await?;
    Ok(done.rows_affected() == 1)
}

#[derive(Debug, Clone)]
pub struct MealRow {
    pub day: Date,
    pub meal: String,
    pub diet_name: String,
    pub status: String,
    pub intake: Option<String>,
    pub served_at: OffsetDateTime,
}

/// The trays of a stay, newest first.
pub async fn meals_of(
    c: &mut PgConnection,
    facility_id: Uuid,
    visit_id: Uuid,
) -> sqlx::Result<Vec<MealRow>> {
    sqlx::query_as!(
        MealRow,
        "SELECT m.day, m.meal, d.name AS diet_name, m.status, m.intake, m.served_at
         FROM nutrition.meal m JOIN nutrition.diet d ON d.id = m.diet_id
         WHERE m.facility_id = $1 AND m.visit_id = $2
         ORDER BY m.day DESC,
                  array_position(ARRAY['breakfast', 'lunch', 'dinner'], m.meal) DESC",
        facility_id,
        visit_id
    )
    .fetch_all(c)
    .await
}

// ----- screening and care notes ------------------------------------------------------

#[derive(Debug, Clone)]
pub struct ScreeningRow {
    pub id: Uuid,
    pub weight_loss: String,
    pub poor_appetite: bool,
    pub score: i16,
    pub at_risk: bool,
    pub note: Option<String>,
    pub recorded_by_name: String,
    pub recorded_at: OffsetDateTime,
}

pub async fn insert_screening(
    c: &mut PgConnection,
    facility_id: Uuid,
    visit_id: Uuid,
    s: &ScreeningRow,
    by: Uuid,
) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO nutrition.screening (id, facility_id, visit_id, weight_loss, poor_appetite,
                score, at_risk, note, recorded_by, recorded_by_name, recorded_at)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)",
        s.id,
        facility_id,
        visit_id,
        s.weight_loss,
        s.poor_appetite,
        s.score,
        s.at_risk,
        s.note,
        by,
        s.recorded_by_name,
        s.recorded_at
    )
    .execute(c)
    .await?;
    Ok(())
}

pub async fn screenings_of(
    c: &mut PgConnection,
    facility_id: Uuid,
    visit_id: Uuid,
) -> sqlx::Result<Vec<ScreeningRow>> {
    sqlx::query_as!(
        ScreeningRow,
        "SELECT id, weight_loss, poor_appetite, score, at_risk, note, recorded_by_name, recorded_at
         FROM nutrition.screening WHERE facility_id = $1 AND visit_id = $2
         ORDER BY recorded_at DESC",
        facility_id,
        visit_id
    )
    .fetch_all(c)
    .await
}

#[derive(Debug, Clone)]
pub struct CareNoteRow {
    pub id: Uuid,
    pub assessment: String,
    pub diagnosis: String,
    pub intervention: String,
    pub monitoring: Option<String>,
    pub author_name: String,
    pub written_at: OffsetDateTime,
}

pub async fn insert_care_note(
    c: &mut PgConnection,
    facility_id: Uuid,
    visit_id: Uuid,
    n: &CareNoteRow,
    by: Uuid,
) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO nutrition.care_note (id, facility_id, visit_id, assessment, diagnosis,
                intervention, monitoring, written_by, author_name, written_at)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)",
        n.id,
        facility_id,
        visit_id,
        n.assessment,
        n.diagnosis,
        n.intervention,
        n.monitoring,
        by,
        n.author_name,
        n.written_at
    )
    .execute(c)
    .await?;
    Ok(())
}

pub async fn care_notes_of(
    c: &mut PgConnection,
    facility_id: Uuid,
    visit_id: Uuid,
) -> sqlx::Result<Vec<CareNoteRow>> {
    sqlx::query_as!(
        CareNoteRow,
        "SELECT id, assessment, diagnosis, intervention, monitoring, author_name, written_at
         FROM nutrition.care_note WHERE facility_id = $1 AND visit_id = $2
         ORDER BY written_at DESC",
        facility_id,
        visit_id
    )
    .fetch_all(c)
    .await
}

// ----- when the kitchen serves ----------------------------------------------------------

/// The meals that have a time, as "07:00".
pub async fn meal_times(
    c: &mut PgConnection,
    facility_id: Uuid,
) -> sqlx::Result<Vec<(String, String)>> {
    let rows = sqlx::query!(
        r#"SELECT meal, to_char(serves_at, 'HH24:MI') AS "at!" FROM nutrition.meal_time
           WHERE facility_id = $1 ORDER BY serves_at"#,
        facility_id
    )
    .fetch_all(c)
    .await?;
    Ok(rows.into_iter().map(|r| (r.meal, r.at)).collect())
}

pub async fn set_meal_time(
    c: &mut PgConnection,
    facility_id: Uuid,
    meal: &str,
    at: Time,
) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO nutrition.meal_time (facility_id, meal, serves_at) VALUES ($1, $2, $3)
         ON CONFLICT (facility_id, meal) DO UPDATE SET serves_at = EXCLUDED.serves_at",
        facility_id,
        meal,
        at
    )
    .execute(c)
    .await?;
    Ok(())
}
