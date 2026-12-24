// SPDX-License-Identifier: AGPL-3.0-or-later
//! Human resources: settings, shifts, the duty roster, attendance and
//! leave. Times of day are the facility's local time; lateness is worked
//! out in the database with the facility's time zone.

use sqlx::PgConnection;
use time::{Date, OffsetDateTime, Time};
use uuid::Uuid;

pub async fn annual_leave_days(c: &mut PgConnection, facility_id: Uuid) -> sqlx::Result<i32> {
    Ok(sqlx::query_scalar!(
        "SELECT annual_leave_days FROM hr.setting WHERE facility_id = $1",
        facility_id
    )
    .fetch_optional(c)
    .await?
    .unwrap_or(12))
}

pub async fn set_annual_leave_days(
    c: &mut PgConnection,
    facility_id: Uuid,
    days: i32,
    by: Uuid,
) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO hr.setting (facility_id, annual_leave_days, updated_by) VALUES ($1, $2, $3)
         ON CONFLICT (facility_id) DO UPDATE SET annual_leave_days = EXCLUDED.annual_leave_days,
             updated_by = EXCLUDED.updated_by, updated_at = now()",
        facility_id,
        days,
        by
    )
    .execute(c)
    .await?;
    Ok(())
}

#[derive(Debug, Clone)]
pub struct ShiftRow {
    pub id: Uuid,
    pub facility_id: Uuid,
    pub code: String,
    pub name: String,
    pub starts_at: Time,
    pub ends_at: Time,
    pub grace_minutes: i32,
    pub is_active: bool,
}

pub async fn shifts(c: &mut PgConnection, facility_id: Uuid) -> sqlx::Result<Vec<ShiftRow>> {
    sqlx::query_as!(
        ShiftRow,
        "SELECT id, facility_id, code, name, starts_at, ends_at, grace_minutes, is_active
         FROM hr.shift WHERE facility_id = $1 ORDER BY starts_at, code",
        facility_id
    )
    .fetch_all(c)
    .await
}

pub async fn get_shift(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Uuid,
) -> sqlx::Result<Option<ShiftRow>> {
    sqlx::query_as!(
        ShiftRow,
        "SELECT id, facility_id, code, name, starts_at, ends_at, grace_minutes, is_active
         FROM hr.shift WHERE facility_id = $1 AND id = $2",
        facility_id,
        id
    )
    .fetch_optional(c)
    .await
}

/// Inserts or updates a shift; false when the code is taken by another.
pub async fn save_shift(c: &mut PgConnection, s: &ShiftRow) -> sqlx::Result<bool> {
    let done = sqlx::query!(
        "INSERT INTO hr.shift (id, facility_id, code, name, starts_at, ends_at, grace_minutes,
                is_active)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
         ON CONFLICT (id) DO UPDATE SET code = EXCLUDED.code, name = EXCLUDED.name,
             starts_at = EXCLUDED.starts_at, ends_at = EXCLUDED.ends_at,
             grace_minutes = EXCLUDED.grace_minutes, is_active = EXCLUDED.is_active
         WHERE NOT EXISTS (SELECT 1 FROM hr.shift o
                           WHERE o.facility_id = EXCLUDED.facility_id
                             AND o.code = EXCLUDED.code AND o.id <> EXCLUDED.id)",
        s.id,
        s.facility_id,
        s.code,
        s.name,
        s.starts_at,
        s.ends_at,
        s.grace_minutes,
        s.is_active
    )
    .execute(c)
    .await;
    match done {
        Ok(r) => Ok(r.rows_affected() == 1),
        Err(sqlx::Error::Database(e)) if e.is_unique_violation() => Ok(false),
        Err(e) => Err(e),
    }
}

#[derive(Debug, Clone)]
pub struct EmployeeRow {
    pub id: Uuid,
    pub employee_number: String,
    pub full_name: String,
    pub profession: String,
}

pub async fn active_employees(
    c: &mut PgConnection,
    facility_id: Uuid,
) -> sqlx::Result<Vec<EmployeeRow>> {
    sqlx::query_as!(
        EmployeeRow,
        "SELECT id, employee_number, full_name, profession FROM core.employee
         WHERE facility_id = $1 AND is_active ORDER BY full_name",
        facility_id
    )
    .fetch_all(c)
    .await
}

pub async fn employee(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Uuid,
) -> sqlx::Result<Option<EmployeeRow>> {
    sqlx::query_as!(
        EmployeeRow,
        "SELECT id, employee_number, full_name, profession FROM core.employee
         WHERE facility_id = $1 AND id = $2 AND is_active",
        facility_id,
        id
    )
    .fetch_optional(c)
    .await
}

