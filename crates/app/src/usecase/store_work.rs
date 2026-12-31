// SPDX-License-Identifier: AGPL-3.0-or-later
//! The work of the pharmacy store beyond receiving, moving and counting:
//! goods given to the facility, handed to a unit, returned to the supplier
//! or destroyed; requests for stock; the check of receipts; and what to buy.

use super::payable::returned;
use super::stock::{active_store, book, bring_in, detail, items_required, number, pick, quantity};
use super::{audit_for, lookup, validate};
use crate::dto::{
    BatchQuantity, DisposalInput, DrugIndicators, GrantInput, IssueInput, PeriodQuery, PlanLine,
    PlanQuery, ReceiptCheckInput, StockDocumentDetail, StockRequest, StockRequestDetail,
    StockRequestEnd, StockRequestGrant, StockRequestInput, StockRequestItem, StockRequestQuery,
    SupplierReturnInput,
};
use crate::state::Tx;
use crate::{App, AppError, AppResult, RequestMeta};
use rosela_auth::authz::Principal;
use rosela_db::repo::store_work::{
    self as repo, NewRequest, NewStockDocument, RequestFilter, RequestRow,
};
use rosela_db::repo::{audit, core, pharmacy, stock};
use rosela_domain::ids::FacilityId;
use rosela_domain::permission::codes;
use rosela_domain::stock::{
    MovementKind, StockDocument, StockRequestStatus, request_number, to_buy,
};
use rust_decimal::Decimal;
use serde_json::json;
use std::collections::HashSet;
use time::{Date, Duration};
use uuid::Uuid;

/// Months of use the plan looks back on, and months the stock should last.
const PLAN_MONTHS: u8 = 3;
const PLAN_COVER: u8 = 1;
const DAYS_PER_MONTH: i64 = 30;

// ----- documents --------------------------------------------------------------------------

/// Starts a document of the store and returns its id and number.
async fn open_document(
    tx: &mut Tx,
    facility: Uuid,
    by: Uuid,
    kind: StockDocument,
    d: NewStockDocument<'_>,
) -> AppResult<(Uuid, String)> {
    let id = Uuid::now_v7();
    let no = number(tx, facility, kind).await?;
    repo::insert_document(
        tx,
        &NewStockDocument {
            id,
            facility_id: facility,
            number: &no,
            kind: kind.as_str(),
            created_by: by,
            ..d
        },
    )
    .await?;
    Ok((id, no))
}

fn blank<'a>(store: Uuid) -> NewStockDocument<'a> {
    NewStockDocument {
        id: Uuid::nil(),
        facility_id: Uuid::nil(),
        number: "",
        kind: "",
        store_id: store,
        unit_id: None,
        party: None,
        receipt_id: None,
        request_id: None,
        reason: None,
        note: None,
        created_by: Uuid::nil(),
    }
}

async fn finish(
    mut tx: Tx,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    action: &'static str,
    (id, no): (Uuid, String),
    details: serde_json::Value,
) -> AppResult<StockDocumentDetail> {
    let mut r = audit_for(meta, p, facility, action, "stock_document", id);
    r.details = json!({ "number": no, "of": details });
    audit::append(&mut tx, &r).await?;
    let out = detail(&mut tx, facility, id).await?;
    tx.commit().await?;
    Ok(out)
}

/// Records goods given to the facility, by batch, at their estimated value.
pub async fn grant(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    input: &GrantInput,
) -> AppResult<StockDocumentDetail> {
    p.require(FacilityId(facility), codes::STOCK_MANAGE)?;
    items_required(input.items.len())?;
    let party = validate::required("party", &input.party, 200)?;
    let note = validate::optional("note", input.note.as_deref(), 1000)?;
    let mut tx = app.facility_tx(facility).await?;
    let store = active_store(&mut tx, facility, input.store_id, "store_id").await?;
    let today = core::facility_today(&mut tx, facility).await?.0;
    let doc = open_document(
        &mut tx,
        facility,
        p.user_id.0,
        StockDocument::Grant,
        NewStockDocument {
            party: Some(&party),
            note: note.as_deref(),
            ..blank(store.id)
        },
    )
    .await?;
    for item in &input.items {
        let (batch, q) = bring_in(
            &mut tx,
            facility,
            store.id,
            today,
            item,
            MovementKind::Grant,
            (doc.0, &doc.1),
            p.user_id.0,
        )
        .await?;
        let cost = item.unit_cost.round_dp(2);
        repo::insert_document_item(&mut tx, facility, doc.0, batch, item.drug_id, q, cost).await?;
    }
    let details = json!({ "from": party, "items": input.items.len() });
    finish(tx, meta, p, facility, "pharmacy.stock.grant", doc, details).await
}

