// SPDX-License-Identifier: AGPL-3.0-or-later
//! Attendance cards, attendance machines and what they record.

use sqlx::PgConnection;
use time::{Date, OffsetDateTime, PrimitiveDateTime};
use uuid::Uuid;

// ----- who is who -------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct IdentityRow {
    pub employee_id: Uuid,
    pub employee_number: String,
    pub full_name: String,
    pub profession: Option<String>,
    pub card_code: Option<String>,
    pub machine_pin: Option<String>,
}

pub async fn identities(
    c: &mut PgConnection,
    facility_id: Uuid,
    employee_id: Option<Uuid>,
) -> sqlx::Result<Vec<IdentityRow>> {
    sqlx::query_as!(
        IdentityRow,
        r#"SELECT e.id AS employee_id, e.employee_number, e.full_name, e.profession AS "profession?",
                  i.card_code AS "card_code?", i.machine_pin AS "machine_pin?"
           FROM core.employee e LEFT JOIN hr.clock_identity i ON i.employee_id = e.id
           WHERE e.facility_id = $1 AND e.is_active AND ($2::uuid IS NULL OR e.id = $2)
           ORDER BY e.full_name"#,
        facility_id,
        employee_id
    )
    .fetch_all(c)
    .await
}

pub async fn save_identity(
    c: &mut PgConnection,
    facility_id: Uuid,
    employee_id: Uuid,
    (card_code, machine_pin): (Option<&str>, Option<&str>),
    by: Uuid,
) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO hr.clock_identity (employee_id, facility_id, card_code, machine_pin, updated_by)
         VALUES ($1, $2, $3, $4, $5)
         ON CONFLICT (employee_id) DO UPDATE SET card_code = EXCLUDED.card_code,
             machine_pin = EXCLUDED.machine_pin, updated_at = now(), updated_by = EXCLUDED.updated_by",
        employee_id,
        facility_id,
        card_code,
        machine_pin,
        by
    )
    .execute(c)
    .await?;
    Ok(())
}

/// The employee who carries a card, if still working here.
pub async fn card_holder(
    c: &mut PgConnection,
    facility_id: Uuid,
    card_code: &str,
) -> sqlx::Result<Option<(Uuid, String)>> {
    let row = sqlx::query!(
        "SELECT e.id, e.full_name FROM hr.clock_identity i JOIN core.employee e ON e.id = i.employee_id
         WHERE i.facility_id = $1 AND i.card_code = $2 AND e.is_active",
        facility_id,
        card_code
    )
    .fetch_optional(c)
    .await?;
    Ok(row.map(|r| (r.id, r.full_name)))
}

// ----- machines -----------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct MachineRow {
    pub id: Uuid,
    pub facility_id: Uuid,
    pub name: String,
    pub serial_number: String,
    pub network: Option<String>,
    pub since: Date,
    pub is_active: bool,
    pub last_stamp: Option<String>,
    pub last_seen_at: Option<OffsetDateTime>,
}

pub async fn machines(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Option<Uuid>,
) -> sqlx::Result<Vec<MachineRow>> {
    sqlx::query_as!(
        MachineRow,
        r#"SELECT id, facility_id, name, serial_number, network::text AS "network?", since, is_active,
                  last_stamp, last_seen_at
           FROM hr.clock_machine WHERE facility_id = $1 AND ($2::uuid IS NULL OR id = $2)
           ORDER BY name"#,
        facility_id,
        id
    )
    .fetch_all(c)
    .await
}

/// The machine behind a serial number, when it is in use and sends from
/// where it should. Notes that it was seen.
pub async fn seen_machine(
    c: &mut PgConnection,
    serial_number: &str,
    ip: Option<&str>,
) -> sqlx::Result<Option<MachineRow>> {
    sqlx::query_as!(
        MachineRow,
        r#"UPDATE hr.clock_machine m SET last_seen_at = now()
           FROM core.facility f
           WHERE m.serial_number = $1 AND m.is_active AND f.id = m.facility_id AND f.is_active
             AND (m.network IS NULL OR ($2::text)::inet <<= m.network)
           RETURNING m.id, m.facility_id, m.name, m.serial_number, m.network::text AS "network?",
                     m.since, m.is_active, m.last_stamp, m.last_seen_at"#,
        serial_number,
        ip
    )
    .fetch_optional(c)
    .await
}

