// SPDX-License-Identifier: AGPL-3.0-or-later
//! Equipment, furniture and buildings: the register, where each piece went,
//! and repairs, maintenance, calibration and sterilization.
//!
//! Anyone may report something broken and follows their own reports. When
//! work is done, the piece gets its new state and its next due dates.

use super::{audit_for, validate};
use crate::dto::{
    Asset, AssetCondition as Condition, AssetDetail, AssetInput, AssetKind, AssetMovement,
    AssetMovementInput, AssetMovementKind as Move, AssetSource, AssetStatus as Status, AssetWork,
    AssetWorkInput, AssetWorkKind as Kind, AssetWorkQuery, AssetWorkStatus as Work,
    AssetWorkUpdate,
};
use crate::state::Tx;
use crate::{App, AppError, AppResult, RequestMeta};
use rosela_auth::authz::Principal;
use rosela_db::repo::asset::{self as repo, AssetRow, MovementRow, WorkFilter, WorkRow};
use rosela_db::repo::{core, emr, stock};
use rosela_domain::ids::FacilityId;
use rosela_domain::permission::codes;
use rust_decimal::Decimal;
use time::{Date, Duration, OffsetDateTime};
use uuid::Uuid;

const WORK_LIMIT: i64 = 1000;

/// The same day some months later, or the last day of a shorter month.
fn months_after(day: Date, months: i16) -> Date {
    let whole = i32::from(u8::from(day.month())) - 1 + i32::from(months);
    let year = day.year() + whole.div_euclid(12);
    let month = u8::try_from(whole.rem_euclid(12) + 1)
        .ok()
        .and_then(|m| time::Month::try_from(m).ok())
        .unwrap_or(day.month());
    let last = month.length(year);
    Date::from_calendar_date(year, month, day.day().min(last)).unwrap_or(day)
}

fn money(field: &'static str, v: Option<Decimal>) -> AppResult<Option<Decimal>> {
    if v.is_some_and(|v| v.is_sign_negative() || v.scale() > 2) {
        return Err(AppError::invalid(field, "billing.amount_invalid"));
    }
    Ok(v)
}

fn dto(r: AssetRow) -> Asset {
    Asset {
        id: r.id,
        number: r.number,
        name: r.name,
        kind: AssetKind::parse(&r.kind).unwrap_or(AssetKind::Other),
        category: r.category,
        brand: r.brand,
        maker: r.maker,
        model: r.model,
        serial_no: r.serial_no,
        source: AssetSource::parse(&r.source).unwrap_or(AssetSource::Other),
        supplier_id: r.supplier_id,
        supplier_name: r.supplier_name,
        acquired_on: r.acquired_on,
        price: r.price,
        warranty_until: r.warranty_until,
        maintenance_months: r.maintenance_months,
        maintenance_due: r.maintenance_due,
        calibration_months: r.calibration_months,
        calibration_due: r.calibration_due,
        sterile_days: r.sterile_days,
        sterile_until: r.sterile_until,
        status: Status::parse(&r.status).unwrap_or(Status::InUse),
        condition: Condition::parse(&r.condition).unwrap_or(Condition::Good),
        unit_id: r.unit_id,
        unit_name: r.unit_name,
        place: r.place,
        note: r.note,
    }
}

/// The register. Who may ask for work picks a piece from it.
pub async fn list(app: &App, p: &Principal, facility: Uuid) -> AppResult<Vec<Asset>> {
    let f = FacilityId(facility);
    if !p.can(f, codes::ASSET_WORK_REQUEST) {
        p.require(f, codes::ASSET_READ)?;
    }
    let mut tx = app.facility_tx(facility).await?;
    Ok(repo::assets(&mut tx, facility, None)
        .await?
        .into_iter()
        .map(dto)
        .collect())
}

async fn one(tx: &mut Tx, facility: Uuid, id: Uuid) -> AppResult<AssetRow> {
    if !repo::lock(tx, facility, id).await? {
        return Err(AppError::NotFound("asset.not_found"));
    }
    repo::assets(tx, facility, Some(id))
        .await?
        .pop()
        .ok_or(AppError::NotFound("asset.not_found"))
}

