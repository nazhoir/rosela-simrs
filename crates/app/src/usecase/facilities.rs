// SPDX-License-Identifier: AGPL-3.0-or-later
//! Facilities and their master data: units, employees and tariffs.

use super::{audit_for, lookup, validate};
use crate::dto::CallVoice;
use crate::dto::{
    Employee, EmployeeUpdate, Facility, FacilityIdentity, NewEmployee, NewFacility, NewSchedule,
    NewTariff, NewUnit, Schedule, ScheduleQuery, ServiceLead, ServiceLeadInput, Tariff,
    TariffDetail, TariffInput, TariffPrice, TariffShare, Unit, UnitCallVoice,
};
use crate::state::Tx;
use crate::{App, AppError, AppResult, RequestMeta};
use rosela_auth::authz::Principal;
use rosela_db::PgConnection;
use rosela_db::repo::core::{self, EmployeeRow, FacilityRow, ScheduleRow, TariffRow, UnitRow};
use rosela_domain::claim::TariffCategory;
use rosela_domain::facility::{
    FacilityKind, FacilityTimeZone, PractitionerKind, SupportService, UnitKind, validate_code,
};
use rosela_domain::fee::{FeePart, check_shares};
use rosela_domain::ids::FacilityId;
use rosela_domain::inpatient::CareClass;
use rosela_domain::nik::Nik;
use rosela_domain::permission::codes;
use rosela_domain::visit::Payer;
use uuid::Uuid;

pub(crate) fn facility_dto(f: FacilityRow) -> Facility {
    Facility {
        id: f.id,
        code: f.code,
        name: f.name,
        kind: FacilityKind::parse(&f.kind).unwrap_or(FacilityKind::Other),
        regency: f.regency,
        province: f.province,
        address: f.address,
        phone: f.phone,
        email: f.email,
        time_zone: FacilityTimeZone::from_db(&f.time_zone),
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
            time_zone: input.time_zone.unwrap_or(FacilityTimeZone::Wib).as_str(),
        },
    )
    .await?;
    Ok(id)
}

/// Changes a facility's time zone. Visits already registered keep their day.
pub async fn set_time_zone(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    zone: FacilityTimeZone,
) -> AppResult<Facility> {
    p.require_anywhere(codes::FACILITY_CREATE)?;
    p.require(FacilityId(facility), codes::FACILITY_READ)?;
    let mut tx = app.db.begin().await.map_err(AppError::from)?;
    if !core::set_time_zone(&mut tx, facility, zone.as_str()).await? {
        return Err(AppError::NotFound("core.facility_not_found"));
    }
    let mut r = audit_for(
        meta,
        p,
        facility,
        "core.facility.time_zone",
        "facility",
        facility,
    );
    r.details = serde_json::json!({ "time_zone": zone.as_str() });
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    let f = core::get_facility(&mut tx, facility)
        .await?
        .ok_or(AppError::NotFound("core.facility_not_found"))?;
    tx.commit().await?;
    Ok(facility_dto(f))
}

/// Changes the name and letterhead that printed documents carry.
pub async fn set_identity(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    input: &FacilityIdentity,
) -> AppResult<Facility> {
    p.require_anywhere(codes::FACILITY_CREATE)?;
    p.require(FacilityId(facility), codes::FACILITY_READ)?;
    let mut tx = app.db.begin().await.map_err(AppError::from)?;
    let mut f = core::get_facility(&mut tx, facility)
        .await?
        .ok_or(AppError::NotFound("core.facility_not_found"))?;
    f.name = validate::required("name", &input.name, 200)?;
    f.address = validate::optional("address", input.address.as_deref(), 300)?;
    f.regency = validate::optional("regency", input.regency.as_deref(), 100)?;
    f.province = validate::optional("province", input.province.as_deref(), 100)?;
    f.phone = validate::optional("phone", input.phone.as_deref(), 60)?;
    f.email = validate::optional("email", input.email.as_deref(), 200)?;
    core::set_identity(&mut tx, &f).await?;
    let r = audit_for(
        meta,
        p,
        facility,
        "core.facility.identity",
        "facility",
        facility,
    );
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    tx.commit().await?;
    Ok(facility_dto(f))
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
    let r = audit_for(meta, p, id, "core.facility.create", "facility", id);
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    let row = core::get_facility(&mut tx, id)
        .await?
        .ok_or(AppError::NotFound("core.facility_not_found"))?;
    tx.commit().await?;
    Ok(facility_dto(row))
}

