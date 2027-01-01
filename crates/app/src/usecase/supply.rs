// SPDX-License-Identifier: AGPL-3.0-or-later
//! Supplies other than drugs: items and stock, requests of the units,
//! purchase proposals and orders (for drugs too), receipts, grants, issues,
//! returns, disposals and counts.
//!
//! A document that moves stock does so when it is made and never changes. A
//! mistake is put right with the opposite document or a count.

use super::{audit_for, validate};
use crate::dto::{
    SupplyCheck, SupplyClose, SupplyDecision, SupplyDocument, SupplyDocumentEntry,
    SupplyDocumentInput, SupplyDocumentKind as Kind, SupplyDocumentQuery, SupplyDomain, SupplyItem,
    SupplyItemInput, SupplyLine, SupplyLineInput, SupplyMovement, SupplyStatus as Status,
};
use crate::state::Tx;
use crate::usecase::payable::{Received, received};
use crate::{App, AppError, AppResult, RequestMeta};
use rosela_auth::authz::Principal;
use rosela_db::repo::supply::{self as repo, DocumentFilter, DocumentRow, ItemRow, LineRow};
use rosela_db::repo::{core, emr, pharmacy, stock};
use rosela_domain::facility::validate_code;
use rosela_domain::finance::PurchaseDomain;
use rosela_domain::ids::FacilityId;
use rosela_domain::permission::codes;
use rust_decimal::Decimal;
use std::collections::HashSet;
use time::OffsetDateTime;
use uuid::Uuid;

const MAX_LINES: usize = 200;
const LIST_LIMIT: i64 = 1000;
const MOVEMENT_LIMIT: i64 = 500;

impl Kind {
    fn prefix(self) -> &'static str {
        match self {
            Self::Request => "PB",
            Self::Proposal => "PP",
            Self::Order => "SP",
            Self::Receipt => "TB",
            Self::Grant => "HB",
            Self::Issue => "BK",
            Self::SupplierReturn => "RS",
            Self::Disposal => "BM",
            Self::Count => "OB",
            Self::Sale => "TK",
            Self::SaleReturn => "RT",
        }
    }

    /// Needs a decision before anyone acts on it.
    fn is_decided(self) -> bool {
        matches!(self, Self::Request | Self::Proposal)
    }

    /// What a document of this kind may follow.
    fn follows(self) -> Option<Self> {
        match self {
            Self::Issue => Some(Self::Request),
            Self::Order => Some(Self::Proposal),
            Self::Receipt => Some(Self::Order),
            _ => None,
        }
    }

    fn has_supplier(self) -> bool {
        matches!(self, Self::Order | Self::Receipt | Self::SupplierReturn)
    }

    fn has_cost(self) -> bool {
        matches!(
            self,
            Self::Proposal | Self::Order | Self::Receipt | Self::Grant
        )
    }
}

fn amount(field: &'static str, q: Decimal, zero: bool) -> AppResult<Decimal> {
    if q.is_sign_negative() || q.scale() > 2 || (!zero && q.is_zero()) {
        return Err(AppError::invalid(field, "stock.quantity_invalid"));
    }
    Ok(q)
}

// ----- items ----------------------------------------------------------------------

fn item_dto(r: ItemRow) -> SupplyItem {
    SupplyItem {
        id: r.id,
        domain: SupplyDomain::parse(&r.domain).unwrap_or(SupplyDomain::General),
        code: r.code,
        name: r.name,
        kind: r.kind,
        unit: r.unit,
        min_stock: r.min_stock,
        is_active: r.is_active,
        quantity: r.quantity,
        unit_cost: r.unit_cost,
    }
}

/// Who asks for goods picks from the same list.
pub async fn items(
    app: &App,
    p: &Principal,
    facility: Uuid,
    domain: SupplyDomain,
) -> AppResult<Vec<SupplyItem>> {
    let f = FacilityId(facility);
    if !p.can(f, codes::SUPPLY_REQUEST) {
        p.require(f, codes::SUPPLY_READ)?;
    }
    let mut tx = app.facility_tx(facility).await?;
    Ok(repo::items(&mut tx, facility, domain.as_str())
        .await?
        .into_iter()
        .map(item_dto)
        .collect())
}

