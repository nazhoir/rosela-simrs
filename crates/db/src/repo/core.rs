// SPDX-License-Identifier: AGPL-3.0-or-later
//! Facilities, units, employees and tariffs. Every query on facility-owned
//! data takes the facility ID, so one facility can never read another's rows.

use rust_decimal::Decimal;
use sqlx::PgConnection;
use time::OffsetDateTime;
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct FacilityRow {
    pub id: Uuid,
    pub code: String,
    pub name: String,
    pub kind: String,
    pub regency: Option<String>,
    pub province: Option<String>,
    pub address: Option<String>,
    pub phone: Option<String>,
    pub email: Option<String>,
    pub time_zone: String,
    pub is_active: bool,
    pub created_at: OffsetDateTime,
}

pub struct NewFacility<'a> {
    pub id: Uuid,
    pub code: &'a str,
    pub name: &'a str,
    pub kind: &'a str,
    pub regency: Option<&'a str>,
    pub province: Option<&'a str>,
    pub time_zone: &'a str,
}

pub async fn insert_facility(c: &mut PgConnection, f: &NewFacility<'_>) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO core.facility (id, code, name, kind, regency, province, time_zone)
         VALUES ($1, $2, $3, $4, $5, $6, $7)",
        f.id,
        f.code,
        f.name,
        f.kind,
        f.regency,
        f.province,
        f.time_zone
    )
    .execute(c)
    .await?;
    Ok(())
}

pub async fn get_facility(c: &mut PgConnection, id: Uuid) -> sqlx::Result<Option<FacilityRow>> {
    sqlx::query_as!(
        FacilityRow,
        "SELECT id, code, name, kind, regency, province, address, phone, email,
                time_zone, is_active, created_at
         FROM core.facility WHERE id = $1",
        id
    )
    .fetch_optional(c)
    .await
}

/// Facilities where the user holds at least one role.
pub async fn list_facilities_for_user(
    c: &mut PgConnection,
    user_id: Uuid,
) -> sqlx::Result<Vec<FacilityRow>> {
    sqlx::query_as!(
        FacilityRow,
        "SELECT DISTINCT f.id, f.code, f.name, f.kind, f.regency, f.province, f.address, f.phone, f.email,
                f.time_zone,
                f.is_active, f.created_at
         FROM core.facility f
         JOIN iam.user_role ur ON ur.facility_id = f.id
         WHERE ur.user_id = $1
         ORDER BY f.name",
        user_id
    )
    .fetch_all(c)
    .await
}

/// Every active facility of the installation (system scope).
pub async fn list_active_ids(c: &mut PgConnection) -> sqlx::Result<Vec<Uuid>> {
    sqlx::query_scalar!("SELECT id FROM core.facility WHERE is_active ORDER BY id")
        .fetch_all(c)
        .await
}

/// Changes the name and the letterhead of a facility.
pub async fn set_identity(c: &mut PgConnection, f: &FacilityRow) -> sqlx::Result<bool> {
    let done = sqlx::query!(
        "UPDATE core.facility
         SET name = $2, regency = $3, province = $4, address = $5, phone = $6, email = $7
         WHERE id = $1",
        f.id,
        f.name,
        f.regency,
        f.province,
        f.address,
        f.phone,
        f.email
    )
    .execute(c)
    .await?;
    Ok(done.rows_affected() == 1)
}

pub async fn set_time_zone(c: &mut PgConnection, id: Uuid, zone: &str) -> sqlx::Result<bool> {
    let done = sqlx::query!(
        "UPDATE core.facility SET time_zone = $2 WHERE id = $1",
        id,
        zone
    )
    .execute(c)
    .await?;
    Ok(done.rows_affected() == 1)
}

#[derive(Debug, Clone)]
pub struct UnitRow {
    pub id: Uuid,
    pub facility_id: Uuid,
    pub code: String,
    pub name: String,
    pub kind: String,
    pub queue_prefix: Option<String>,
    pub call_voice: String,
    pub is_active: bool,
}