pub async fn save_machine(c: &mut PgConnection, m: &MachineRow, by: Uuid) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO hr.clock_machine (id, facility_id, name, serial_number, network, since, is_active,
                created_by)
         VALUES ($1, $2, $3, $4, ($5::text)::inet, $6, $7, $8)
         ON CONFLICT (id) DO UPDATE SET name = EXCLUDED.name, serial_number = EXCLUDED.serial_number,
             network = EXCLUDED.network, since = EXCLUDED.since, is_active = EXCLUDED.is_active,
             -- Another machine, or older records wanted: it starts over.
             last_stamp = CASE WHEN clock_machine.serial_number = EXCLUDED.serial_number
                                AND clock_machine.since <= EXCLUDED.since
                               THEN clock_machine.last_stamp END",
        m.id,
        m.facility_id,
        m.name,
        m.serial_number,
        m.network,
        m.since,
        m.is_active,
        by
    )
    .execute(c)
    .await?;
    Ok(())
}

pub async fn set_stamp(c: &mut PgConnection, machine_id: Uuid, stamp: &str) -> sqlx::Result<()> {
    sqlx::query!(
        "UPDATE hr.clock_machine SET last_stamp = $2 WHERE id = $1",
        machine_id,
        stamp
    )
    .execute(c)
    .await?;
    Ok(())
}

/// Hours ahead of UTC on a facility's clocks.
pub async fn utc_offset(c: &mut PgConnection, facility_id: Uuid) -> sqlx::Result<i32> {
    sqlx::query_scalar!(
        r#"SELECT (extract(epoch FROM (now() AT TIME ZONE time_zone) - (now() AT TIME ZONE 'UTC'))
                   / 3600)::int AS "hours!"
           FROM core.facility WHERE id = $1"#,
        facility_id
    )
    .fetch_one(c)
    .await
}

// ----- punches ------------------------------------------------------------------

/// Keeps what a machine recorded, once each. Times are on the facility's
/// clock. Leaves out what is from before the machine counts here, and what
/// lies in the future, which a machine with a wrong clock sends.
pub async fn add_machine_punches(
    c: &mut PgConnection,
    m: &MachineRow,
    pins: &[String],
    at: &[PrimitiveDateTime],
) -> sqlx::Result<u64> {
    let done = sqlx::query!(
        "INSERT INTO hr.punch (id, facility_id, source, machine_id, pin, employee_id, punched_at)
         SELECT gen_random_uuid(), f.id, 'machine', $2, t.pin, i.employee_id, t.at AT TIME ZONE f.time_zone
         FROM unnest($3::text[], $4::timestamp[]) AS t (pin, at)
         JOIN core.facility f ON f.id = $1
         LEFT JOIN hr.clock_identity i ON i.facility_id = f.id AND i.machine_pin = t.pin
         WHERE t.at >= $5::date AND t.at AT TIME ZONE f.time_zone < now() + interval '1 hour'
         ON CONFLICT (machine_id, pin, punched_at) DO NOTHING",
        m.facility_id,
        m.id,
        pins,
        at,
        m.since
    )
    .execute(c)
    .await?;
    Ok(done.rows_affected())
}

pub async fn add_card_punch(
    c: &mut PgConnection,
    facility_id: Uuid,
    device_id: Uuid,
    employee_id: Uuid,
    at: OffsetDateTime,
) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO hr.punch (id, facility_id, source, device_id, employee_id, punched_at)
         VALUES (gen_random_uuid(), $1, 'card', $2, $3, $4)",
        facility_id,
        device_id,
        employee_id,
        at
    )
    .execute(c)
    .await?;
    Ok(())
}

/// The latest scan of an employee, with the day it went to.
pub async fn last_punch(
    c: &mut PgConnection,
    facility_id: Uuid,
    employee_id: Uuid,
) -> sqlx::Result<Option<(OffsetDateTime, Option<Date>)>> {
    let row = sqlx::query!(
        "SELECT punched_at, day FROM hr.punch WHERE facility_id = $1 AND employee_id = $2
         ORDER BY punched_at DESC LIMIT 1",
        facility_id,
        employee_id
    )
    .fetch_optional(c)
    .await?;
    Ok(row.map(|r| (r.punched_at, r.day)))
}