fn item_row(facility: Uuid, id: Uuid, input: &SupplyItemInput) -> AppResult<ItemRow> {
    if input.domain == SupplyDomain::Pharmacy {
        return Err(AppError::invalid("domain", "supply.drugs_elsewhere"));
    }
    let code = input.code.trim().to_uppercase();
    validate_code("code", &code)?;
    Ok(ItemRow {
        id,
        facility_id: facility,
        domain: input.domain.as_str().into(),
        code,
        name: validate::required("name", &input.name, 200)?,
        kind: validate::optional("kind", input.kind.as_deref(), 60)?,
        unit: validate::required("unit", &input.unit, 30)?,
        min_stock: amount("min_stock", input.min_stock, true)?,
        is_active: input.is_active,
        quantity: Decimal::ZERO,
        unit_cost: Decimal::ZERO,
    })
}

pub async fn create_item(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    input: &SupplyItemInput,
) -> AppResult<SupplyItem> {
    p.require(FacilityId(facility), codes::SUPPLY_MANAGE)?;
    let row = item_row(facility, Uuid::now_v7(), input)?;
    let mut tx = app.facility_tx(facility).await?;
    repo::insert_item(&mut tx, &row).await?;
    let a = audit_for(
        meta,
        p,
        facility,
        "supply.item.create",
        "supply_item",
        row.id,
    );
    rosela_db::repo::audit::append(&mut tx, &a).await?;
    tx.commit().await?;
    Ok(item_dto(row))
}

pub async fn update_item(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
    input: &SupplyItemInput,
) -> AppResult<SupplyItem> {
    p.require(FacilityId(facility), codes::SUPPLY_MANAGE)?;
    let mut tx = app.facility_tx(facility).await?;
    let before = repo::lock_item(&mut tx, facility, id)
        .await?
        .ok_or(AppError::NotFound("supply.item_not_found"))?;
    if before.domain != input.domain.as_str() {
        return Err(AppError::invalid("domain", "supply.domain_fixed"));
    }
    let row = ItemRow {
        quantity: before.quantity,
        unit_cost: before.unit_cost,
        ..item_row(facility, id, input)?
    };
    repo::update_item(&mut tx, &row).await?;
    let a = audit_for(meta, p, facility, "supply.item.update", "supply_item", id);
    rosela_db::repo::audit::append(&mut tx, &a).await?;
    tx.commit().await?;
    Ok(item_dto(row))
}

pub async fn movements(
    app: &App,
    p: &Principal,
    facility: Uuid,
    item: Uuid,
) -> AppResult<Vec<SupplyMovement>> {
    p.require(FacilityId(facility), codes::SUPPLY_READ)?;
    let mut tx = app.facility_tx(facility).await?;
    Ok(repo::movements(&mut tx, facility, item, MOVEMENT_LIMIT)
        .await?
        .into_iter()
        .map(|m| SupplyMovement {
            document_id: m.document_id,
            document_kind: Kind::parse(&m.document_kind).unwrap_or(Kind::Count),
            number: m.number,
            unit_name: m.unit_name,
            supplier_name: m.supplier_name,
            quantity: m.quantity,
            balance_after: m.balance_after,
            unit_cost: m.unit_cost,
            created_at: m.created_at,
        })
        .collect())
}

// ----- documents ------------------------------------------------------------------

fn entry(r: &DocumentRow) -> SupplyDocumentEntry {
    SupplyDocumentEntry {
        id: r.id,
        domain: SupplyDomain::parse(&r.domain).unwrap_or(SupplyDomain::General),
        kind: Kind::parse(&r.kind).unwrap_or(Kind::Count),
        number: r.number.clone(),
        status: Status::parse(&r.status).unwrap_or(Status::Done),
        document_date: r.document_date,
        unit_name: r.unit_name.clone(),
        supplier_name: r.supplier_name.clone(),
        reference_no: r.reference_no.clone(),
        urgent: r.urgent,
        created_by_name: r.created_by_name.clone(),
        total: r.total,
    }
}