pub async fn list_units(app: &App, p: &Principal, facility: Uuid) -> AppResult<Vec<Unit>> {
    p.require(FacilityId(facility), codes::UNIT_READ)?;
    let mut conn = app.facility_tx(facility).await?;
    Ok(core::list_units(&mut conn, facility)
        .await?
        .into_iter()
        .map(unit_dto)
        .collect())
}

fn unit_dto(u: UnitRow) -> Unit {
    Unit {
        id: u.id,
        facility_id: u.facility_id,
        code: u.code,
        name: u.name,
        kind: UnitKind::parse(&u.kind).unwrap_or(UnitKind::Other),
        queue_prefix: u.queue_prefix,
        call_voice: CallVoice::parse(&u.call_voice).unwrap_or_default(),
        is_active: u.is_active,
    }
}

/// Chooses where the calls of a unit are said: its queue displays, its
/// staff computers, or both.
pub async fn set_unit_call_voice(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    unit_id: Uuid,
    input: &UnitCallVoice,
) -> AppResult<Unit> {
    p.require(FacilityId(facility), codes::UNIT_MANAGE)?;
    let mut tx = app.facility_tx(facility).await?;
    if !core::set_unit_call_voice(&mut tx, facility, unit_id, input.call_voice.as_str()).await? {
        return Err(AppError::NotFound("core.unit_not_found"));
    }
    let mut r = audit_for(meta, p, facility, "core.unit.call_voice", "unit", unit_id);
    r.details = serde_json::json!({ "call_voice": input.call_voice.as_str() });
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    let row = core::get_unit(&mut tx, facility, unit_id)
        .await?
        .ok_or(AppError::NotFound("core.unit_not_found"))?;
    tx.commit().await?;
    Ok(unit_dto(row))
}

fn queue_prefix(value: Option<&str>) -> AppResult<Option<String>> {
    match value.map(str::trim).filter(|v| !v.is_empty()) {
        None => Ok(None),
        Some(v) => {
            let v = v.to_uppercase();
            if (1..=4).contains(&v.len()) && v.bytes().all(|b| b.is_ascii_uppercase()) {
                Ok(Some(v))
            } else {
                Err(AppError::invalid(
                    "queue_prefix",
                    "visit.queue_prefix_invalid",
                ))
            }
        }
    }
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
        queue_prefix: queue_prefix(input.queue_prefix.as_deref())?,
        call_voice: input.call_voice.as_str().to_owned(),
        is_active: true,
    };
    let mut tx = app.facility_tx(facility).await?;
    core::insert_unit(&mut tx, &row).await?;
    let mut r = audit_for(meta, p, facility, "core.unit.create", "unit", row.id);
    r.details = serde_json::json!({ "code": row.code });
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    tx.commit().await?;
    Ok(unit_dto(row))
}

fn employee_dto(e: EmployeeRow) -> Employee {
    Employee {
        id: e.id,
        facility_id: e.facility_id,
        employee_number: e.employee_number,
        full_name: e.full_name,
        profession: e.profession,
        practitioner_kind: e
            .practitioner_kind
            .as_deref()
            .and_then(PractitionerKind::parse),
        nik: e.nik,
        ihs_number: e.ihs_number,
        is_active: e.is_active,
    }
}

fn optional_nik(value: Option<&str>) -> AppResult<Option<String>> {
    match value.map(str::trim).filter(|v| !v.is_empty()) {
        None => Ok(None),
        Some(v) => Ok(Some(Nik::parse(v)?.as_str().to_owned())),
    }
}