#[derive(Debug, Clone)]
pub struct RosterRow {
    pub employee_id: Uuid,
    pub day: Date,
    pub shift_id: Uuid,
}

pub async fn roster(
    c: &mut PgConnection,
    facility_id: Uuid,
    from: Date,
    to: Date,
    employee_id: Option<Uuid>,
) -> sqlx::Result<Vec<RosterRow>> {
    sqlx::query_as!(
        RosterRow,
        "SELECT employee_id, day, shift_id FROM hr.roster
         WHERE facility_id = $1 AND day BETWEEN $2 AND $3
           AND ($4::uuid IS NULL OR employee_id = $4)
         ORDER BY day",
        facility_id,
        from,
        to,
        employee_id
    )
    .fetch_all(c)
    .await
}

pub async fn set_roster(
    c: &mut PgConnection,
    facility_id: Uuid,
    employee_id: Uuid,
    day: Date,
    shift_id: Option<Uuid>,
    by: Uuid,
) -> sqlx::Result<()> {
    match shift_id {
        Some(shift) => {
            sqlx::query!(
                "INSERT INTO hr.roster (facility_id, employee_id, day, shift_id, updated_by)
                 VALUES ($1, $2, $3, $4, $5)
                 ON CONFLICT (employee_id, day) DO UPDATE SET shift_id = EXCLUDED.shift_id,
                     updated_by = EXCLUDED.updated_by, updated_at = now()",
                facility_id,
                employee_id,
                day,
                shift,
                by
            )
            .execute(c)
            .await?;
        }
        None => {
            sqlx::query!(
                "DELETE FROM hr.roster WHERE facility_id = $1 AND employee_id = $2 AND day = $3",
                facility_id,
                employee_id,
                day
            )
            .execute(c)
            .await?;
        }
    }
    Ok(())
}

#[derive(Debug, Clone)]
pub struct AttendanceRow {
    pub id: Uuid,
    pub employee_id: Uuid,
    pub employee_name: String,
    pub day: Date,
    pub shift_id: Option<Uuid>,
    pub shift_code: Option<String>,
    pub clock_in_at: OffsetDateTime,
    pub clock_out_at: Option<OffsetDateTime>,
    pub late_minutes: i32,
    pub early_minutes: i32,
    pub source: String,
    pub note: Option<String>,
    pub correction: Option<String>,
}

pub async fn attendance(
    c: &mut PgConnection,
    facility_id: Uuid,
    from: Date,
    to: Date,
    employee_id: Option<Uuid>,
) -> sqlx::Result<Vec<AttendanceRow>> {
    sqlx::query_as!(
        AttendanceRow,
        r#"SELECT a.id, a.employee_id, e.full_name AS employee_name, a.day, a.shift_id,
                  s.code AS "shift_code?", a.clock_in_at, a.clock_out_at, a.late_minutes,
                  a.early_minutes, a.source, a.note, a.correction
           FROM hr.attendance a
           JOIN core.employee e ON e.id = a.employee_id
           LEFT JOIN hr.shift s ON s.id = a.shift_id
           WHERE a.facility_id = $1 AND a.day BETWEEN $2 AND $3
             AND ($4::uuid IS NULL OR a.employee_id = $4)
           ORDER BY a.day DESC, e.full_name"#,
        facility_id,
        from,
        to,
        employee_id
    )
    .fetch_all(c)
    .await
}

pub async fn get_attendance(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Uuid,
) -> sqlx::Result<Option<AttendanceRow>> {
    sqlx::query_as!(
        AttendanceRow,
        r#"SELECT a.id, a.employee_id, e.full_name AS employee_name, a.day, a.shift_id,
                  s.code AS "shift_code?", a.clock_in_at, a.clock_out_at, a.late_minutes,
                  a.early_minutes, a.source, a.note, a.correction
           FROM hr.attendance a
           JOIN core.employee e ON e.id = a.employee_id
           LEFT JOIN hr.shift s ON s.id = a.shift_id
           WHERE a.facility_id = $1 AND a.id = $2"#,
        facility_id,
        id
    )
    .fetch_optional(c)
    .await
}

/// The attendance an employee has not clocked out of yet.
pub async fn open_attendance(
    c: &mut PgConnection,
    facility_id: Uuid,
    employee_id: Uuid,
) -> sqlx::Result<Option<Uuid>> {
    sqlx::query_scalar!(
        "SELECT id FROM hr.attendance
         WHERE facility_id = $1 AND employee_id = $2 AND clock_out_at IS NULL",
        facility_id,
        employee_id
    )
    .fetch_optional(c)
    .await
}