/// Gives the scans under a number that nobody had to its owner.
pub async fn claim_pin(
    c: &mut PgConnection,
    facility_id: Uuid,
    pin: &str,
    employee_id: Uuid,
) -> sqlx::Result<u64> {
    let done = sqlx::query!(
        "UPDATE hr.punch SET employee_id = $3
         WHERE facility_id = $1 AND pin = $2 AND employee_id IS NULL",
        facility_id,
        pin,
        employee_id
    )
    .execute(c)
    .await?;
    Ok(done.rows_affected())
}

#[derive(Debug, Clone, Copy)]
pub struct OpenPunch {
    pub id: Uuid,
    pub employee_id: Uuid,
    pub at: OffsetDateTime,
    /// On the facility's calendar.
    pub today: Date,
}

/// One at a time per facility until the transaction ends. Two machines that
/// send at once would otherwise work out the same day without each other's
/// scans.
pub async fn lock_settling(c: &mut PgConnection, facility_id: Uuid) -> sqlx::Result<()> {
    sqlx::query!(
        "SELECT 1 AS locked FROM (SELECT pg_advisory_xact_lock(hashtextextended(
             'hr.punch:' || ($1::uuid)::text, 0))) AS l",
        facility_id
    )
    .fetch_one(c)
    .await?;
    Ok(())
}

/// Scans nobody looked at yet, oldest first, of everyone or of one employee.
pub async fn open_punches(
    c: &mut PgConnection,
    facility_id: Uuid,
    employee_id: Option<Uuid>,
    limit: i64,
) -> sqlx::Result<Vec<OpenPunch>> {
    sqlx::query_as!(
        OpenPunch,
        r#"SELECT p.id, p.employee_id AS "employee_id!", p.punched_at AS at,
                  (p.punched_at AT TIME ZONE f.time_zone)::date AS "today!"
           FROM hr.punch p JOIN core.facility f ON f.id = p.facility_id
           WHERE p.facility_id = $1 AND NOT p.settled AND p.employee_id IS NOT NULL
             AND ($2::uuid IS NULL OR p.employee_id = $2)
           ORDER BY p.punched_at, p.id LIMIT $3"#,
        facility_id,
        employee_id,
        limit
    )
    .fetch_all(c)
    .await
}

#[derive(Debug, Clone, Copy)]
pub struct DutyRow {
    pub day: Date,
    pub starts_at: OffsetDateTime,
    pub ends_at: OffsetDateTime,
}

/// The shifts of an employee on a day and the days beside it.
pub async fn duties_around(
    c: &mut PgConnection,
    employee_id: Uuid,
    day: Date,
) -> sqlx::Result<Vec<DutyRow>> {
    sqlx::query_as!(
        DutyRow,
        r#"SELECT r.day, (r.day + s.starts_at) AT TIME ZONE f.time_zone AS "starts_at!",
                  (r.day + s.ends_at + CASE WHEN s.ends_at <= s.starts_at THEN interval '1 day'
                                            ELSE interval '0' END) AT TIME ZONE f.time_zone AS "ends_at!"
           FROM hr.roster r JOIN hr.shift s ON s.id = r.shift_id
           JOIN core.facility f ON f.id = r.facility_id
           WHERE r.employee_id = $1 AND r.day BETWEEN $2::date - 1 AND $2::date + 1"#,
        employee_id,
        day
    )
    .fetch_all(c)
    .await
}

/// An attendance without a shift that began after noon on the day before.
pub async fn evening_before(
    c: &mut PgConnection,
    employee_id: Uuid,
    day: Date,
) -> sqlx::Result<Option<(OffsetDateTime, Option<OffsetDateTime>)>> {
    let row = sqlx::query!(
        "SELECT a.clock_in_at, a.clock_out_at FROM hr.attendance a
         JOIN core.facility f ON f.id = a.facility_id
         WHERE a.employee_id = $1 AND a.day = $2::date - 1 AND a.shift_id IS NULL
           AND (a.clock_in_at AT TIME ZONE f.time_zone)::time >= time '14:00'",
        employee_id,
        day
    )
    .fetch_optional(c)
    .await?;
    Ok(row.map(|r| (r.clock_in_at, r.clock_out_at)))
}

pub async fn settle_punch(c: &mut PgConnection, id: Uuid, day: Option<Date>) -> sqlx::Result<()> {
    sqlx::query!(
        "UPDATE hr.punch SET settled = true, day = $2 WHERE id = $1",
        id,
        day
    )
    .execute(c)
    .await?;
    Ok(())
}