/// Everyone's documents (`None`), or only what the viewer asked for.
fn whose(p: &Principal, facility: Uuid) -> AppResult<Option<Uuid>> {
    let f = FacilityId(facility);
    if p.can(f, codes::SUPPLY_READ) || p.can(f, codes::SUPPLY_APPROVE) {
        return Ok(None);
    }
    p.require(f, codes::SUPPLY_REQUEST)?;
    Ok(Some(p.user_id.0))
}

pub async fn documents(
    app: &App,
    p: &Principal,
    facility: Uuid,
    q: &SupplyDocumentQuery,
) -> AppResult<Vec<SupplyDocumentEntry>> {
    let filter = DocumentFilter {
        id: None,
        domain: q.domain.map(SupplyDomain::as_str),
        kind: q.kind.map(Kind::as_str),
        status: q.status.map(Status::as_str),
        from: q.from,
        to: q.to,
        created_by: whose(p, facility)?,
    };
    let mut tx = app.facility_tx(facility).await?;
    Ok(repo::documents(&mut tx, facility, filter, LIST_LIMIT)
        .await?
        .iter()
        .map(entry)
        .collect())
}

async fn detail(tx: &mut Tx, p: &Principal, facility: Uuid, id: Uuid) -> AppResult<SupplyDocument> {
    let filter = DocumentFilter {
        id: Some(id),
        created_by: whose(p, facility)?,
        ..DocumentFilter::default()
    };
    let r = repo::documents(tx, facility, filter, 1)
        .await?
        .pop()
        .ok_or(AppError::NotFound("supply.document_not_found"))?;
    let lines = repo::lines(tx, facility, id)
        .await?
        .into_iter()
        .filter_map(|l| {
            Some(SupplyLine {
                id: l.id,
                item_id: l.item_id.or(l.drug_id)?,
                code: l.code,
                name: l.name,
                unit: l.unit,
                quantity: l.quantity,
                approved: l.approved,
                before: l.before,
                unit_cost: l.unit_cost,
                fulfilled: l.fulfilled,
            })
        })
        .collect();
    Ok(SupplyDocument {
        entry: entry(&r),
        unit_id: r.unit_id,
        supplier_id: r.supplier_id,
        source_id: r.source_id,
        source_number: r.source_number,
        note: r.note,
        created_at: r.created_at,
        decided_by_name: r.decided_by_name,
        decided_at: r.decided_at,
        decision_note: r.decision_note,
        lines,
    })
}

pub async fn document(
    app: &App,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
) -> AppResult<SupplyDocument> {
    let mut tx = app.facility_tx(facility).await?;
    detail(&mut tx, p, facility, id).await
}

/// Checks what a document must name, and returns the one it follows.
async fn check(
    tx: &mut Tx,
    facility: Uuid,
    input: &SupplyDocumentInput,
) -> AppResult<Option<Uuid>> {
    let kind = input.kind;
    if input.domain == SupplyDomain::Pharmacy && !matches!(kind, Kind::Proposal | Kind::Order) {
        return Err(AppError::invalid("kind", "supply.drugs_elsewhere"));
    }
    if matches!(kind, Kind::Sale | Kind::SaleReturn) {
        return Err(AppError::invalid("kind", "shop.sell_in_shop"));
    }
    if input.lines.is_empty() || input.lines.len() > MAX_LINES {
        return Err(AppError::invalid("lines", "stock.items_required"));
    }
    let named: HashSet<Uuid> = input.lines.iter().map(|l| l.item_id).collect();
    if named.len() < input.lines.len() {
        return Err(AppError::invalid("lines", "stock.duplicate_line"));
    }
    match input.unit_id {
        Some(unit) => {
            core::get_unit(tx, facility, unit)
                .await?
                .filter(|u| u.is_active)
                .ok_or(AppError::NotFound("core.unit_not_found"))?;
        }
        None if matches!(kind, Kind::Request | Kind::Issue) => {
            return Err(AppError::invalid("unit_id", "common.required"));
        }
        None => {}
    }
    match input.supplier_id {
        Some(supplier) if kind.has_supplier() => {
            stock::get_supplier(tx, facility, supplier)
                .await?
                .filter(|s| s.is_active)
                .ok_or(AppError::NotFound("stock.supplier_not_found"))?;
        }
        Some(_) => return Err(AppError::invalid("supplier_id", "supply.no_supplier")),
        None if kind.has_supplier() => {
            return Err(AppError::invalid("supplier_id", "common.required"));
        }
        None => {}
    }
    let Some(source) = input.source_id else {
        return Ok(None);
    };
    let status = repo::lock_document(tx, facility, source)
        .await?
        .ok_or(AppError::NotFound("supply.document_not_found"))?;
    let filter = DocumentFilter {
        id: Some(source),
        ..DocumentFilter::default()
    };
    let found = repo::documents(tx, facility, filter, 1).await?.pop();
    let fits = found.is_some_and(|d| {
        d.domain == input.domain.as_str()
            && kind.follows().is_some_and(|k| d.kind == k.as_str())
            && matches!(status.as_str(), "approved" | "open")
    });
    if !fits {
        return Err(AppError::Conflict("supply.source_invalid"));
    }
    Ok(Some(source))
}