/// Takes batches out of a store for a document. `price` gives the price of
/// a batch where it is not the last one paid.
#[allow(clippy::too_many_arguments)]
async fn take_out(
    tx: &mut Tx,
    facility: Uuid,
    by: Uuid,
    store: Uuid,
    kind: MovementKind,
    doc: &(Uuid, String),
    items: &[BatchQuantity],
    receipt: Option<Uuid>,
) -> AppResult<Decimal> {
    let today = core::facility_today(tx, facility).await?.0;
    let mut seen = HashSet::new();
    let mut value = Decimal::ZERO;
    for item in items {
        if !seen.insert(item.batch_id) {
            return Err(AppError::invalid("items", "stock.duplicate_line"));
        }
        let q = quantity("quantity", item.quantity, false)?;
        let lot = stock::lock_lot(tx, facility, store, item.batch_id)
            .await?
            .ok_or(AppError::NotFound("stock.batch_not_found"))?;
        if kind == MovementKind::Issue && lot.expiry_date < today {
            return Err(AppError::invalid("items", "stock.batch_expired"));
        }
        if lot.quantity < q {
            return Err(AppError::invalid("items", "stock.insufficient"));
        }
        let cost = match receipt {
            Some(r) => {
                let (left, cost) = repo::returnable(tx, facility, r, lot.batch_id)
                    .await?
                    .ok_or(AppError::invalid("items", "stock.not_on_receipt"))?;
                if q > left {
                    return Err(AppError::invalid("items", "stock.more_than_received"));
                }
                cost
            }
            None => repo::batch_cost(tx, lot.batch_id).await?,
        };
        value += (q * cost).round_dp(2);
        repo::insert_document_item(tx, facility, doc.0, lot.batch_id, lot.drug_id, q, cost).await?;
        book(
            tx,
            facility,
            store,
            lot.batch_id,
            lot.drug_id,
            kind,
            -q,
            (doc.0, &doc.1),
            by,
        )
        .await?;
    }
    Ok(value)
}

/// Hands batches to a unit that uses them up.
pub async fn issue(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    input: &IssueInput,
) -> AppResult<StockDocumentDetail> {
    p.require(FacilityId(facility), codes::STOCK_MANAGE)?;
    items_required(input.items.len())?;
    let note = validate::optional("note", input.note.as_deref(), 1000)?;
    let mut tx = app.facility_tx(facility).await?;
    let store = active_store(&mut tx, facility, input.store_id, "store_id").await?;
    active_unit(&mut tx, facility, input.unit_id).await?;
    let doc = open_document(
        &mut tx,
        facility,
        p.user_id.0,
        StockDocument::Issue,
        NewStockDocument {
            unit_id: Some(input.unit_id),
            note: note.as_deref(),
            ..blank(store.id)
        },
    )
    .await?;
    take_out(
        &mut tx,
        facility,
        p.user_id.0,
        store.id,
        MovementKind::Issue,
        &doc,
        &input.items,
        None,
    )
    .await?;
    let details = json!({ "unit_id": input.unit_id, "items": input.items.len() });
    finish(tx, meta, p, facility, "pharmacy.stock.issue", doc, details).await
}

/// Takes damaged, expired or lost goods out of the stock.
pub async fn dispose(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    input: &DisposalInput,
) -> AppResult<StockDocumentDetail> {
    p.require(FacilityId(facility), codes::STOCK_MANAGE)?;
    items_required(input.items.len())?;
    let reason = validate::required("reason", &input.reason, 500)?;
    let note = validate::optional("note", input.note.as_deref(), 1000)?;
    let mut tx = app.facility_tx(facility).await?;
    let store = active_store(&mut tx, facility, input.store_id, "store_id").await?;
    let doc = open_document(
        &mut tx,
        facility,
        p.user_id.0,
        StockDocument::Disposal,
        NewStockDocument {
            reason: Some(&reason),
            note: note.as_deref(),
            ..blank(store.id)
        },
    )
    .await?;
    let value = take_out(
        &mut tx,
        facility,
        p.user_id.0,
        store.id,
        MovementKind::Disposal,
        &doc,
        &input.items,
        None,
    )
    .await?;
    let details = json!({ "reason": reason, "value": value.to_string() });
    finish(
        tx,
        meta,
        p,
        facility,
        "pharmacy.stock.dispose",
        doc,
        details,
    )
    .await
}