pub async fn list_employees(
    app: &App,
    p: &Principal,
    facility: Uuid,
    query: Option<&str>,
    practitioners_only: bool,
) -> AppResult<Vec<Employee>> {
    p.require(FacilityId(facility), codes::EMPLOYEE_READ)?;
    let query = query.map(str::trim).filter(|q| !q.is_empty());
    let mut conn = app.facility_tx(facility).await?;
    Ok(
        core::list_employees(&mut conn, facility, query, practitioners_only, 200)
            .await?
            .into_iter()
            .map(employee_dto)
            .collect(),
    )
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
        practitioner_kind: input.practitioner_kind.map(|k| k.as_str().to_owned()),
        nik: optional_nik(input.nik.as_deref())?,
        ihs_number: None,
        is_active: true,
    };
    let mut tx = app.facility_tx(facility).await?;
    core::insert_employee(&mut tx, &row).await?;
    // The audit event names the record, not the person.
    let r = audit_for(
        meta,
        p,
        facility,
        "core.employee.create",
        "employee",
        row.id,
    );
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    tx.commit().await?;
    Ok(employee_dto(row))
}

pub async fn update_employee(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
    input: &EmployeeUpdate,
) -> AppResult<Employee> {
    p.require(FacilityId(facility), codes::EMPLOYEE_MANAGE)?;
    let mut tx = app.facility_tx(facility).await?;
    let current = core::get_employee(&mut tx, facility, id)
        .await?
        .ok_or(AppError::NotFound("core.employee_not_found"))?;
    let row = EmployeeRow {
        full_name: validate::required("full_name", &input.full_name, 200)?,
        profession: validate::required("profession", &input.profession, 100)?,
        practitioner_kind: input.practitioner_kind.map(|k| k.as_str().to_owned()),
        nik: optional_nik(input.nik.as_deref())?,
        ihs_number: validate::optional("ihs_number", input.ihs_number.as_deref(), 64)?,
        is_active: input.is_active,
        ..current
    };
    core::update_employee(&mut tx, &row).await?;
    let r = audit_for(meta, p, facility, "core.employee.update", "employee", id);
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    tx.commit().await?;
    Ok(employee_dto(row))
}

fn schedule_dto(s: core::ScheduleView) -> Schedule {
    Schedule {
        id: s.id,
        unit_id: s.unit_id,
        unit_name: s.unit_name,
        employee_id: s.employee_id,
        employee_name: s.employee_name,
        weekday: s.weekday,
        starts_at: s.starts_at,
        ends_at: s.ends_at,
        quota: s.quota,
        is_active: s.is_active,
        employee_active: s.employee_active,
        booked: s.booked,
    }
}

/// Practice schedules; with `today` only those of today's weekday.
pub async fn list_schedules(
    app: &App,
    p: &Principal,
    facility: Uuid,
    q: &ScheduleQuery,
) -> AppResult<Vec<Schedule>> {
    let f = FacilityId(facility);
    if !p.can(f, codes::VISIT_READ) {
        p.require(f, codes::EMPLOYEE_READ)?;
    }
    let mut tx = app.facility_tx(facility).await?;
    let (today, _) = core::facility_today(&mut tx, facility).await?;
    let one_day = q.today || q.day.is_some();
    let day = q.day.unwrap_or(today);
    let weekday = one_day.then_some(i16::from(day.weekday().number_from_monday()));
    Ok(core::list_schedules(&mut tx, facility, weekday, day)
        .await?
        .into_iter()
        .filter(|s| !one_day || (s.is_active && s.employee_active))
        .map(schedule_dto)
        .collect())
}

pub async fn create_schedule(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    input: &NewSchedule,
) -> AppResult<Schedule> {
    p.require(FacilityId(facility), codes::SCHEDULE_MANAGE)?;
    if !(1..=7).contains(&input.weekday) {
        return Err(AppError::invalid("weekday", "schedule.weekday_invalid"));
    }
    if input.ends_at <= input.starts_at {
        return Err(AppError::invalid("ends_at", "schedule.time_invalid"));
    }
    if input.quota.is_some_and(|q| q <= 0) {
        return Err(AppError::invalid("quota", "schedule.quota_invalid"));
    }
    let mut tx = app.facility_tx(facility).await?;
    let unit = core::get_unit(&mut tx, facility, input.unit_id)
        .await?
        .ok_or(AppError::NotFound("core.unit_not_found"))?;
    if unit.kind != UnitKind::Outpatient.as_str() {
        return Err(AppError::invalid("unit_id", "schedule.unit_not_outpatient"));
    }
    let employee = core::get_employee(&mut tx, facility, input.employee_id)
        .await?
        .ok_or(AppError::NotFound("core.employee_not_found"))?;
    if employee.practitioner_kind.is_none() {
        return Err(AppError::invalid(
            "employee_id",
            "schedule.employee_not_practitioner",
        ));
    }
    let row = ScheduleRow {
        id: Uuid::now_v7(),
        facility_id: facility,
        unit_id: unit.id,
        employee_id: employee.id,
        weekday: input.weekday,
        starts_at: input.starts_at,
        ends_at: input.ends_at,
        quota: input.quota,
        is_active: true,
    };
    core::insert_schedule(&mut tx, &row).await?;
    let r = audit_for(
        meta,
        p,
        facility,
        "core.schedule.create",
        "practice_schedule",
        row.id,
    );
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    tx.commit().await?;
    Ok(Schedule {
        id: row.id,
        unit_id: unit.id,
        unit_name: unit.name,
        employee_id: employee.id,
        employee_name: employee.full_name,
        weekday: row.weekday,
        starts_at: row.starts_at,
        ends_at: row.ends_at,
        quota: row.quota,
        is_active: true,
        employee_active: employee.is_active,
        booked: 0,
    })
}