/// Works out the attendance of a day from all its scans: in at the first,
/// out at the last. Times that were there already only widen it, and what HR
/// corrected stays.
pub async fn apply_day(
    c: &mut PgConnection,
    facility_id: Uuid,
    employee_id: Uuid,
    day: Date,
    repeat_minutes: i32,
) -> sqlx::Result<()> {
    sqlx::query!(
        "WITH seen AS (
             SELECT min(punched_at) AS first, max(punched_at) AS last,
                    (array_agg(source ORDER BY punched_at))[1] AS source
             FROM hr.punch WHERE employee_id = $2 AND day = $3
             HAVING count(*) > 0),
         times AS (
             SELECT coalesce(a.shift_id, r.shift_id) AS shift_id, s.source,
                    least(a.clock_in_at, s.first) AS clock_in,
                    greatest(a.clock_out_at, CASE
                        WHEN s.last >= least(a.clock_in_at, s.first) + make_interval(mins => $4)
                        THEN s.last END) AS clock_out
             FROM seen s
             LEFT JOIN hr.attendance a ON a.employee_id = $2 AND a.day = $3
             LEFT JOIN hr.roster r ON r.employee_id = $2 AND r.day = $3)
         INSERT INTO hr.attendance (id, facility_id, employee_id, day, shift_id, clock_in_at,
                clock_out_at, late_minutes, early_minutes, source)
         SELECT gen_random_uuid(), $1, $2, $3, t.shift_id, t.clock_in, t.clock_out,
                hr.late_minutes(t.shift_id, $1, $3, t.clock_in),
                hr.early_minutes(t.shift_id, $1, $3, t.clock_out), t.source
         FROM times t
         ON CONFLICT (employee_id, day) DO UPDATE SET clock_in_at = EXCLUDED.clock_in_at,
             clock_out_at = EXCLUDED.clock_out_at, shift_id = EXCLUDED.shift_id,
             late_minutes = EXCLUDED.late_minutes, early_minutes = EXCLUDED.early_minutes
             WHERE attendance.corrected_by IS NULL",
        facility_id,
        employee_id,
        day,
        repeat_minutes
    )
    .execute(c)
    .await?;
    Ok(())
}

#[derive(Debug, Clone)]
pub struct PunchRow {
    pub id: Uuid,
    pub employee_name: Option<String>,
    pub pin: Option<String>,
    pub source: String,
    pub place: String,
    pub punched_at: OffsetDateTime,
    pub day: Option<Date>,
}

/// The scans of a period, or only those HR has to look at.
pub async fn punches(
    c: &mut PgConnection,
    facility_id: Uuid,
    (from, to): (Date, Date),
    open_only: bool,
) -> sqlx::Result<Vec<PunchRow>> {
    sqlx::query_as!(
        PunchRow,
        r#"SELECT p.id, e.full_name AS "employee_name?", p.pin, p.source,
                  coalesce(m.name, d.name, '') AS "place!", p.punched_at, p.day
           FROM hr.punch p
           JOIN core.facility f ON f.id = p.facility_id
           LEFT JOIN core.employee e ON e.id = p.employee_id
           LEFT JOIN hr.clock_machine m ON m.id = p.machine_id
           LEFT JOIN iam.device d ON d.id = p.device_id
           WHERE p.facility_id = $1
             AND (p.punched_at AT TIME ZONE f.time_zone)::date BETWEEN $2 AND $3
             AND (NOT $4 OR p.day IS NULL)
           ORDER BY p.punched_at DESC LIMIT 1000"#,
        facility_id,
        from,
        to,
        open_only
    )
    .fetch_all(c)
    .await
}

#[derive(Debug, Clone)]
pub struct UnknownPinRow {
    pub pin: String,
    pub punches: i64,
    pub last_at: OffsetDateTime,
}

pub async fn unknown_pins(
    c: &mut PgConnection,
    facility_id: Uuid,
) -> sqlx::Result<Vec<UnknownPinRow>> {
    sqlx::query_as!(
        UnknownPinRow,
        r#"SELECT pin AS "pin!", count(*) AS "punches!", max(punched_at) AS "last_at!"
           FROM hr.punch WHERE facility_id = $1 AND employee_id IS NULL
           GROUP BY pin ORDER BY max(punched_at) DESC LIMIT 200"#,
        facility_id
    )
    .fetch_all(c)
    .await
}