pub async fn insert_unit(c: &mut PgConnection, row: &UnitRow) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO core.unit (id, facility_id, code, name, kind, queue_prefix, call_voice, is_active)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
        row.id,
        row.facility_id,
        row.code,
        row.name,
        row.kind,
        row.queue_prefix,
        row.call_voice,
        row.is_active
    )
    .execute(c)
    .await?;
    Ok(())
}

pub async fn list_units(c: &mut PgConnection, facility_id: Uuid) -> sqlx::Result<Vec<UnitRow>> {
    sqlx::query_as!(
        UnitRow,
        "SELECT id, facility_id, code, name, kind, queue_prefix, call_voice, is_active
         FROM core.unit WHERE facility_id = $1 ORDER BY code",
        facility_id
    )
    .fetch_all(c)
    .await
}

#[derive(Debug, Clone)]
pub struct EmployeeRow {
    pub id: Uuid,
    pub facility_id: Uuid,
    pub employee_number: String,
    pub full_name: String,
    pub profession: String,
    pub practitioner_kind: Option<String>,
    pub nik: Option<String>,
    pub ihs_number: Option<String>,
    pub is_active: bool,
}

pub async fn insert_employee(c: &mut PgConnection, row: &EmployeeRow) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO core.employee (id, facility_id, employee_number, full_name, profession,
                                    practitioner_kind, nik, ihs_number, is_active)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)",
        row.id,
        row.facility_id,
        row.employee_number,
        row.full_name,
        row.profession,
        row.practitioner_kind,
        row.nik,
        row.ihs_number,
        row.is_active
    )
    .execute(c)
    .await?;
    Ok(())
}

/// Changes an employee's details. Returns false when there is no such
/// employee in the facility.
pub async fn update_employee(c: &mut PgConnection, row: &EmployeeRow) -> sqlx::Result<bool> {
    let done = sqlx::query!(
        "UPDATE core.employee
         SET full_name = $3, profession = $4, practitioner_kind = $5, nik = $6,
             ihs_number = $7, is_active = $8
         WHERE facility_id = $1 AND id = $2",
        row.facility_id,
        row.id,
        row.full_name,
        row.profession,
        row.practitioner_kind,
        row.nik,
        row.ihs_number,
        row.is_active
    )
    .execute(c)
    .await?;
    Ok(done.rows_affected() == 1)
}

pub async fn get_employee(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Uuid,
) -> sqlx::Result<Option<EmployeeRow>> {
    sqlx::query_as!(
        EmployeeRow,
        "SELECT id, facility_id, employee_number, full_name, profession, practitioner_kind,
                nik, ihs_number, is_active
         FROM core.employee WHERE facility_id = $1 AND id = $2",
        facility_id,
        id
    )
    .fetch_optional(c)
    .await
}

/// Lists employees, optionally filtered by a name fragment (trigram index)
/// and to practitioners only.
pub async fn list_employees(
    c: &mut PgConnection,
    facility_id: Uuid,
    query: Option<&str>,
    practitioners_only: bool,
    limit: i64,
) -> sqlx::Result<Vec<EmployeeRow>> {
    sqlx::query_as!(
        EmployeeRow,
        "SELECT id, facility_id, employee_number, full_name, profession, practitioner_kind,
                nik, ihs_number, is_active
         FROM core.employee
         WHERE facility_id = $1
           AND ($2::text IS NULL OR full_name ILIKE '%' || $2 || '%' OR employee_number = $2)
           AND (NOT $3 OR practitioner_kind IS NOT NULL)
         ORDER BY full_name
         LIMIT $4",
        facility_id,
        query,
        practitioners_only,
        limit
    )
    .fetch_all(c)
    .await
}

pub async fn get_unit(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Uuid,
) -> sqlx::Result<Option<UnitRow>> {
    sqlx::query_as!(
        UnitRow,
        "SELECT id, facility_id, code, name, kind, queue_prefix, call_voice, is_active
         FROM core.unit WHERE facility_id = $1 AND id = $2",
        facility_id,
        id
    )
    .fetch_optional(c)
    .await
}