/// Sends goods of a receipt back to the supplier. While the receipt is not
/// paid, what is owed for it goes down by their price.
pub async fn return_to_supplier(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    input: &SupplierReturnInput,
) -> AppResult<StockDocumentDetail> {
    p.require(FacilityId(facility), codes::STOCK_MANAGE)?;
    items_required(input.items.len())?;
    let reason = validate::required("reason", &input.reason, 500)?;
    let note = validate::optional("note", input.note.as_deref(), 1000)?;
    let mut tx = app.facility_tx(facility).await?;
    let store = active_store(&mut tx, facility, input.store_id, "store_id").await?;
    repo::receipt_state(&mut tx, facility, input.receipt_id)
        .await?
        .ok_or(AppError::NotFound("stock.document_not_found"))?;
    let doc = open_document(
        &mut tx,
        facility,
        p.user_id.0,
        StockDocument::SupplierReturn,
        NewStockDocument {
            receipt_id: Some(input.receipt_id),
            reason: Some(&reason),
            note: note.as_deref(),
            ..blank(store.id)
        },
    )
    .await?;
    let value = take_out(
        &mut tx,
        facility,
        p.user_id.0,
        store.id,
        MovementKind::SupplierReturn,
        &doc,
        &input.items,
        Some(input.receipt_id),
    )
    .await?;
    let off = returned(&mut tx, facility, p.user_id.0, input.receipt_id, value).await?;
    let details = json!({
        "reason": reason,
        "value": value.to_string(),
        "off_debt": off.to_string(),
    });
    finish(
        tx,
        meta,
        p,
        facility,
        "pharmacy.stock.return_to_supplier",
        doc,
        details,
    )
    .await
}

/// Notes that a receipt was checked, by someone other than who took it in.
pub async fn check_receipt(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
    input: &ReceiptCheckInput,
) -> AppResult<StockDocumentDetail> {
    p.require(FacilityId(facility), codes::RECEIPT_VERIFY)?;
    let note = validate::optional("note", input.note.as_deref(), 500)?;
    let mut tx = app.facility_tx(facility).await?;
    let (received_by, verified) = repo::receipt_state(&mut tx, facility, id)
        .await?
        .ok_or(AppError::NotFound("stock.document_not_found"))?;
    if received_by == p.user_id.0 {
        return Err(AppError::Conflict("stock.own_receipt"));
    }
    if verified
        || !repo::verify_receipt(&mut tx, facility, id, p.user_id.0, note.as_deref()).await?
    {
        return Err(AppError::Conflict("stock.already_checked"));
    }
    let mut r = audit_for(
        meta,
        p,
        facility,
        "pharmacy.receipt.check",
        "stock_receipt",
        id,
    );
    r.reason = note;
    audit::append(&mut tx, &r).await?;
    let out = detail(&mut tx, facility, id).await?;
    tx.commit().await?;
    Ok(out)
}

// ----- requests ---------------------------------------------------------------------------

async fn active_unit(tx: &mut Tx, facility: Uuid, id: Uuid) -> AppResult<()> {
    core::get_unit(tx, facility, id)
        .await?
        .filter(|u| u.is_active)
        .map(|_| ())
        .ok_or(AppError::NotFound("core.unit_not_found"))
}

fn request_dto(r: RequestRow, viewer: Uuid) -> StockRequest {
    StockRequest {
        id: r.id,
        number: r.number,
        store_id: r.store_id,
        store_name: r.store_name,
        to_store_id: r.to_store_id,
        unit_id: r.unit_id,
        for_name: r.for_name,
        urgent: r.urgent,
        note: r.note,
        status: StockRequestStatus::parse(&r.status).unwrap_or(StockRequestStatus::Submitted),
        requested_by_name: r.requested_by_name,
        requested_at: r.requested_at,
        decided_by_name: r.decided_by_name,
        decided_at: r.decided_at,
        decision_note: r.decision_note,
        item_count: r.item_count,
        document_number: r.document_number,
        mine: r.requested_by == viewer,
    }
}

/// Whose requests someone sees: everyone's with the right to see the stock,
/// or else their own.
fn whose(p: &Principal, facility: Uuid) -> AppResult<Option<Uuid>> {
    if p.can(FacilityId(facility), codes::STOCK_READ) {
        return Ok(None);
    }
    p.require(FacilityId(facility), codes::STOCK_REQUEST)?;
    Ok(Some(p.user_id.0))
}

