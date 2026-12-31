// SPDX-License-Identifier: AGPL-3.0-or-later
//! The daily cash book, for money that no invoice or debt explains, and
//! requests for a budget, which are paid out through the cash book.

use super::cashier::number;
use super::payable::{money_day, money_through, pay_reference};
use super::{audit_for, lookup, validate};
use crate::dto::{
    CashCategory, CashCategoryInput, CashEntry, CashEntryInput, CashEntryVoid, CostRequest,
    CostRequestDecision, CostRequestDetail, CostRequestInput, CostRequestLine, CostRequestPayment,
    CostRequestQuery, PeriodQuery,
};
use crate::state::Tx;
use crate::usecase::finance::{Record, account_key, chosen_account, record, undo};
use crate::{App, AppError, AppResult, RequestMeta};
use rosela_auth::authz::Principal;
use rosela_db::repo::cashbook::{
    self as repo, CashEntryRow, CategoryRow, CostLineRow, CostRequestRow, NewCashEntry,
    NewCostRequest,
};
use rosela_db::repo::{audit, core};
use rosela_domain::finance::{CashKind, CostRequestStatus, CostUrgency, JournalSource, PayMethod};
use rosela_domain::ids::FacilityId;
use rosela_domain::permission::codes;
use rust_decimal::Decimal;
use serde_json::json;
use time::Date;
use uuid::Uuid;

fn positive(field: &'static str, v: Decimal) -> AppResult<Decimal> {
    if v <= Decimal::ZERO || v.round_dp(2) != v {
        return Err(AppError::invalid(field, "billing.amount_invalid"));
    }
    Ok(v)
}

fn can_read(p: &Principal, facility: Uuid) -> AppResult<()> {
    if p.can(FacilityId(facility), codes::CASH_MANAGE) {
        return Ok(());
    }
    p.require(FacilityId(facility), codes::FINANCE_REPORT)?;
    Ok(())
}

// ----- categories -------------------------------------------------------------------------

fn category_dto(r: CategoryRow) -> CashCategory {
    CashCategory {
        id: r.id,
        kind: CashKind::parse(&r.kind).unwrap_or(CashKind::Expense),
        code: r.code,
        name: r.name,
        account_id: r.account_id,
        is_active: r.is_active,
    }
}

pub async fn categories(app: &App, p: &Principal, facility: Uuid) -> AppResult<Vec<CashCategory>> {
    can_read(p, facility)?;
    let mut tx = app.facility_tx(facility).await?;
    Ok(repo::categories(&mut tx, facility)
        .await?
        .into_iter()
        .map(category_dto)
        .collect())
}

async fn category(tx: &mut Tx, facility: Uuid, id: Uuid) -> AppResult<CategoryRow> {
    repo::categories(tx, facility)
        .await?
        .into_iter()
        .find(|c| c.id == id)
        .ok_or(AppError::NotFound("finance.category_not_found"))
}

pub async fn save_category(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Option<Uuid>,
    input: &CashCategoryInput,
) -> AppResult<CashCategory> {
    p.require(FacilityId(facility), codes::CASH_MANAGE)?;
    let code = validate::required("code", &input.code, 32)?.to_uppercase();
    rosela_domain::facility::validate_code("code", &code)?;
    let name = validate::required("name", &input.name, 120)?;
    let mut tx = app.facility_tx(facility).await?;
    let kind = match id {
        Some(id) => CashKind::parse(&category(&mut tx, facility, id).await?.kind),
        None => None,
    }
    .unwrap_or(input.kind);
    let account = chosen_account(&mut tx, facility, input.account_id, kind.accounts()).await?;
    let row = CategoryRow {
        id: id.unwrap_or_else(Uuid::now_v7),
        facility_id: facility,
        kind: kind.as_str().into(),
        code,
        name,
        account_id: account.id,
        is_active: input.is_active,
    };
    repo::save_category(&mut tx, &row).await?;
    let action = if id.is_some() {
        "finance.cash_category.update"
    } else {
        "finance.cash_category.create"
    };
    let r = audit_for(meta, p, facility, action, "cash_category", row.id);
    audit::append(&mut tx, &r).await?;
    tx.commit().await?;
    Ok(category_dto(row))
}