/// Clocks in now for the day, with the rostered shift and how late that
/// is. False when the employee already has an attendance for the day.
pub async fn clock_in(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Uuid,
    employee_id: Uuid,
    day: Date,
    source: &str,
    note: Option<&str>,
) -> sqlx::Result<bool> {
    let done = sqlx::query!(
        "INSERT INTO hr.attendance (id, facility_id, employee_id, day, shift_id, clock_in_at,
                late_minutes, source, note)
         SELECT $1, $2, $3, $4, s.id, now(),
                COALESCE(GREATEST(0, floor(extract(epoch FROM
                    now() - (($4::date + s.starts_at) AT TIME ZONE f.time_zone)) / 60)::int
                    - s.grace_minutes), 0),
                $5, $6
         FROM core.facility f
         LEFT JOIN hr.roster r ON r.employee_id = $3 AND r.day = $4
         LEFT JOIN hr.shift s ON s.id = r.shift_id
         WHERE f.id = $2
         ON CONFLICT (employee_id, day) DO NOTHING",
        id,
        facility_id,
        employee_id,
        day,
        source,
        note
    )
    .execute(c)
    .await?;
    Ok(done.rows_affected() == 1)
}

/// Sets the times of an attendance, now for a clock-out, and works out
/// how late and how early they were against its shift.
pub async fn set_times(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Uuid,
    clock_in_at: Option<OffsetDateTime>,
    clock_out_at: Option<OffsetDateTime>,
    correction: Option<(&str, Uuid)>,
) -> sqlx::Result<bool> {
    let (reason, by) = correction.unzip();
    let done = sqlx::query!(
        "UPDATE hr.attendance a SET
             clock_in_at = COALESCE($3, a.clock_in_at),
             clock_out_at = COALESCE($4, now()),
             late_minutes = COALESCE((SELECT GREATEST(0, floor(extract(epoch FROM
                 COALESCE($3, a.clock_in_at) - ((a.day + s.starts_at) AT TIME ZONE f.time_zone))
                 / 60)::int - s.grace_minutes)
                 FROM hr.shift s, core.facility f WHERE s.id = a.shift_id AND f.id = a.facility_id), 0),
             early_minutes = COALESCE((SELECT GREATEST(0, ceil(extract(epoch FROM
                 ((a.day + s.ends_at + CASE WHEN s.ends_at <= s.starts_at THEN interval '1 day'
                                            ELSE interval '0' END) AT TIME ZONE f.time_zone)
                 - COALESCE($4, now())) / 60)::int)
                 FROM hr.shift s, core.facility f WHERE s.id = a.shift_id AND f.id = a.facility_id), 0),
             correction = COALESCE($5, a.correction),
             corrected_by = COALESCE($6, a.corrected_by)
         WHERE a.facility_id = $1 AND a.id = $2
           AND COALESCE($4, now()) >= COALESCE($3, a.clock_in_at)",
        facility_id,
        id,
        clock_in_at,
        clock_out_at,
        reason,
        by
    )
    .execute(c)
    .await?;
    Ok(done.rows_affected() == 1)
}

#[derive(Debug, Clone)]
pub struct LeaveRow {
    pub id: Uuid,
    pub employee_id: Uuid,
    pub employee_name: String,
    pub kind: String,
    pub first_day: Date,
    pub last_day: Date,
    pub days: i32,
    pub reason: String,
    pub status: String,
    pub requested_at: OffsetDateTime,
    pub decided_by_name: Option<String>,
    pub decided_at: Option<OffsetDateTime>,
    pub decision_note: Option<String>,
}

pub struct NewLeave<'a> {
    pub id: Uuid,
    pub facility_id: Uuid,
    pub employee_id: Uuid,
    pub kind: &'a str,
    pub first_day: Date,
    pub last_day: Date,
    pub days: i32,
    pub reason: &'a str,
    pub requested_by: Uuid,
}

pub async fn insert_leave(c: &mut PgConnection, l: &NewLeave<'_>) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO hr.leave_request (id, facility_id, employee_id, kind, first_day, last_day,
                days, reason, requested_by)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)",
        l.id,
        l.facility_id,
        l.employee_id,
        l.kind,
        l.first_day,
        l.last_day,
        l.days,
        l.reason,
        l.requested_by
    )
    .execute(c)
    .await?;
    Ok(())
}