pub async fn requests(
    app: &App,
    p: &Principal,
    facility: Uuid,
    q: &StockRequestQuery,
) -> AppResult<Vec<StockRequest>> {
    let requested_by = whose(p, facility)?;
    let mut tx = app.facility_tx(facility).await?;
    let filter = RequestFilter {
        id: None,
        status: q.status.map(StockRequestStatus::as_str),
        requested_by,
        from: q.from,
        to: q.to,
    };
    Ok(repo::requests(&mut tx, facility, &filter)
        .await?
        .into_iter()
        .map(|r| request_dto(r, p.user_id.0))
        .collect())
}

async fn request_detail(
    tx: &mut Tx,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
) -> AppResult<StockRequestDetail> {
    let filter = RequestFilter {
        id: Some(id),
        requested_by: whose(p, facility)?,
        ..RequestFilter::default()
    };
    let request = repo::requests(tx, facility, &filter)
        .await?
        .pop()
        .map(|r| request_dto(r, p.user_id.0))
        .ok_or(AppError::NotFound("stock.request_not_found"))?;
    let today = core::facility_today(tx, facility).await?.0;
    let items = repo::request_items(tx, facility, id, today)
        .await?
        .into_iter()
        .map(|i| StockRequestItem {
            id: i.id,
            drug_id: i.drug_id,
            drug_name: i.drug_name,
            strength: i.strength,
            unit: i.unit,
            quantity: i.quantity,
            granted: i.granted,
            available: i.available,
        })
        .collect();
    Ok(StockRequestDetail { request, items })
}

pub async fn request(
    app: &App,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
) -> AppResult<StockRequestDetail> {
    let mut tx = app.facility_tx(facility).await?;
    request_detail(&mut tx, p, facility, id).await
}

/// Asks a store for stock, for another store or for a unit to use up.
pub async fn create_request(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    input: &StockRequestInput,
) -> AppResult<StockRequestDetail> {
    p.require(FacilityId(facility), codes::STOCK_REQUEST)?;
    items_required(input.items.len())?;
    let note = validate::optional("note", input.note.as_deref(), 1000)?;
    if input.to_store_id.is_some() == input.unit_id.is_some() {
        return Err(AppError::invalid("unit_id", "stock.request_for_whom"));
    }
    if input.to_store_id == Some(input.store_id) {
        return Err(AppError::invalid("to_store_id", "stock.same_store"));
    }
    let mut tx = app.facility_tx(facility).await?;
    active_store(&mut tx, facility, input.store_id, "store_id").await?;
    if let Some(store) = input.to_store_id {
        active_store(&mut tx, facility, store, "to_store_id").await?;
    }
    if let Some(unit) = input.unit_id {
        active_unit(&mut tx, facility, unit).await?;
    }
    let mut items = Vec::new();
    for item in &input.items {
        if items.iter().any(|(drug, _)| *drug == item.drug_id) {
            return Err(AppError::invalid("items", "stock.duplicate_line"));
        }
        pharmacy::get_drug(&mut tx, facility, item.drug_id)
            .await?
            .filter(|d| d.is_active)
            .ok_or(AppError::NotFound("pharmacy.drug_not_found"))?;
        items.push((item.drug_id, quantity("quantity", item.quantity, false)?));
    }
    let id = Uuid::now_v7();
    let year = core::facility_today(&mut tx, facility).await?.0.year();
    let n = stock::next_number(&mut tx, facility, "stock_request", year).await?;
    let no = request_number(year, n);
    repo::insert_request(
        &mut tx,
        &NewRequest {
            id,
            facility_id: facility,
            number: &no,
            store_id: input.store_id,
            to_store_id: input.to_store_id,
            unit_id: input.unit_id,
            urgent: input.urgent,
            note: note.as_deref(),
            requested_by: p.user_id.0,
        },
        &items,
    )
    .await?;
    let mut r = audit_for(
        meta,
        p,
        facility,
        "pharmacy.stock_request.create",
        "stock_request",
        id,
    );
    r.details = json!({ "number": no, "items": items.len() });
    audit::append(&mut tx, &r).await?;
    let out = request_detail(&mut tx, p, facility, id).await?;
    tx.commit().await?;
    Ok(out)
}