/// Sets where the calls of a unit are said. Returns false for an unknown unit.
pub async fn set_unit_call_voice(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Uuid,
    call_voice: &str,
) -> sqlx::Result<bool> {
    Ok(sqlx::query!(
        "UPDATE core.unit SET call_voice = $3 WHERE facility_id = $1 AND id = $2",
        facility_id,
        id,
        call_voice
    )
    .execute(c)
    .await?
    .rows_affected()
        == 1)
}

/// The facility's calendar day and ISO weekday now, in its own time zone.
pub async fn facility_today(
    c: &mut PgConnection,
    facility_id: Uuid,
) -> sqlx::Result<(time::Date, i16)> {
    let row = sqlx::query!(
        r#"SELECT (now() AT TIME ZONE time_zone)::date AS "day!",
                  extract(isodow FROM now() AT TIME ZONE time_zone)::smallint AS "weekday!"
           FROM core.facility WHERE id = $1"#,
        facility_id
    )
    .fetch_one(c)
    .await?;
    Ok((row.day, row.weekday))
}

/// The day of an instant in the facility's time zone.
pub async fn facility_date(
    c: &mut PgConnection,
    facility_id: Uuid,
    at: time::OffsetDateTime,
) -> sqlx::Result<time::Date> {
    sqlx::query_scalar!(
        r#"SELECT ($2::timestamptz AT TIME ZONE time_zone)::date AS "day!"
           FROM core.facility WHERE id = $1"#,
        facility_id,
        at
    )
    .fetch_one(c)
    .await
}

// ----- practice schedules ----------------------------------------------------

#[derive(Debug, Clone)]
pub struct ScheduleRow {
    pub id: Uuid,
    pub facility_id: Uuid,
    pub unit_id: Uuid,
    pub employee_id: Uuid,
    pub weekday: i16,
    pub starts_at: time::Time,
    pub ends_at: time::Time,
    pub quota: Option<i32>,
    pub is_active: bool,
}

pub async fn insert_schedule(c: &mut PgConnection, row: &ScheduleRow) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO core.practice_schedule
            (id, facility_id, unit_id, employee_id, weekday, starts_at, ends_at, quota, is_active)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)",
        row.id,
        row.facility_id,
        row.unit_id,
        row.employee_id,
        row.weekday,
        row.starts_at,
        row.ends_at,
        row.quota,
        row.is_active
    )
    .execute(c)
    .await?;
    Ok(())
}

pub async fn set_schedule_active(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Uuid,
    active: bool,
) -> sqlx::Result<bool> {
    let done = sqlx::query!(
        "UPDATE core.practice_schedule SET is_active = $3 WHERE facility_id = $1 AND id = $2",
        facility_id,
        id,
        active
    )
    .execute(c)
    .await?;
    Ok(done.rows_affected() == 1)
}

/// A schedule, locked until the transaction ends, so that registrations
/// for its last places are counted one after the other.
pub async fn lock_schedule(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Uuid,
) -> sqlx::Result<Option<ScheduleRow>> {
    sqlx::query_as!(
        ScheduleRow,
        "SELECT id, facility_id, unit_id, employee_id, weekday, starts_at, ends_at, quota, is_active
         FROM core.practice_schedule WHERE facility_id = $1 AND id = $2
         FOR UPDATE",
        facility_id,
        id
    )
    .fetch_optional(c)
    .await
}

pub async fn get_schedule(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Uuid,
) -> sqlx::Result<Option<ScheduleRow>> {
    sqlx::query_as!(
        ScheduleRow,
        "SELECT id, facility_id, unit_id, employee_id, weekday, starts_at, ends_at, quota, is_active
         FROM core.practice_schedule WHERE facility_id = $1 AND id = $2",
        facility_id,
        id
    )
    .fetch_optional(c)
    .await
}

/// A schedule with its unit and practitioner names and, for a given day,
/// how many visits were registered on it.
#[derive(Debug, Clone)]
pub struct ScheduleView {
    pub id: Uuid,
    pub unit_id: Uuid,
    pub unit_name: String,
    pub employee_id: Uuid,
    pub employee_name: String,
    pub weekday: i16,
    pub starts_at: time::Time,
    pub ends_at: time::Time,
    pub quota: Option<i32>,
    pub is_active: bool,
    /// The practitioner is still active; otherwise nobody can book it.
    pub employee_active: bool,
    pub booked: i64,
}