pub async fn set_schedule_active(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
    active: bool,
) -> AppResult<()> {
    p.require(FacilityId(facility), codes::SCHEDULE_MANAGE)?;
    let mut tx = app.facility_tx(facility).await?;
    if !core::set_schedule_active(&mut tx, facility, id, active).await? {
        return Err(AppError::NotFound("schedule.not_found"));
    }
    let mut r = audit_for(
        meta,
        p,
        facility,
        "core.schedule.update",
        "practice_schedule",
        id,
    );
    r.details = serde_json::json!({ "is_active": active });
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    tx.commit().await?;
    Ok(())
}

fn tariff_dto(t: TariffRow) -> Tariff {
    Tariff {
        id: t.id,
        facility_id: t.facility_id,
        code: t.code,
        name: t.name,
        amount: t.amount,
        is_active: t.is_active,
        claim_category: t.claim_category.as_deref().and_then(TariffCategory::parse),
        kptl_code: t.kptl_code,
    }
}

pub async fn list_tariffs(app: &App, p: &Principal, facility: Uuid) -> AppResult<Vec<Tariff>> {
    p.require(FacilityId(facility), codes::TARIFF_READ)?;
    let mut conn = app.facility_tx(facility).await?;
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
        claim_category: input.claim_category.map(|v| v.as_str().into()),
        kptl_code: validate::optional("kptl_code", input.kptl_code.as_deref(), 20)?,
    };
    let mut tx = app.facility_tx(facility).await?;
    core::insert_tariff(&mut tx, &row).await?;
    let mut r = audit_for(meta, p, facility, "core.tariff.create", "tariff", row.id);
    r.details = serde_json::json!({ "code": row.code, "amount": row.amount.to_string() });
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    tx.commit().await?;
    Ok(tariff_dto(row))
}

async fn tariff_detail(tx: &mut Tx, facility: Uuid, id: Uuid) -> AppResult<TariffDetail> {
    let tariff = core::list_tariffs(tx, facility)
        .await?
        .into_iter()
        .find(|t| t.id == id)
        .map(tariff_dto)
        .ok_or(AppError::NotFound("billing.tariff_not_found"))?;
    let shares = core::tariff_shares(tx, facility, Some(&[id]))
        .await?
        .into_iter()
        .filter_map(|s| {
            Some(TariffShare {
                part: FeePart::parse(&s.part)?,
                amount: s.amount,
            })
        })
        .collect();
    let prices = core::tariff_prices(tx, facility, Some(&[id]))
        .await?
        .into_iter()
        .map(|p| TariffPrice {
            payer: p.payer.as_deref().and_then(Payer::parse),
            care_class: p.care_class.as_deref().and_then(CareClass::parse),
            amount: p.amount,
        })
        .collect();
    Ok(TariffDetail {
        tariff,
        shares,
        prices,
    })
}

pub async fn get_tariff(
    app: &App,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
) -> AppResult<TariffDetail> {
    p.require(FacilityId(facility), codes::TARIFF_READ)?;
    let mut tx = app.facility_tx(facility).await?;
    tariff_detail(&mut tx, facility, id).await
}