/// Ends a waiting request, or fails when it no longer waits.
async fn end_request(
    tx: &mut Tx,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
    status: StockRequestStatus,
    note: Option<&str>,
) -> AppResult<()> {
    if !repo::decide_request(tx, facility, id, status.as_str(), p.user_id.0, note).await? {
        return Err(AppError::Conflict("stock.request_closed"));
    }
    Ok(())
}

/// Hands over what was asked, all or part of it, from the batches that
/// expire first. It becomes a transfer to the store or an issue to the unit
/// that asked.
pub async fn fulfil(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
    input: &StockRequestGrant,
) -> AppResult<StockRequestDetail> {
    p.require(FacilityId(facility), codes::STOCK_MANAGE)?;
    let note = validate::optional("note", input.note.as_deref(), 500)?;
    let mut tx = app.facility_tx(facility).await?;
    let asked = request_detail(&mut tx, p, facility, id).await?;
    let q = &asked.request;
    end_request(
        &mut tx,
        p,
        facility,
        id,
        StockRequestStatus::Done,
        note.as_deref(),
    )
    .await?;
    let store = active_store(&mut tx, facility, q.store_id, "store_id").await?;
    if input
        .items
        .iter()
        .any(|g| asked.items.iter().all(|i| i.id != g.item_id))
    {
        return Err(AppError::NotFound("stock.request_not_found"));
    }
    let mut needs = Vec::new();
    for item in &asked.items {
        let granted = match input.items.iter().find(|g| g.item_id == item.id) {
            Some(g) => quantity("granted", g.granted, true)?,
            None => item.quantity,
        };
        if granted > item.quantity {
            return Err(AppError::invalid("granted", "stock.more_than_asked"));
        }
        repo::grant_item(&mut tx, item.id, granted).await?;
        if !granted.is_zero() {
            needs.push((item.drug_id, granted));
        }
    }
    if needs.is_empty() {
        return Err(AppError::invalid("items", "stock.nothing_granted"));
    }
    let taken = pick(&mut tx, facility, store.id, &needs).await?;
    let by = p.user_id.0;
    let doc = if let Some(to) = q.to_store_id {
        let doc = Uuid::now_v7();
        let no = number(&mut tx, facility, StockDocument::Transfer).await?;
        stock::insert_transfer(
            &mut tx,
            doc,
            facility,
            &no,
            store.id,
            to,
            note.as_deref(),
            Some(id),
            by,
        )
        .await?;
        (doc, no)
    } else {
        open_document(
            &mut tx,
            facility,
            by,
            StockDocument::Issue,
            NewStockDocument {
                unit_id: q.unit_id,
                request_id: Some(id),
                note: note.as_deref(),
                ..blank(store.id)
            },
        )
        .await?
    };
    let reference = (doc.0, doc.1.as_str());
    for ((drug, _), batches) in needs.iter().zip(taken) {
        for (batch, n) in batches {
            let out = if let Some(to) = q.to_store_id {
                stock::insert_transfer_item(&mut tx, facility, doc.0, batch, *drug, n).await?;
                let kind = MovementKind::TransferIn;
                book(&mut tx, facility, to, batch, *drug, kind, n, reference, by).await?;
                MovementKind::TransferOut
            } else {
                let cost = repo::batch_cost(&mut tx, batch).await?;
                repo::insert_document_item(&mut tx, facility, doc.0, batch, *drug, n, cost).await?;
                MovementKind::Issue
            };
            book(
                &mut tx, facility, store.id, batch, *drug, out, -n, reference, by,
            )
            .await?;
        }
    }
    let mut r = audit_for(
        meta,
        p,
        facility,
        "pharmacy.stock_request.fulfil",
        "stock_request",
        id,
    );
    r.details = json!({ "number": q.number, "document": doc.1 });
    audit::append(&mut tx, &r).await?;
    let out = request_detail(&mut tx, p, facility, id).await?;
    tx.commit().await?;
    Ok(out)
}

pub async fn reject(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
    input: &StockRequestEnd,
) -> AppResult<StockRequestDetail> {
    p.require(FacilityId(facility), codes::STOCK_MANAGE)?;
    let note = validate::required("note", input.note.as_deref().unwrap_or_default(), 500)?;
    let mut tx = app.facility_tx(facility).await?;
    request_detail(&mut tx, p, facility, id).await?;
    end_request(
        &mut tx,
        p,
        facility,
        id,
        StockRequestStatus::Rejected,
        Some(&note),
    )
    .await?;
    let mut r = audit_for(
        meta,
        p,
        facility,
        "pharmacy.stock_request.reject",
        "stock_request",
        id,
    );
    r.reason = Some(note);
    audit::append(&mut tx, &r).await?;
    let out = request_detail(&mut tx, p, facility, id).await?;
    tx.commit().await?;
    Ok(out)
}