async fn detail(tx: &mut Tx, facility: Uuid, id: Uuid) -> AppResult<AssetDetail> {
    let asset = dto(repo::assets(tx, facility, Some(id))
        .await?
        .pop()
        .ok_or(AppError::NotFound("asset.not_found"))?);
    let movements = repo::movements(tx, facility, id)
        .await?
        .into_iter()
        .map(|m| AssetMovement {
            kind: Move::parse(&m.kind).unwrap_or(Move::Move),
            unit_name: m.unit_name,
            place: m.place,
            borrower: m.borrower,
            due_back: m.due_back,
            note: m.note,
            recorded_by: m.recorded_by,
            created_at: m.created_at,
        })
        .collect();
    let filter = WorkFilter {
        asset_id: Some(id),
        ..WorkFilter::default()
    };
    let work = repo::work(tx, facility, filter, WORK_LIMIT)
        .await?
        .into_iter()
        .map(work_dto)
        .collect();
    Ok(AssetDetail {
        asset,
        movements,
        work,
    })
}

pub async fn get(app: &App, p: &Principal, facility: Uuid, id: Uuid) -> AppResult<AssetDetail> {
    p.require(FacilityId(facility), codes::ASSET_READ)?;
    let mut tx = app.facility_tx(facility).await?;
    detail(&mut tx, facility, id).await
}

async fn check_unit(tx: &mut Tx, facility: Uuid, unit: Option<Uuid>) -> AppResult<()> {
    if let Some(unit) = unit {
        core::get_unit(tx, facility, unit)
            .await?
            .ok_or(AppError::NotFound("core.unit_not_found"))?;
    }
    Ok(())
}

async fn row(tx: &mut Tx, facility: Uuid, id: Uuid, input: &AssetInput) -> AppResult<AssetRow> {
    check_unit(tx, facility, input.unit_id).await?;
    if let Some(supplier) = input.supplier_id {
        stock::get_supplier(tx, facility, supplier)
            .await?
            .ok_or(AppError::NotFound("stock.supplier_not_found"))?;
    }
    for (field, months) in [
        ("maintenance_months", input.maintenance_months),
        ("calibration_months", input.calibration_months),
    ] {
        if months.is_some_and(|m| !(1..=120).contains(&m)) {
            return Err(AppError::invalid(field, "asset.months_invalid"));
        }
    }
    if input.sterile_days.is_some_and(|d| !(1..=365).contains(&d)) {
        return Err(AppError::invalid("sterile_days", "asset.days_invalid"));
    }
    let number = validate::required("number", &input.number, 40)?;
    if number.chars().count() < 2 {
        return Err(AppError::invalid("number", "asset.number_invalid"));
    }
    Ok(AssetRow {
        id,
        facility_id: facility,
        number,
        name: validate::required("name", &input.name, 200)?,
        kind: input.kind.as_str().into(),
        category: validate::optional("category", input.category.as_deref(), 120)?,
        brand: validate::optional("brand", input.brand.as_deref(), 120)?,
        maker: validate::optional("maker", input.maker.as_deref(), 120)?,
        model: validate::optional("model", input.model.as_deref(), 120)?,
        serial_no: validate::optional("serial_no", input.serial_no.as_deref(), 120)?,
        source: input.source.as_str().into(),
        supplier_id: input.supplier_id,
        supplier_name: None,
        acquired_on: input.acquired_on,
        price: money("price", input.price)?,
        warranty_until: input.warranty_until,
        maintenance_months: input.maintenance_months,
        maintenance_due: input.maintenance_due,
        calibration_months: input.calibration_months,
        calibration_due: input.calibration_due,
        sterile_days: input.sterile_days,
        sterile_until: None,
        condition: input.condition.as_str().into(),
        status: Status::InUse.as_str().into(),
        unit_id: input.unit_id,
        unit_name: None,
        place: validate::optional("place", input.place.as_deref(), 120)?,
        note: validate::optional("note", input.note.as_deref(), 1000)?,
    })
}