// ----- entries ----------------------------------------------------------------------------

fn entry_dto(r: CashEntryRow) -> CashEntry {
    CashEntry {
        id: r.id,
        number: r.number,
        kind: CashKind::parse(&r.kind).unwrap_or(CashKind::Expense),
        category_id: r.category_id,
        category_name: r.category_name,
        entry_date: r.entry_date,
        amount: r.amount,
        method: PayMethod::parse(&r.method).unwrap_or(PayMethod::Cash),
        account_id: r.account_id,
        account_name: r.account_name,
        party: r.party,
        description: r.description,
        reference: r.reference,
        request_id: r.request_id,
        request_number: r.request_number,
        created_by_name: r.created_by_name,
        created_at: r.created_at,
        voided_at: r.voided_at,
        void_reason: r.void_reason,
    }
}

pub async fn entries(
    app: &App,
    p: &Principal,
    facility: Uuid,
    q: &PeriodQuery,
) -> AppResult<Vec<CashEntry>> {
    can_read(p, facility)?;
    let mut tx = app.facility_tx(facility).await?;
    let days = lookup::period(&mut tx, facility, q.from, q.to, "finance.period_invalid").await?;
    Ok(repo::entries(&mut tx, facility, None, Some(days))
        .await?
        .into_iter()
        .map(entry_dto)
        .collect())
}

async fn one_entry(tx: &mut Tx, facility: Uuid, id: Uuid) -> AppResult<CashEntry> {
    repo::entries(tx, facility, Some(id), None)
        .await?
        .into_iter()
        .next()
        .map(entry_dto)
        .ok_or(AppError::NotFound("finance.cash_entry_not_found"))
}

struct Entry<'a> {
    category_id: Uuid,
    day: Date,
    amount: Decimal,
    method: PayMethod,
    account_id: Option<Uuid>,
    party: Option<&'a str>,
    description: &'a str,
    reference: Option<&'a str>,
    request_id: Option<Uuid>,
}

/// Writes an entry down with its journal.
async fn enter(
    tx: &mut Tx,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    e: Entry<'_>,
) -> AppResult<Uuid> {
    let cat = category(tx, facility, e.category_id).await?;
    if !cat.is_active {
        return Err(AppError::invalid(
            "category_id",
            "finance.category_not_found",
        ));
    }
    let kind = CashKind::parse(&cat.kind).unwrap_or(CashKind::Expense);
    if e.request_id.is_some() && kind != CashKind::Expense {
        return Err(AppError::invalid("category_id", "finance.not_an_expense"));
    }
    let through = money_through(tx, facility, e.method, e.account_id).await?;
    let id = Uuid::now_v7();
    let (prefix, signed) = match kind {
        CashKind::Income => ("KM", e.amount),
        CashKind::Expense => ("KK", -e.amount),
    };
    let no = number(tx, facility, prefix).await?;
    repo::insert_entry(
        tx,
        &NewCashEntry {
            id,
            facility_id: facility,
            number: &no,
            kind: kind.as_str(),
            category_id: cat.id,
            entry_date: e.day,
            amount: e.amount,
            method: e.method.as_str(),
            account_id: e.account_id,
            party: e.party,
            description: e.description,
            reference: e.reference,
            request_id: e.request_id,
            created_by: p.user_id.0,
        },
    )
    .await?;
    record(
        tx,
        facility,
        Record {
            source: JournalSource::CashEntry,
            source_id: id,
            date: e.day,
            description: &format!("{} {no}: {}", cat.name, e.description),
            lines: vec![(through, signed), (account_key(cat.account_id), -signed)],
            by: Some(p.user_id.0),
        },
    )
    .await?;
    let mut r = audit_for(
        meta,
        p,
        facility,
        "finance.cash_entry.create",
        "cash_entry",
        id,
    );
    r.details = json!({ "number": no, "amount": signed.to_string() });
    audit::append(tx, &r).await?;
    Ok(id)
}