/// Moves the stock for one line. Returns what was there before.
async fn move_stock(
    tx: &mut Tx,
    facility: Uuid,
    input: &SupplyDocumentInput,
    document: Uuid,
    line: &SupplyLineInput,
    cost: Decimal,
) -> AppResult<(Decimal, Decimal)> {
    let mut item = repo::lock_item(tx, facility, line.item_id)
        .await?
        .filter(|i| i.is_active && i.domain == input.domain.as_str())
        .ok_or(AppError::NotFound("supply.item_not_found"))?;
    let before = item.quantity;
    let (change, cost) = match input.kind {
        Kind::Receipt | Kind::Grant => {
            let whole = before + line.quantity;
            item.unit_cost = ((before * item.unit_cost + line.quantity * cost) / whole).round_dp(2);
            (line.quantity, cost)
        }
        Kind::Issue | Kind::SupplierReturn | Kind::Disposal => (-line.quantity, item.unit_cost),
        Kind::Count => (line.quantity - before, item.unit_cost),
        // Sales are made in the shop, not here.
        Kind::Request | Kind::Proposal | Kind::Order | Kind::Sale | Kind::SaleReturn => {
            return Ok((before, cost));
        }
    };
    if (before + change).is_sign_negative() {
        return Err(AppError::Conflict("stock.insufficient"));
    }
    if !change.is_zero() {
        repo::book(tx, &item, document, change, cost).await?;
    }
    Ok((before, cost))
}

/// Closes the document that this one followed once all of it was taken.
async fn settle(tx: &mut Tx, facility: Uuid, source: Uuid) -> AppResult<()> {
    let open = repo::lines(tx, facility, source)
        .await?
        .iter()
        .any(|l| l.fulfilled < l.approved.unwrap_or(l.quantity));
    if !open {
        repo::set_status(tx, source, Status::Done.as_str()).await?;
    }
    Ok(())
}

/// Writes down what is owed for goods bought from a supplier.
async fn owe(tx: &mut Tx, facility: Uuid, d: &DocumentRow, total: Decimal) -> AppResult<()> {
    let Some(supplier_id) = d.supplier_id else {
        return Ok(());
    };
    let supplier = stock::get_supplier(tx, facility, supplier_id)
        .await?
        .ok_or(AppError::NotFound("stock.supplier_not_found"))?;
    received(
        tx,
        facility,
        Received {
            domain: PurchaseDomain::parse(&d.domain).unwrap_or(PurchaseDomain::General),
            supplier_id,
            payment_days: supplier.payment_days,
            receipt_id: None,
            document_id: Some(d.id),
            number: &d.number,
            supplier_name: &supplier.name,
            invoice_no: d.reference_no.as_deref(),
            day: d.document_date,
            amount: total,
            by: d.created_by,
        },
    )
    .await
}