/// Schedules of the facility, all days or one weekday. `booked` counts the
/// open and finished visits of `day` on each schedule.
pub async fn list_schedules(
    c: &mut PgConnection,
    facility_id: Uuid,
    weekday: Option<i16>,
    day: time::Date,
) -> sqlx::Result<Vec<ScheduleView>> {
    sqlx::query_as!(
        ScheduleView,
        r#"SELECT s.id, s.unit_id, u.name AS unit_name, s.employee_id, e.full_name AS employee_name,
                  s.weekday, s.starts_at, s.ends_at, s.quota, s.is_active,
                  e.is_active AS employee_active,
                  ((SELECT count(*) FROM visit.visit v
                    WHERE v.schedule_id = s.id AND v.visit_date = $3
                      AND v.status NOT IN ('cancelled'))
                   + (SELECT count(*) FROM visit.appointment a
                      WHERE a.schedule_id = s.id AND a.day = $3
                        AND a.status = 'booked'))::bigint AS "booked!"
           FROM core.practice_schedule s
           JOIN core.unit u ON u.id = s.unit_id
           JOIN core.employee e ON e.id = s.employee_id
           WHERE s.facility_id = $1 AND ($2::smallint IS NULL OR s.weekday = $2)
           ORDER BY s.weekday, u.name, s.starts_at"#,
        facility_id,
        weekday,
        day
    )
    .fetch_all(c)
    .await
}

#[derive(Debug, Clone)]
pub struct TariffRow {
    pub id: Uuid,
    pub facility_id: Uuid,
    pub code: String,
    pub name: String,
    pub amount: Decimal,
    pub is_active: bool,
    /// Where it goes in an INA-CBG claim.
    pub claim_category: Option<String>,
    /// In the ministry's classification of services.
    pub kptl_code: Option<String>,
}

pub async fn insert_tariff(c: &mut PgConnection, row: &TariffRow) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO core.tariff (id, facility_id, code, name, amount, is_active, claim_category, kptl_code)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
        row.id,
        row.facility_id,
        row.code,
        row.name,
        row.amount,
        row.is_active,
        row.claim_category,
        row.kptl_code
    )
    .execute(c)
    .await?;
    Ok(())
}

pub async fn list_tariffs(c: &mut PgConnection, facility_id: Uuid) -> sqlx::Result<Vec<TariffRow>> {
    sqlx::query_as!(
        TariffRow,
        "SELECT id, facility_id, code, name, amount, is_active, claim_category, kptl_code
         FROM core.tariff WHERE facility_id = $1 ORDER BY code",
        facility_id
    )
    .fetch_all(c)
    .await
}

pub async fn update_tariff(c: &mut PgConnection, row: &TariffRow) -> sqlx::Result<bool> {
    let done = sqlx::query!(
        "UPDATE core.tariff SET name = $3, amount = $4, is_active = $5,
                claim_category = $6, kptl_code = $7
         WHERE facility_id = $1 AND id = $2",
        row.facility_id,
        row.id,
        row.name,
        row.amount,
        row.is_active,
        row.claim_category,
        row.kptl_code
    )
    .execute(c)
    .await?;
    Ok(done.rows_affected() == 1)
}

#[derive(Debug, Clone)]
pub struct TariffShareRow {
    pub tariff_id: Uuid,
    pub part: String,
    pub amount: Decimal,
}

/// How tariffs are shared; every tariff when none are named.
pub async fn tariff_shares(
    c: &mut PgConnection,
    facility_id: Uuid,
    tariffs: Option<&[Uuid]>,
) -> sqlx::Result<Vec<TariffShareRow>> {
    sqlx::query_as!(
        TariffShareRow,
        "SELECT tariff_id, part, amount FROM core.tariff_share
         WHERE facility_id = $1 AND ($2::uuid[] IS NULL OR tariff_id = ANY($2))
         ORDER BY tariff_id, part",
        facility_id,
        tariffs
    )
    .fetch_all(c)
    .await
}

