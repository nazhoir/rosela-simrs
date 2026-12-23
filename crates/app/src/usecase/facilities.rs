// SPDX-License-Identifier: AGPL-3.0-or-later
//! Facilities and their master data: units, employees and tariffs.

use super::{audit, validate};
use crate::dto::{Employee, Facility, NewEmployee, NewFacility, NewTariff, NewUnit, Tariff, Unit};
use crate::{App, AppError, AppResult, RequestMeta};
use rosela_auth::authz::Principal;
use rosela_db::PgConnection;
use rosela_db::repo::core::{self, EmployeeRow, FacilityRow, TariffRow, UnitRow};
use rosela_domain::facility::{FacilityKind, UnitKind, validate_code};
use rosela_domain::ids::FacilityId;
use rosela_domain::permission::codes;
use uuid::Uuid;

pub(crate) fn facility_dto(f: FacilityRow) -> Facility {
    Facility {
        id: f.id,
        code: f.code,
        name: f.name,
        kind: FacilityKind::parse(&f.kind).unwrap_or(FacilityKind::Other),
        regency: f.regency,
        province: f.province,
        is_active: f.is_active,
        created_at: f.created_at,
    }
}

/// Validates and inserts a facility; shared by setup and `create_facility`.
pub(crate) async fn insert_facility(c: &mut PgConnection, input: &NewFacility) -> AppResult<Uuid> {
    let code = validate::required("code", &input.code, 32)?.to_uppercase();
    validate_code("code", &code)?;
    let name = validate::required("name", &input.name, 200)?;
    let regency = validate::optional("regency", input.regency.as_deref(), 100)?;
    let province = validate::optional("province", input.province.as_deref(), 100)?;
    let id = FacilityId::new().0;
    core::insert_facility(
        c,
        &core::NewFacility {
            id,
            code: &code,
            name: &name,
            kind: input.kind.as_str(),
            regency: regency.as_deref(),
            province: province.as_deref(),
        },
    )
    .await?;
    Ok(id)
}

pub async fn list_facilities(app: &App, p: &Principal) -> AppResult<Vec<Facility>> {
    let mut conn = app.db.acquire().await.map_err(AppError::from)?;
    Ok(core::list_facilities_for_user(&mut conn, p.user_id.0)
        .await?
        .into_iter()
        .filter(|f| p.can(FacilityId(f.id), codes::FACILITY_READ))
        .map(facility_dto)
        .collect())
}

/// Creates a facility in this installation. The creator becomes its system
/// admin so they can set it up.
pub async fn create_facility(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    input: &NewFacility,
) -> AppResult<Facility> {
    p.require_anywhere(codes::FACILITY_CREATE)?;
    let mut tx = app.db.begin().await.map_err(AppError::from)?;
    let id = insert_facility(&mut tx, input).await?;
    rosela_db::repo::iam::grant_role(&mut tx, p.user_id.0, "system_admin", id).await?;
    let mut r = audit(
        meta,
        Some(p.user_id.0),
        Some(id),
        "core.facility.create",
        "facility",
    );
    r.resource_id = Some(id.to_string());
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    let row = core::get_facility(&mut tx, id)
        .await?
        .ok_or(AppError::NotFound("core.facility_not_found"))?;
    tx.commit().await?;
    Ok(facility_dto(row))
}

pub async fn list_units(app: &App, p: &Principal, facility: Uuid) -> AppResult<Vec<Unit>> {
    p.require(FacilityId(facility), codes::UNIT_READ)?;
    let mut conn = app.db.acquire().await.map_err(AppError::from)?;
    Ok(core::list_units(&mut conn, facility)
        .await?
        .into_iter()
        .map(|u| Unit {
            id: u.id,
            facility_id: u.facility_id,
            code: u.code,
            name: u.name,
            kind: UnitKind::parse(&u.kind).unwrap_or(UnitKind::Other),
            is_active: u.is_active,
        })
        .collect())
}