pub async fn create(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    input: &SupplyDocumentInput,
) -> AppResult<SupplyDocument> {
    let kind = input.kind;
    let needed = if kind == Kind::Request {
        codes::SUPPLY_REQUEST
    } else {
        codes::SUPPLY_MANAGE
    };
    p.require(FacilityId(facility), needed)?;
    let mut tx = app.facility_tx(facility).await?;
    let source_id = check(&mut tx, facility, input).await?;
    let id = Uuid::now_v7();
    let (today, _) = core::facility_today(&mut tx, facility).await?;
    let sequence = repo::next_number(&mut tx, facility, kind.as_str(), today.year()).await?;
    let number = format!("{}-{}-{sequence:06}", kind.prefix(), today.year());
    let (created_by_name, _) = emr::author_of(&mut tx, facility, p.user_id.0).await?;
    let status = if kind.is_decided() {
        Status::Submitted
    } else if kind == Kind::Order {
        Status::Open
    } else {
        Status::Done
    };
    let row = DocumentRow {
        id,
        facility_id: facility,
        domain: input.domain.as_str().into(),
        kind: kind.as_str().into(),
        number: number.clone(),
        status: status.as_str().into(),
        document_date: today,
        unit_id: input.unit_id,
        unit_name: None,
        supplier_id: input.supplier_id,
        supplier_name: None,
        source_id,
        source_number: None,
        reference_no: validate::optional("reference_no", input.reference_no.as_deref(), 60)?,
        urgent: input.urgent,
        note: validate::optional("note", input.note.as_deref(), 1000)?,
        created_by: p.user_id.0,
        created_by_name,
        created_at: OffsetDateTime::now_utc(),
        decided_by_name: None,
        decided_at: None,
        decision_note: None,
        total: Decimal::ZERO,
    };
    repo::insert_document(&mut tx, &row).await?;
    // Items are locked in one order, so that two documents never wait for
    // each other.
    let mut order: Vec<usize> = (0..input.lines.len()).collect();
    order.sort_by_key(|n| input.lines.get(*n).map(|l| l.item_id));
    let mut total = Decimal::ZERO;
    for n in order {
        let Some(line) = input.lines.get(n) else {
            continue;
        };
        amount("quantity", line.quantity, kind == Kind::Count)?;
        let cost = amount("unit_cost", line.unit_cost.unwrap_or_default(), true)?;
        let is_drug = input.domain == SupplyDomain::Pharmacy;
        let (before, cost) = if is_drug {
            pharmacy::get_drug(&mut tx, facility, line.item_id)
                .await?
                .filter(|d| d.is_active)
                .ok_or(AppError::NotFound("pharmacy.drug_not_found"))?;
            (Decimal::ZERO, cost)
        } else {
            move_stock(&mut tx, facility, input, id, line, cost).await?
        };
        let saved = LineRow {
            id: Uuid::now_v7(),
            item_id: (!is_drug).then_some(line.item_id),
            drug_id: is_drug.then_some(line.item_id),
            code: String::new(),
            name: String::new(),
            unit: String::new(),
            quantity: line.quantity,
            approved: None,
            before: (kind == Kind::Count).then_some(before),
            unit_cost: if kind == Kind::Request || (kind.has_cost() && line.unit_cost.is_none()) {
                Decimal::ZERO
            } else {
                cost
            },
            fulfilled: Decimal::ZERO,
        };
        total += (saved.quantity * saved.unit_cost).round_dp(2);
        let position = i16::try_from(n).unwrap_or(i16::MAX);
        repo::insert_line(&mut tx, facility, id, position, &saved).await?;
    }
    if let Some(source) = source_id {
        settle(&mut tx, facility, source).await?;
    }
    if kind == Kind::Receipt {
        owe(&mut tx, facility, &row, total).await?;
    }
    let action = format!("supply.{}.create", kind.as_str());
    let mut a = audit_for(meta, p, facility, &action, "supply_document", id);
    a.details = serde_json::json!({ "number": number, "lines": input.lines.len() });
    rosela_db::repo::audit::append(&mut tx, &a).await?;
    let saved = detail(&mut tx, p, facility, id).await?;
    tx.commit().await?;
    Ok(saved)
}