pub async fn create_entry(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    input: &CashEntryInput,
) -> AppResult<CashEntry> {
    p.require(FacilityId(facility), codes::CASH_MANAGE)?;
    let amount = positive("amount", input.amount)?;
    let description = validate::required("description", &input.description, 300)?;
    let party = validate::optional("party", input.party.as_deref(), 120)?;
    let reference = pay_reference(input.method, input.reference.as_deref())?;
    let mut tx = app.facility_tx(facility).await?;
    let day = money_day(&mut tx, facility, "entry_date", input.entry_date).await?;
    let id = enter(
        &mut tx,
        meta,
        p,
        facility,
        Entry {
            category_id: input.category_id,
            day,
            amount,
            method: input.method,
            account_id: input.account_id,
            party: party.as_deref(),
            description: &description,
            reference: reference.as_deref(),
            request_id: None,
        },
    )
    .await?;
    let out = one_entry(&mut tx, facility, id).await?;
    tx.commit().await?;
    Ok(out)
}

/// Cancels an entry and its journal. A request it paid out waits for its
/// payment again.
pub async fn void_entry(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
    input: &CashEntryVoid,
) -> AppResult<CashEntry> {
    p.require(FacilityId(facility), codes::CASH_MANAGE)?;
    let reason = validate::required("reason", &input.reason, 300)?;
    let mut tx = app.facility_tx(facility).await?;
    let entry = one_entry(&mut tx, facility, id).await?;
    if !repo::void_entry(&mut tx, facility, id, p.user_id.0, &reason).await? {
        return Err(AppError::Conflict("finance.already_voided"));
    }
    undo(
        &mut tx,
        facility,
        JournalSource::CashEntry,
        JournalSource::CashEntryVoid,
        id,
        &format!("Pembatalan {}: {reason}", entry.number),
        p.user_id.0,
    )
    .await?;
    if let Some(request) = entry.request_id {
        repo::set_request_status(
            &mut tx,
            facility,
            request,
            CostRequestStatus::Paid.as_str(),
            CostRequestStatus::Approved.as_str(),
        )
        .await?;
    }
    let mut r = audit_for(
        meta,
        p,
        facility,
        "finance.cash_entry.void",
        "cash_entry",
        id,
    );
    r.reason = Some(reason);
    audit::append(&mut tx, &r).await?;
    let out = one_entry(&mut tx, facility, id).await?;
    tx.commit().await?;
    Ok(out)
}

// ----- requests for a budget ----------------------------------------------------------------

/// Whether someone sees every request, not only their own.
fn sees_all(p: &Principal, facility: Uuid) -> bool {
    let f = FacilityId(facility);
    [
        codes::COST_APPROVE,
        codes::CASH_MANAGE,
        codes::FINANCE_REPORT,
    ]
    .iter()
    .any(|c| p.can(f, c))
}

fn request_dto(r: CostRequestRow, me: Uuid) -> CostRequest {
    CostRequest {
        id: r.id,
        number: r.number,
        unit_id: r.unit_id,
        unit_name: r.unit_name,
        urgency: CostUrgency::parse(&r.urgency).unwrap_or(CostUrgency::Normal),
        purpose: r.purpose,
        reason: r.reason,
        needed_on: r.needed_on,
        status: CostRequestStatus::parse(&r.status).unwrap_or(CostRequestStatus::Submitted),
        amount: r.amount,
        approved_amount: r.approved_amount,
        is_mine: r.created_by == me,
        created_by_name: r.created_by_name,
        created_at: r.created_at,
        decided_by_name: r.decided_by_name,
        decided_at: r.decided_at,
        decision_note: r.decision_note,
        paid_number: r.paid_number,
    }
}