pub async fn create_unit(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    input: &NewUnit,
) -> AppResult<Unit> {
    p.require(FacilityId(facility), codes::UNIT_MANAGE)?;
    let code = validate::required("code", &input.code, 32)?.to_uppercase();
    validate_code("code", &code)?;
    let row = UnitRow {
        id: Uuid::now_v7(),
        facility_id: facility,
        code,
        name: validate::required("name", &input.name, 200)?,
        kind: input.kind.as_str().to_owned(),
        is_active: true,
    };
    let mut tx = app.db.begin().await.map_err(AppError::from)?;
    core::insert_unit(&mut tx, &row).await?;
    let mut r = audit(
        meta,
        Some(p.user_id.0),
        Some(facility),
        "core.unit.create",
        "unit",
    );
    r.resource_id = Some(row.id.to_string());
    r.details = serde_json::json!({ "code": row.code });
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    tx.commit().await?;
    Ok(Unit {
        id: row.id,
        facility_id: row.facility_id,
        code: row.code,
        name: row.name,
        kind: input.kind,
        is_active: row.is_active,
    })
}

fn employee_dto(e: EmployeeRow) -> Employee {
    Employee {
        id: e.id,
        facility_id: e.facility_id,
        employee_number: e.employee_number,
        full_name: e.full_name,
        profession: e.profession,
        is_active: e.is_active,
    }
}

pub async fn list_employees(
    app: &App,
    p: &Principal,
    facility: Uuid,
    query: Option<&str>,
) -> AppResult<Vec<Employee>> {
    p.require(FacilityId(facility), codes::EMPLOYEE_READ)?;
    let query = query.map(str::trim).filter(|q| !q.is_empty());
    let mut conn = app.db.acquire().await.map_err(AppError::from)?;
    Ok(core::list_employees(&mut conn, facility, query, 200)
        .await?
        .into_iter()
        .map(employee_dto)
        .collect())
}

pub async fn create_employee(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    input: &NewEmployee,
) -> AppResult<Employee> {
    p.require(FacilityId(facility), codes::EMPLOYEE_MANAGE)?;
    let row = EmployeeRow {
        id: Uuid::now_v7(),
        facility_id: facility,
        employee_number: validate::required("employee_number", &input.employee_number, 40)?,
        full_name: validate::required("full_name", &input.full_name, 200)?,
        profession: validate::required("profession", &input.profession, 100)?,
        is_active: true,
    };
    let mut tx = app.db.begin().await.map_err(AppError::from)?;
    core::insert_employee(&mut tx, &row).await?;
    // The audit event names the record, not the person.
    let mut r = audit(
        meta,
        Some(p.user_id.0),
        Some(facility),
        "core.employee.create",
        "employee",
    );
    r.resource_id = Some(row.id.to_string());
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    tx.commit().await?;
    Ok(employee_dto(row))
}

fn tariff_dto(t: TariffRow) -> Tariff {
    Tariff {
        id: t.id,
        facility_id: t.facility_id,
        code: t.code,
        name: t.name,
        amount: t.amount,
        is_active: t.is_active,
    }
}

pub async fn list_tariffs(app: &App, p: &Principal, facility: Uuid) -> AppResult<Vec<Tariff>> {
    p.require(FacilityId(facility), codes::TARIFF_READ)?;
    let mut conn = app.db.acquire().await.map_err(AppError::from)?;
    Ok(core::list_tariffs(&mut conn, facility)
        .await?
        .into_iter()
        .map(tariff_dto)
        .collect())
}

pub async fn create_tariff(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    input: &NewTariff,
) -> AppResult<Tariff> {
    p.require(FacilityId(facility), codes::TARIFF_MANAGE)?;
    let code = validate::required("code", &input.code, 32)?.to_uppercase();
    validate_code("code", &code)?;
    if input.amount.is_sign_negative() || input.amount.scale() > 2 {
        return Err(AppError::invalid("amount", "billing.amount_invalid"));
    }
    let row = TariffRow {
        id: Uuid::now_v7(),
        facility_id: facility,
        code,
        name: validate::required("name", &input.name, 200)?,
        amount: input.amount.round_dp(2),
        is_active: true,
    };
    let mut tx = app.db.begin().await.map_err(AppError::from)?;
    core::insert_tariff(&mut tx, &row).await?;
    let mut r = audit(
        meta,
        Some(p.user_id.0),
        Some(facility),
        "core.tariff.create",
        "tariff",
    );
    r.resource_id = Some(row.id.to_string());
    r.details = serde_json::json!({ "code": row.code, "amount": row.amount.to_string() });
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    tx.commit().await?;
    Ok(tariff_dto(row))
}
