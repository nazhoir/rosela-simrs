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
}

pub async fn insert_facility(c: &mut PgConnection, f: &NewFacility<'_>) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO core.facility (id, code, name, kind, regency, province)
         VALUES ($1, $2, $3, $4, $5, $6)",
        f.id,
        f.code,
        f.name,
        f.kind,
        f.regency,
        f.province
    )
    .execute(c)
    .await?;
    Ok(())
}

pub async fn get_facility(c: &mut PgConnection, id: Uuid) -> sqlx::Result<Option<FacilityRow>> {
    sqlx::query_as!(
        FacilityRow,
        "SELECT id, code, name, kind, regency, province, is_active, created_at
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
        "SELECT DISTINCT f.id, f.code, f.name, f.kind, f.regency, f.province, f.is_active, f.created_at
         FROM core.facility f
         JOIN iam.user_role ur ON ur.facility_id = f.id
         WHERE ur.user_id = $1
         ORDER BY f.name",
        user_id
    )
    .fetch_all(c)
    .await
}

pub async fn count_facilities(c: &mut PgConnection) -> sqlx::Result<i64> {
    Ok(sqlx::query_scalar!("SELECT count(*) FROM core.facility")
        .fetch_one(c)
        .await?
        .unwrap_or(0))
}

#[derive(Debug, Clone)]
pub struct UnitRow {
    pub id: Uuid,
    pub facility_id: Uuid,
    pub code: String,
    pub name: String,
    pub kind: String,
    pub is_active: bool,
}

pub async fn insert_unit(c: &mut PgConnection, row: &UnitRow) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO core.unit (id, facility_id, code, name, kind, is_active)
         VALUES ($1, $2, $3, $4, $5, $6)",
        row.id,
        row.facility_id,
        row.code,
        row.name,
        row.kind,
        row.is_active
    )
    .execute(c)
    .await?;
    Ok(())
}

pub async fn list_units(c: &mut PgConnection, facility_id: Uuid) -> sqlx::Result<Vec<UnitRow>> {
    sqlx::query_as!(
        UnitRow,
        "SELECT id, facility_id, code, name, kind, is_active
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
    pub is_active: bool,
}

pub async fn insert_employee(c: &mut PgConnection, row: &EmployeeRow) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO core.employee (id, facility_id, employee_number, full_name, profession, is_active)
         VALUES ($1, $2, $3, $4, $5, $6)",
        row.id,
        row.facility_id,
        row.employee_number,
        row.full_name,
        row.profession,
        row.is_active
    )
    .execute(c)
    .await?;
    Ok(())
}

/// Lists employees, optionally filtered by a name fragment (trigram index).
pub async fn list_employees(
    c: &mut PgConnection,
    facility_id: Uuid,
    query: Option<&str>,
    limit: i64,
) -> sqlx::Result<Vec<EmployeeRow>> {
    sqlx::query_as!(
        EmployeeRow,
        "SELECT id, facility_id, employee_number, full_name, profession, is_active
         FROM core.employee
         WHERE facility_id = $1
           AND ($2::text IS NULL OR full_name ILIKE '%' || $2 || '%' OR employee_number = $2)
         ORDER BY full_name
         LIMIT $3",
        facility_id,
        query,
        limit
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
}

pub async fn insert_tariff(c: &mut PgConnection, row: &TariffRow) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO core.tariff (id, facility_id, code, name, amount, is_active)
         VALUES ($1, $2, $3, $4, $5, $6)",
        row.id,
        row.facility_id,
        row.code,
        row.name,
        row.amount,
        row.is_active
    )
    .execute(c)
    .await?;
    Ok(())
}

pub async fn list_tariffs(c: &mut PgConnection, facility_id: Uuid) -> sqlx::Result<Vec<TariffRow>> {
    sqlx::query_as!(
        TariffRow,
        "SELECT id, facility_id, code, name, amount, is_active
         FROM core.tariff WHERE facility_id = $1 ORDER BY code",
        facility_id
    )
    .fetch_all(c)
    .await
}