/// Grants or refuses a request or proposal.
pub async fn decide(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
    input: &SupplyDecision,
) -> AppResult<SupplyDocument> {
    p.require(FacilityId(facility), codes::SUPPLY_APPROVE)?;
    let note = if input.approve {
        validate::optional("note", input.note.as_deref(), 1000)?
    } else {
        Some(validate::required(
            "note",
            input.note.as_deref().unwrap_or_default(),
            1000,
        )?)
    };
    let mut tx = app.facility_tx(facility).await?;
    let status = repo::lock_document(&mut tx, facility, id)
        .await?
        .ok_or(AppError::NotFound("supply.document_not_found"))?;
    if status != Status::Submitted.as_str() {
        return Err(AppError::Conflict("supply.already_decided"));
    }
    if input.approve {
        for l in repo::lines(&mut tx, facility, id).await? {
            let granted = input
                .lines
                .iter()
                .find(|d| d.line_id == l.id)
                .map_or(l.quantity, |d| d.approved);
            amount("approved", granted, true)?;
            repo::approve_line(&mut tx, id, l.id, granted).await?;
        }
    }
    let (name, _) = emr::author_of(&mut tx, facility, p.user_id.0).await?;
    let (status, action) = if input.approve {
        (Status::Approved, "supply.document.approve")
    } else {
        (Status::Rejected, "supply.document.reject")
    };
    repo::decide(&mut tx, id, status.as_str(), &name, note.as_deref()).await?;
    let mut a = audit_for(meta, p, facility, action, "supply_document", id);
    a.reason = note;
    rosela_db::repo::audit::append(&mut tx, &a).await?;
    let saved = detail(&mut tx, p, facility, id).await?;
    tx.commit().await?;
    Ok(saved)
}

/// Notes that goods received were checked, by someone other than who took
/// them in.
pub async fn check_receipt(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
    input: &SupplyCheck,
) -> AppResult<SupplyDocument> {
    p.require(FacilityId(facility), codes::SUPPLY_APPROVE)?;
    let note = validate::optional("note", input.note.as_deref(), 1000)?;
    let mut tx = app.facility_tx(facility).await?;
    let status = repo::lock_document(&mut tx, facility, id)
        .await?
        .ok_or(AppError::NotFound("supply.document_not_found"))?;
    let filter = DocumentFilter {
        id: Some(id),
        ..DocumentFilter::default()
    };
    let row = repo::documents(&mut tx, facility, filter, 1)
        .await?
        .pop()
        .ok_or(AppError::NotFound("supply.document_not_found"))?;
    if ![Kind::Receipt, Kind::Grant]
        .iter()
        .any(|k| k.as_str() == row.kind)
    {
        return Err(AppError::Conflict("supply.not_a_receipt"));
    }
    if row.decided_at.is_some() || status == Status::Cancelled.as_str() {
        return Err(AppError::Conflict("supply.already_decided"));
    }
    if row.created_by == p.user_id.0 {
        return Err(AppError::Conflict("stock.own_receipt"));
    }
    let (name, _) = emr::author_of(&mut tx, facility, p.user_id.0).await?;
    // The goods are already in the store: the status stays as it is.
    repo::decide(&mut tx, id, &status, &name, note.as_deref()).await?;
    let mut a = audit_for(
        meta,
        p,
        facility,
        "supply.document.check",
        "supply_document",
        id,
    );
    a.reason = note;
    rosela_db::repo::audit::append(&mut tx, &a).await?;
    let saved = detail(&mut tx, p, facility, id).await?;
    tx.commit().await?;
    Ok(saved)
}

/// Ends a request, proposal or order that will not be followed any further.
pub async fn close(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
    input: &SupplyClose,
) -> AppResult<SupplyDocument> {
    p.require(FacilityId(facility), codes::SUPPLY_MANAGE)?;
    let mut tx = app.facility_tx(facility).await?;
    let status = repo::lock_document(&mut tx, facility, id)
        .await?
        .ok_or(AppError::NotFound("supply.document_not_found"))?;
    if !matches!(status.as_str(), "submitted" | "approved" | "open") {
        return Err(AppError::Conflict("supply.already_closed"));
    }
    let (status, action) = if input.cancel {
        (Status::Cancelled, "supply.document.cancel")
    } else {
        (Status::Done, "supply.document.close")
    };
    repo::set_status(&mut tx, id, status.as_str()).await?;
    let a = audit_for(meta, p, facility, action, "supply_document", id);
    rosela_db::repo::audit::append(&mut tx, &a).await?;
    let saved = detail(&mut tx, p, facility, id).await?;
    tx.commit().await?;
    Ok(saved)
}