pub async fn requests(
    app: &App,
    p: &Principal,
    facility: Uuid,
    q: &CostRequestQuery,
) -> AppResult<Vec<CostRequest>> {
    let all = sees_all(p, facility);
    if !all {
        p.require(FacilityId(facility), codes::COST_REQUEST)?;
    }
    let me = p.user_id.0;
    let mut tx = app.facility_tx(facility).await?;
    Ok(repo::requests(
        &mut tx,
        facility,
        None,
        (!all).then_some(me),
        q.status.map(CostRequestStatus::as_str),
    )
    .await?
    .into_iter()
    .map(|r| request_dto(r, me))
    .collect())
}

/// A request the user may see: their own, or any with the right to.
async fn request_detail(
    tx: &mut Tx,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
) -> AppResult<CostRequestDetail> {
    let me = p.user_id.0;
    let row = repo::requests(tx, facility, Some(id), None, None)
        .await?
        .into_iter()
        .next()
        .filter(|r| r.created_by == me || sees_all(p, facility))
        .ok_or(AppError::NotFound("finance.request_not_found"))?;
    let lines = repo::request_lines(tx, id)
        .await?
        .into_iter()
        .map(|l| CostRequestLine {
            amount: (l.quantity * l.unit_price).round_dp(2),
            description: l.description,
            quantity: l.quantity,
            unit: l.unit,
            unit_price: l.unit_price,
        })
        .collect();
    Ok(CostRequestDetail {
        request: request_dto(row, me),
        lines,
    })
}

pub async fn request(
    app: &App,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
) -> AppResult<CostRequestDetail> {
    if !sees_all(p, facility) {
        p.require(FacilityId(facility), codes::COST_REQUEST)?;
    }
    let mut tx = app.facility_tx(facility).await?;
    request_detail(&mut tx, p, facility, id).await
}

pub async fn create_request(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    input: &CostRequestInput,
) -> AppResult<CostRequestDetail> {
    p.require(FacilityId(facility), codes::COST_REQUEST)?;
    let purpose = validate::required("purpose", &input.purpose, 200)?;
    let reason = validate::optional("reason", input.reason.as_deref(), 2000)?;
    if input.lines.is_empty() || input.lines.len() > 100 {
        return Err(AppError::invalid("lines", "common.required"));
    }
    let mut lines = Vec::new();
    let mut total = Decimal::ZERO;
    for l in &input.lines {
        let quantity = positive("quantity", l.quantity)?;
        if l.unit_price.is_sign_negative() || l.unit_price.round_dp(2) != l.unit_price {
            return Err(AppError::invalid("unit_price", "billing.amount_invalid"));
        }
        total += (quantity * l.unit_price).round_dp(2);
        lines.push(CostLineRow {
            description: validate::required("description", &l.description, 200)?,
            quantity,
            unit: validate::optional("unit", l.unit.as_deref(), 30)?,
            unit_price: l.unit_price,
        });
    }
    let total = positive("lines", total)?;
    let mut tx = app.facility_tx(facility).await?;
    if let Some(unit) = input.unit_id {
        core::get_unit(&mut tx, facility, unit)
            .await?
            .ok_or(AppError::NotFound("facility.unit_not_found"))?;
    }
    let id = Uuid::now_v7();
    let no = number(&mut tx, facility, "PG").await?;
    repo::insert_request(
        &mut tx,
        &NewCostRequest {
            id,
            facility_id: facility,
            number: &no,
            unit_id: input.unit_id,
            urgency: input.urgency.as_str(),
            purpose: &purpose,
            reason: reason.as_deref(),
            needed_on: input.needed_on,
            amount: total,
            created_by: p.user_id.0,
        },
    )
    .await?;
    for (n, l) in lines.iter().enumerate() {
        let position = i16::try_from(n).unwrap_or(i16::MAX);
        repo::insert_request_line(&mut tx, facility, id, position, l).await?;
    }
    let mut r = audit_for(
        meta,
        p,
        facility,
        "finance.cost_request.create",
        "cost_request",
        id,
    );
    r.details = json!({ "number": no, "amount": total.to_string() });
    audit::append(&mut tx, &r).await?;
    let out = request_detail(&mut tx, p, facility, id).await?;
    tx.commit().await?;
    Ok(out)
}