/// Changes a tariff, how it is shared and its prices per payer and care
/// class. Invoices already paid keep what they were paid with.
pub async fn update_tariff(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
    input: &TariffInput,
) -> AppResult<TariffDetail> {
    p.require(FacilityId(facility), codes::TARIFF_MANAGE)?;
    let name = validate::required("name", &input.name, 200)?;
    for amount in std::iter::once(input.amount).chain(input.prices.iter().map(|x| x.amount)) {
        if amount.is_sign_negative() || amount.round_dp(2) != amount {
            return Err(AppError::invalid("amount", "billing.amount_invalid"));
        }
    }
    let shares: Vec<_> = input.shares.iter().map(|s| (s.part, s.amount)).collect();
    check_shares(input.amount, &shares)?;
    let mut seen = std::collections::HashSet::new();
    if input.prices.iter().any(|x| {
        (x.payer.is_none() && x.care_class.is_none()) || !seen.insert((x.payer, x.care_class))
    }) {
        return Err(AppError::invalid("prices", "billing.price_scope_invalid"));
    }
    let mut tx = app.facility_tx(facility).await?;
    let before = tariff_detail(&mut tx, facility, id).await?;
    let row = TariffRow {
        id,
        facility_id: facility,
        code: before.tariff.code,
        name,
        amount: input.amount.round_dp(2),
        is_active: input.is_active,
        claim_category: input.claim_category.map(|v| v.as_str().into()),
        kptl_code: validate::optional("kptl_code", input.kptl_code.as_deref(), 20)?,
    };
    core::update_tariff(&mut tx, &row).await?;
    let shares: Vec<_> = input
        .shares
        .iter()
        .map(|s| core::TariffShareRow {
            tariff_id: id,
            part: s.part.as_str().into(),
            amount: s.amount,
        })
        .collect();
    let prices: Vec<_> = input
        .prices
        .iter()
        .map(|x| core::TariffPriceRow {
            tariff_id: id,
            payer: x.payer.map(|v| v.as_str().into()),
            care_class: x.care_class.map(|v| v.as_str().into()),
            amount: x.amount,
        })
        .collect();
    core::replace_tariff_details(&mut tx, facility, id, &shares, &prices).await?;
    let mut r = audit_for(meta, p, facility, "core.tariff.update", "tariff", id);
    r.details = serde_json::json!({
        "code": row.code,
        "was": before.tariff.amount.to_string(),
        "amount": row.amount.to_string(),
        "is_active": row.is_active,
        "shares": input.shares.iter().map(|s| (s.part.as_str(), s.amount.to_string()))
            .collect::<Vec<_>>(),
        "prices": input.prices.len(),
    });
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    let out = tariff_detail(&mut tx, facility, id).await?;
    tx.commit().await?;
    Ok(out)
}

// ----- responsible doctors ----------------------------------------------------

/// The doctor responsible for each supporting service that has one.
pub async fn service_leads(
    app: &App,
    p: &Principal,
    facility: Uuid,
) -> AppResult<Vec<ServiceLead>> {
    p.require(FacilityId(facility), codes::FACILITY_READ)?;
    let mut tx = app.facility_tx(facility).await?;
    Ok(core::service_leads(&mut tx, facility)
        .await?
        .into_iter()
        .filter_map(|l| {
            Some(ServiceLead {
                service: SupportService::parse(&l.service)?,
                employee_id: l.employee_id,
                employee_name: l.employee_name,
            })
        })
        .collect())
}

pub async fn set_service_lead(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    service: SupportService,
    input: &ServiceLeadInput,
) -> AppResult<Vec<ServiceLead>> {
    p.require(FacilityId(facility), codes::UNIT_MANAGE)?;
    let mut tx = app.facility_tx(facility).await?;
    if let Some(id) = input.employee_id {
        lookup::check_doctor(
            &mut tx,
            facility,
            id,
            "employee_id",
            "facility.lead_not_doctor",
        )
        .await?;
    }
    core::set_service_lead(&mut tx, facility, service.as_str(), input.employee_id).await?;
    let mut r = audit_for(
        meta,
        p,
        facility,
        "core.service_lead.set",
        "facility",
        facility,
    );
    r.details =
        serde_json::json!({ "service": service.as_str(), "employee_id": input.employee_id });
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    tx.commit().await?;
    service_leads(app, p, facility).await
}