async fn log(
    tx: &mut Tx,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    action: &str,
    (resource, id): (&'static str, Uuid),
) -> AppResult<()> {
    let a = audit_for(meta, p, facility, action, resource, id);
    rosela_db::repo::audit::append(tx, &a).await?;
    Ok(())
}

pub async fn create(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    input: &AssetInput,
) -> AppResult<AssetDetail> {
    p.require(FacilityId(facility), codes::ASSET_MANAGE)?;
    let mut tx = app.facility_tx(facility).await?;
    let id = Uuid::now_v7();
    let r = row(&mut tx, facility, id, input).await?;
    repo::insert(&mut tx, &r, p.user_id.0).await?;
    log(
        &mut tx,
        meta,
        p,
        facility,
        "asset.asset.create",
        ("asset", id),
    )
    .await?;
    let saved = detail(&mut tx, facility, id).await?;
    tx.commit().await?;
    Ok(saved)
}

/// Changes what is known about a piece. Its place and status change by
/// moving it, so that its history is complete.
pub async fn update(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
    input: &AssetInput,
) -> AppResult<AssetDetail> {
    p.require(FacilityId(facility), codes::ASSET_MANAGE)?;
    let mut tx = app.facility_tx(facility).await?;
    let before = one(&mut tx, facility, id).await?;
    let r = AssetRow {
        status: before.status,
        unit_id: before.unit_id,
        place: before.place,
        sterile_until: before.sterile_until,
        ..row(&mut tx, facility, id, input).await?
    };
    repo::update(&mut tx, &r).await?;
    log(
        &mut tx,
        meta,
        p,
        facility,
        "asset.asset.update",
        ("asset", id),
    )
    .await?;
    let saved = detail(&mut tx, facility, id).await?;
    tx.commit().await?;
    Ok(saved)
}

pub async fn relocate(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
    input: &AssetMovementInput,
) -> AppResult<AssetDetail> {
    p.require(FacilityId(facility), codes::ASSET_MANAGE)?;
    let mut tx = app.facility_tx(facility).await?;
    let mut r = one(&mut tx, facility, id).await?;
    let fits = match input.kind {
        Move::Move | Move::Lend => matches!(r.status.as_str(), "in_use" | "stored"),
        Move::Return => r.status == "lent",
        Move::Retire => r.status != "retired",
    };
    if !fits {
        return Err(AppError::Conflict("asset.status_conflict"));
    }
    check_unit(&mut tx, facility, input.unit_id).await?;
    let place = validate::optional("place", input.place.as_deref(), 120)?;
    let note = validate::optional("note", input.note.as_deref(), 1000)?;
    let borrower = match input.kind {
        Move::Lend => Some(validate::required(
            "borrower",
            input.borrower.as_deref().unwrap_or_default(),
            200,
        )?),
        _ => None,
    };
    if input.kind == Move::Retire && note.is_none() {
        return Err(AppError::invalid("note", "common.required"));
    }
    let status = match input.kind {
        Move::Lend => Status::Lent,
        Move::Retire => Status::Retired,
        // Without a unit it goes into store.
        Move::Move | Move::Return if input.unit_id.is_none() => Status::Stored,
        Move::Move | Move::Return => Status::InUse,
    };
    if matches!(input.kind, Move::Move | Move::Return) {
        r.unit_id = input.unit_id;
        r.place.clone_from(&place);
    }
    r.status = status.as_str().into();
    repo::update(&mut tx, &r).await?;
    let (recorded_by, _) = emr::author_of(&mut tx, facility, p.user_id.0).await?;
    let m = MovementRow {
        kind: input.kind.as_str().into(),
        unit_id: input.unit_id,
        unit_name: None,
        place,
        borrower,
        due_back: input.due_back.filter(|_| input.kind == Move::Lend),
        note,
        recorded_by,
        created_at: OffsetDateTime::now_utc(),
    };
    repo::insert_movement(&mut tx, facility, id, &m).await?;
    let action = format!("asset.asset.{}", input.kind.as_str());
    log(&mut tx, meta, p, facility, &action, ("asset", id)).await?;
    let saved = detail(&mut tx, facility, id).await?;
    tx.commit().await?;
    Ok(saved)
}

// ----- work -----------------------------------------------------------------------

fn work_dto(r: WorkRow) -> AssetWork {
    AssetWork {
        id: r.id,
        number: r.number,
        kind: Kind::parse(&r.kind).unwrap_or(Kind::Repair),
        asset_id: r.asset_id,
        asset_number: r.asset_number,
        subject: r.asset_name.or(r.subject).unwrap_or_default(),
        unit_name: r.unit_name,
        urgent: r.urgent,
        description: r.description,
        status: Work::parse(&r.status).unwrap_or(Work::Done),
        requested_by_name: r.requested_by_name,
        requested_at: r.requested_at,
        started_at: r.started_at,
        finished_at: r.finished_at,
        outside: r.outside,
        done_by: r.done_by,
        cost: r.cost,
        result: r.result,
    }
}

/// Everyone's work (`None`), or only what the viewer asked for.
fn whose(p: &Principal, facility: Uuid) -> AppResult<Option<Uuid>> {
    let f = FacilityId(facility);
    if p.can(f, codes::ASSET_READ) || p.can(f, codes::ASSET_WORK_MANAGE) {
        return Ok(None);
    }
    p.require(f, codes::ASSET_WORK_REQUEST)?;
    Ok(Some(p.user_id.0))
}

pub async fn work(
    app: &App,
    p: &Principal,
    facility: Uuid,
    q: &AssetWorkQuery,
) -> AppResult<Vec<AssetWork>> {
    let filter = WorkFilter {
        kind: q.kind.map(Kind::as_str),
        status: q.status.map(Work::as_str),
        requested_by: whose(p, facility)?,
        ..WorkFilter::default()
    };
    let mut tx = app.facility_tx(facility).await?;
    Ok(repo::work(&mut tx, facility, filter, WORK_LIMIT)
        .await?
        .into_iter()
        .map(work_dto)
        .collect())
}

async fn one_work(tx: &mut Tx, facility: Uuid, id: Uuid) -> AppResult<WorkRow> {
    let filter = WorkFilter {
        id: Some(id),
        ..WorkFilter::default()
    };
    repo::work(tx, facility, filter, 1)
        .await?
        .pop()
        .ok_or(AppError::NotFound("asset.work_not_found"))
}

pub async fn request_work(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    input: &AssetWorkInput,
) -> AppResult<AssetWork> {
    p.require(FacilityId(facility), codes::ASSET_WORK_REQUEST)?;
    let description = validate::required("description", &input.description, 2000)?;
    let mut tx = app.facility_tx(facility).await?;
    check_unit(&mut tx, facility, input.unit_id).await?;
    let asset = match input.asset_id {
        Some(id) => Some(one(&mut tx, facility, id).await?),
        None => None,
    };
    if asset.as_ref().is_some_and(|a| a.status == "retired") {
        return Err(AppError::Conflict("asset.status_conflict"));
    }
    let subject = match &asset {
        Some(_) => None,
        None => Some(validate::required(
            "subject",
            input.subject.as_deref().unwrap_or_default(),
            200,
        )?),
    };
    if input.kind == Kind::Sterilization
        && asset
            .as_ref()
            .is_none_or(|a| a.kind != AssetKind::InstrumentSet.as_str())
    {
        return Err(AppError::invalid("asset_id", "asset.set_required"));
    }
    let id = Uuid::now_v7();
    let (today, _) = core::facility_today(&mut tx, facility).await?;
    let sequence = repo::next_work(&mut tx, facility, today.year()).await?;
    let (requested_by_name, _) = emr::author_of(&mut tx, facility, p.user_id.0).await?;
    let r = WorkRow {
        id,
        number: format!("PK-{}-{sequence:06}", today.year()),
        kind: input.kind.as_str().into(),
        asset_id: input.asset_id,
        asset_number: None,
        asset_name: None,
        subject,
        unit_id: input.unit_id.or(asset.and_then(|a| a.unit_id)),
        unit_name: None,
        urgent: input.urgent,
        description,
        status: Work::Requested.as_str().into(),
        requested_by: p.user_id.0,
        requested_by_name,
        requested_at: OffsetDateTime::now_utc(),
        started_at: None,
        finished_at: None,
        outside: None,
        done_by: None,
        cost: None,
        result: None,
    };
    repo::insert_work(&mut tx, facility, &r).await?;
    log(
        &mut tx,
        meta,
        p,
        facility,
        "asset.work.request",
        ("asset_work", id),
    )
    .await?;
    let saved = work_dto(one_work(&mut tx, facility, id).await?);
    tx.commit().await?;
    Ok(saved)
}

pub async fn update_work(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
    input: &AssetWorkUpdate,
) -> AppResult<AssetWork> {
    p.require(FacilityId(facility), codes::ASSET_WORK_MANAGE)?;
    let mut tx = app.facility_tx(facility).await?;
    let mut r = one_work(&mut tx, facility, id).await?;
    // The piece is locked with its work, so two technicians cannot finish
    // it at once.
    let asset = match r.asset_id {
        Some(a) => Some(one(&mut tx, facility, a).await?),
        None => None,
    };
    let r_now = one_work(&mut tx, facility, id).await?;
    r.status.clone_from(&r_now.status);
    let fits = match input.status {
        Work::Requested => false,
        Work::InProgress => r.status == "requested",
        Work::Done | Work::NotPossible | Work::Cancelled => {
            matches!(r.status.as_str(), "requested" | "in_progress")
        }
    };
    if !fits {
        return Err(AppError::Conflict("asset.work_finished"));
    }
    let now = OffsetDateTime::now_utc();
    let finished = matches!(input.status, Work::Done | Work::NotPossible);
    r.status = input.status.as_str().into();
    r.done_by = if finished {
        Some(validate::required(
            "done_by",
            input.done_by.as_deref().unwrap_or_default(),
            200,
        )?)
    } else {
        validate::optional("done_by", input.done_by.as_deref(), 200)?
    };
    r.result = if finished {
        Some(validate::required(
            "result",
            input.result.as_deref().unwrap_or_default(),
            2000,
        )?)
    } else {
        validate::optional("result", input.result.as_deref(), 2000)?
    };
    r.outside = Some(input.outside);
    r.cost = money("cost", input.cost)?;
    r.started_at = r
        .started_at
        .or((input.status != Work::Cancelled).then_some(now));
    if input.status != Work::InProgress {
        r.finished_at = Some(now);
    }
    repo::update_work(&mut tx, facility, &r).await?;
    if let Some(mut a) = asset.filter(|_| finished) {
        let (today, _) = core::facility_today(&mut tx, facility).await?;
        if let Some(c) = input.condition {
            a.condition = c.as_str().into();
        }
        if input.status == Work::Done {
            match Kind::parse(&r.kind) {
                Some(Kind::Maintenance) => {
                    a.maintenance_due = a.maintenance_months.map(|m| months_after(today, m));
                }
                Some(Kind::Calibration) => {
                    a.calibration_due = a.calibration_months.map(|m| months_after(today, m));
                }
                Some(Kind::Sterilization) => {
                    a.sterile_until = a.sterile_days.map(|d| today + Duration::days(i64::from(d)));
                }
                Some(Kind::Repair) | None => {}
            }
        }
        repo::update(&mut tx, &a).await?;
    }
    let action = format!("asset.work.{}", input.status.as_str());
    log(&mut tx, meta, p, facility, &action, ("asset_work", id)).await?;
    let saved = work_dto(one_work(&mut tx, facility, id).await?);
    tx.commit().await?;
    Ok(saved)
}

#[cfg(test)]
mod tests {
    use super::months_after;
    use time::macros::date;

    #[test]
    fn months_end_on_a_day_that_exists() {
        assert_eq!(
            months_after(date!(2026 - 01 - 31), 1),
            date!(2026 - 02 - 28)
        );
        assert_eq!(
            months_after(date!(2026 - 11 - 15), 3),
            date!(2027 - 02 - 15)
        );
        assert_eq!(
            months_after(date!(2027 - 12 - 31), 2),
            date!(2028 - 02 - 29)
        );
        assert_eq!(
            months_after(date!(2026 - 06 - 30), 12),
            date!(2027 - 06 - 30)
        );
    }
}