pub async fn decide_request(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
    input: &CostRequestDecision,
) -> AppResult<CostRequestDetail> {
    p.require(FacilityId(facility), codes::COST_APPROVE)?;
    let mut tx = app.facility_tx(facility).await?;
    let asked = request_detail(&mut tx, p, facility, id)
        .await?
        .request
        .amount;
    let (approved, note, action) = if input.approve {
        let granted = positive("amount", input.amount.unwrap_or(asked))?;
        if granted > asked {
            return Err(AppError::invalid("amount", "finance.more_than_asked"));
        }
        (
            Some(granted),
            validate::optional("note", input.note.as_deref(), 1000)?,
            "finance.cost_request.approve",
        )
    } else {
        let why = input.note.as_deref().unwrap_or_default();
        (
            None,
            Some(validate::required("note", why, 1000)?),
            "finance.cost_request.reject",
        )
    };
    if !repo::decide_request(
        &mut tx,
        facility,
        id,
        approved,
        note.as_deref(),
        p.user_id.0,
    )
    .await?
    {
        return Err(AppError::Conflict("finance.already_decided"));
    }
    let mut r = audit_for(meta, p, facility, action, "cost_request", id);
    r.reason = note;
    r.details = json!({ "approved": approved.map(|a| a.to_string()) });
    audit::append(&mut tx, &r).await?;
    let out = request_detail(&mut tx, p, facility, id).await?;
    tx.commit().await?;
    Ok(out)
}

/// Takes back a request that was not paid out: the one who asked, or
/// someone who may approve.
pub async fn cancel_request(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
) -> AppResult<CostRequestDetail> {
    let f = FacilityId(facility);
    if !p.can(f, codes::COST_APPROVE) {
        p.require(f, codes::COST_REQUEST)?;
    }
    let mut tx = app.facility_tx(facility).await?;
    let now = request_detail(&mut tx, p, facility, id).await?.request;
    if !now.is_mine {
        p.require(f, codes::COST_APPROVE)?;
    }
    let open = matches!(
        now.status,
        CostRequestStatus::Submitted | CostRequestStatus::Approved
    );
    if !open
        || !repo::set_request_status(
            &mut tx,
            facility,
            id,
            now.status.as_str(),
            CostRequestStatus::Cancelled.as_str(),
        )
        .await?
    {
        return Err(AppError::Conflict("finance.already_decided"));
    }
    let r = audit_for(
        meta,
        p,
        facility,
        "finance.cost_request.cancel",
        "cost_request",
        id,
    );
    audit::append(&mut tx, &r).await?;
    let out = request_detail(&mut tx, p, facility, id).await?;
    tx.commit().await?;
    Ok(out)
}

pub async fn pay_request(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
    input: &CostRequestPayment,
) -> AppResult<CostRequestDetail> {
    p.require(FacilityId(facility), codes::CASH_MANAGE)?;
    let reference = pay_reference(input.method, input.reference.as_deref())?;
    let mut tx = app.facility_tx(facility).await?;
    let req = request_detail(&mut tx, p, facility, id).await?.request;
    if !repo::set_request_status(
        &mut tx,
        facility,
        id,
        CostRequestStatus::Approved.as_str(),
        CostRequestStatus::Paid.as_str(),
    )
    .await?
    {
        return Err(AppError::Conflict("finance.request_not_approved"));
    }
    let day = money_day(&mut tx, facility, "paid_on", input.paid_on).await?;
    enter(
        &mut tx,
        meta,
        p,
        facility,
        Entry {
            category_id: input.category_id,
            day,
            amount: req.approved_amount.unwrap_or(req.amount),
            method: input.method,
            account_id: input.account_id,
            party: Some(&req.created_by_name),
            description: &format!("{} ({})", req.purpose, req.number),
            reference: reference.as_deref(),
            request_id: Some(id),
        },
    )
    .await?;
    let out = request_detail(&mut tx, p, facility, id).await?;
    tx.commit().await?;
    Ok(out)
}