/// Leave requests, newest first, by status and employee.
pub async fn leaves(
    c: &mut PgConnection,
    facility_id: Uuid,
    status: Option<&str>,
    employee_id: Option<Uuid>,
) -> sqlx::Result<Vec<LeaveRow>> {
    sqlx::query_as!(
        LeaveRow,
        r#"SELECT l.id, l.employee_id, e.full_name AS employee_name, l.kind, l.first_day,
                  l.last_day, l.days, l.reason, l.status, l.requested_at,
                  u.display_name AS "decided_by_name?", l.decided_at, l.decision_note
           FROM hr.leave_request l
           JOIN core.employee e ON e.id = l.employee_id
           LEFT JOIN iam.user_account u ON u.id = l.decided_by
           WHERE l.facility_id = $1 AND ($2::text IS NULL OR l.status = $2)
             AND ($3::uuid IS NULL OR l.employee_id = $3)
           ORDER BY l.first_day DESC, l.requested_at DESC
           LIMIT 300"#,
        facility_id,
        status,
        employee_id
    )
    .fetch_all(c)
    .await
}

pub async fn get_leave(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Uuid,
) -> sqlx::Result<Option<LeaveRow>> {
    sqlx::query_as!(
        LeaveRow,
        r#"SELECT l.id, l.employee_id, e.full_name AS employee_name, l.kind, l.first_day,
                  l.last_day, l.days, l.reason, l.status, l.requested_at,
                  u.display_name AS "decided_by_name?", l.decided_at, l.decision_note
           FROM hr.leave_request l
           JOIN core.employee e ON e.id = l.employee_id
           LEFT JOIN iam.user_account u ON u.id = l.decided_by
           WHERE l.facility_id = $1 AND l.id = $2"#,
        facility_id,
        id
    )
    .fetch_optional(c)
    .await
}

/// True when the employee has pending or approved leave overlapping the
/// days.
pub async fn leave_overlaps(
    c: &mut PgConnection,
    employee_id: Uuid,
    first: Date,
    last: Date,
) -> sqlx::Result<bool> {
    sqlx::query_scalar!(
        r#"SELECT EXISTS (SELECT 1 FROM hr.leave_request
                          WHERE employee_id = $1 AND status IN ('pending', 'approved')
                            AND first_day <= $3 AND last_day >= $2) AS "x!""#,
        employee_id,
        first,
        last
    )
    .fetch_one(c)
    .await
}

/// Days of annual leave approved or pending in a year (by first day).
pub async fn annual_used(
    c: &mut PgConnection,
    employee_id: Uuid,
    year: i32,
) -> sqlx::Result<(i64, i64)> {
    let r = sqlx::query!(
        r#"SELECT COALESCE(sum(days) FILTER (WHERE status = 'approved'), 0) AS "approved!",
                  COALESCE(sum(days) FILTER (WHERE status = 'pending'), 0) AS "pending!"
           FROM hr.leave_request
           WHERE employee_id = $1 AND kind = 'annual'
             AND extract(year FROM first_day)::int = $2"#,
        employee_id,
        year
    )
    .fetch_one(c)
    .await?;
    Ok((r.approved, r.pending))
}

pub async fn set_leave_status(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Uuid,
    from: &str,
    to: &str,
    by: Option<Uuid>,
    note: Option<&str>,
) -> sqlx::Result<bool> {
    let done = sqlx::query!(
        "UPDATE hr.leave_request SET status = $4,
                decided_by = CASE WHEN $4 IN ('approved', 'rejected') THEN $5::uuid END,
                decided_at = CASE WHEN $4 IN ('approved', 'rejected') THEN now() END,
                decision_note = COALESCE($6, decision_note)
         WHERE facility_id = $1 AND id = $2 AND status = $3",
        facility_id,
        id,
        from,
        to,
        by,
        note
    )
    .execute(c)
    .await?;
    Ok(done.rows_affected() == 1)
}

/// Approved leave overlapping the period.
pub async fn approved_leave(
    c: &mut PgConnection,
    facility_id: Uuid,
    from: Date,
    to: Date,
) -> sqlx::Result<Vec<(Uuid, String, Date, Date)>> {
    let rows = sqlx::query!(
        "SELECT employee_id, kind, first_day, last_day FROM hr.leave_request
         WHERE facility_id = $1 AND status = 'approved' AND first_day <= $3 AND last_day >= $2",
        facility_id,
        from,
        to
    )
    .fetch_all(c)
    .await?;
    Ok(rows
        .into_iter()
        .map(|r| (r.employee_id, r.kind, r.first_day, r.last_day))
        .collect())
}