/// Withdraws a request that still waits; only whoever asked can.
pub async fn cancel(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
    input: &StockRequestEnd,
) -> AppResult<StockRequestDetail> {
    p.require(FacilityId(facility), codes::STOCK_REQUEST)?;
    let note = validate::optional("note", input.note.as_deref(), 500)?;
    let mut tx = app.facility_tx(facility).await?;
    if !request_detail(&mut tx, p, facility, id).await?.request.mine {
        return Err(AppError::Conflict("stock.not_your_request"));
    }
    end_request(
        &mut tx,
        p,
        facility,
        id,
        StockRequestStatus::Cancelled,
        note.as_deref(),
    )
    .await?;
    let mut r = audit_for(
        meta,
        p,
        facility,
        "pharmacy.stock_request.cancel",
        "stock_request",
        id,
    );
    r.reason = note;
    audit::append(&mut tx, &r).await?;
    let out = request_detail(&mut tx, p, facility, id).await?;
    tx.commit().await?;
    Ok(out)
}

// ----- planning ---------------------------------------------------------------------------

/// What to buy: each drug's stock, its use over the last months and how
/// much brings it to the wanted cover on top of its minimum.
pub async fn plan(
    app: &App,
    p: &Principal,
    facility: Uuid,
    q: &PlanQuery,
) -> AppResult<Vec<PlanLine>> {
    p.require(FacilityId(facility), codes::STOCK_READ)?;
    let months = q.months.unwrap_or(PLAN_MONTHS);
    let cover = q.cover.unwrap_or(PLAN_COVER);
    if !(1..=24).contains(&months) || !(1..=12).contains(&cover) {
        return Err(AppError::invalid("months", "stock.months_invalid"));
    }
    let mut tx = app.facility_tx(facility).await?;
    let today: Date = core::facility_today(&mut tx, facility).await?.0;
    let from = today - Duration::days(DAYS_PER_MONTH * i64::from(months) - 1);
    Ok(repo::plan(&mut tx, facility, from, today)
        .await?
        .into_iter()
        .map(|r| {
            let monthly = r.used / Decimal::from(months);
            let buy = to_buy(
                monthly,
                Decimal::from(cover),
                r.min_stock,
                r.stock,
                r.per_purchase,
            );
            PlanLine {
                drug_id: r.drug_id,
                code: r.code,
                name: r.name,
                strength: r.strength,
                unit: r.unit,
                purchase_unit: r.purchase_unit,
                per_purchase: r.per_purchase,
                min_stock: r.min_stock,
                stock: r.stock,
                used: r.used,
                monthly_use: monthly.round_dp(2),
                months_left: (!monthly.is_zero()).then(|| (r.stock / monthly).round_dp(1)),
                last_used: r.last_used,
                to_buy: buy,
                unit_cost: r.unit_cost,
                cost: (buy * r.unit_cost).round_dp(2),
            }
        })
        .collect())
}

/// Figures of drug management over a period, as asked for in the yearly
/// evaluation of the pharmacy.
pub async fn indicators(
    app: &App,
    p: &Principal,
    facility: Uuid,
    q: &PeriodQuery,
) -> AppResult<DrugIndicators> {
    p.require(FacilityId(facility), codes::STOCK_READ)?;
    let mut tx = app.facility_tx(facility).await?;
    let (from, to) =
        lookup::period(&mut tx, facility, q.from, q.to, "stats.range_reversed").await?;
    let r = repo::indicators(&mut tx, facility, from, to).await?;
    let average = (r.opening_value + r.closing_value) / Decimal::TWO;
    let days = Decimal::from((to - from).whole_days() + 1);
    let monthly = r.used_value * Decimal::from(DAYS_PER_MONTH) / days;
    Ok(DrugIndicators {
        from,
        to,
        drugs: r.drugs,
        in_stock: r.in_stock,
        below_minimum: r.below_minimum,
        idle: r.idle,
        stock_value: r.closing_value.round_dp(2),
        expired_value: r.expired_value.round_dp(2),
        used_value: r.used_value.round_dp(2),
        turnover: (!average.is_zero()).then(|| (r.used_value / average).round_dp(2)),
        months_of_stock: (!monthly.is_zero()).then(|| (r.closing_value / monthly).round_dp(1)),
    })
}