#[derive(Debug, Clone)]
pub struct TariffPriceRow {
    pub tariff_id: Uuid,
    pub payer: Option<String>,
    pub care_class: Option<String>,
    pub amount: Decimal,
}

/// Prices of tariffs that differ per payer or care class; those of every
/// tariff when none are named.
pub async fn tariff_prices(
    c: &mut PgConnection,
    facility_id: Uuid,
    tariffs: Option<&[Uuid]>,
) -> sqlx::Result<Vec<TariffPriceRow>> {
    sqlx::query_as!(
        TariffPriceRow,
        "SELECT tariff_id, payer, care_class, amount FROM core.tariff_price
         WHERE facility_id = $1 AND ($2::uuid[] IS NULL OR tariff_id = ANY($2))
         ORDER BY tariff_id, payer NULLS FIRST, care_class NULLS FIRST",
        facility_id,
        tariffs
    )
    .fetch_all(c)
    .await
}

/// Replaces the shares and prices of a tariff.
pub async fn replace_tariff_details(
    c: &mut PgConnection,
    facility_id: Uuid,
    tariff_id: Uuid,
    shares: &[TariffShareRow],
    prices: &[TariffPriceRow],
) -> sqlx::Result<()> {
    sqlx::query!(
        "DELETE FROM core.tariff_share WHERE facility_id = $1 AND tariff_id = $2",
        facility_id,
        tariff_id
    )
    .execute(&mut *c)
    .await?;
    sqlx::query!(
        "DELETE FROM core.tariff_price WHERE facility_id = $1 AND tariff_id = $2",
        facility_id,
        tariff_id
    )
    .execute(&mut *c)
    .await?;
    for s in shares {
        sqlx::query!(
            "INSERT INTO core.tariff_share (tariff_id, facility_id, part, amount)
             VALUES ($1, $2, $3, $4)",
            tariff_id,
            facility_id,
            s.part,
            s.amount
        )
        .execute(&mut *c)
        .await?;
    }
    for p in prices {
        sqlx::query!(
            "INSERT INTO core.tariff_price (id, tariff_id, facility_id, payer, care_class, amount)
             VALUES ($1, $2, $3, $4, $5, $6)",
            Uuid::now_v7(),
            tariff_id,
            facility_id,
            p.payer,
            p.care_class,
            p.amount
        )
        .execute(&mut *c)
        .await?;
    }
    Ok(())
}

// ----- responsible doctors ------------------------------------------------------

#[derive(Debug, Clone)]
pub struct ServiceLeadRow {
    pub service: String,
    pub employee_id: Uuid,
    pub employee_name: String,
}

pub async fn service_leads(
    c: &mut PgConnection,
    facility_id: Uuid,
) -> sqlx::Result<Vec<ServiceLeadRow>> {
    sqlx::query_as!(
        ServiceLeadRow,
        "SELECT l.service, l.employee_id, e.full_name AS employee_name
         FROM core.service_lead l JOIN core.employee e ON e.id = l.employee_id
         WHERE l.facility_id = $1 ORDER BY l.service",
        facility_id
    )
    .fetch_all(c)
    .await
}

/// Sets the doctor responsible for a service, or none.
pub async fn set_service_lead(
    c: &mut PgConnection,
    facility_id: Uuid,
    service: &str,
    employee_id: Option<Uuid>,
) -> sqlx::Result<()> {
    match employee_id {
        Some(e) => {
            sqlx::query!(
            "INSERT INTO core.service_lead (facility_id, service, employee_id) VALUES ($1, $2, $3)
             ON CONFLICT (facility_id, service)
             DO UPDATE SET employee_id = excluded.employee_id, updated_at = now()",
            facility_id,
            service,
            e
        )
            .execute(c)
            .await?
        }
        None => {
            sqlx::query!(
                "DELETE FROM core.service_lead WHERE facility_id = $1 AND service = $2",
                facility_id,
                service
            )
            .execute(c)
            .await?
        }
    };
    Ok(())
}
