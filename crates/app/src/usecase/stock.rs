// SPDX-License-Identifier: AGPL-3.0-or-later
//! The pharmacy store: stores and suppliers, goods received, transfers,
//! stock counts, the stock card, and taking stock out at handover.
//!
//! Every change to a balance writes a ledger line in the same transaction,
//! so the stock card always adds up to the balance.

use super::{audit_for, validate};
use crate::dto::{
    LedgerLine, ReceiptInput, StockCountInput, StockDocumentDetail, StockDocumentEntry,
    StockDocumentLine, StockLine, StockLot, StockQuery, Store, StoreInput, Supplier, SupplierInput,
    TransferInput,
};
use crate::state::Tx;
use crate::usecase::payable::{Received, received};
use crate::{App, AppError, AppResult, RequestMeta};
use rosela_auth::authz::Principal;
use rosela_db::repo::core;
use rosela_db::repo::stock::{self as repo, MovementRow, StoreRow, SupplierRow};
use rosela_domain::facility::validate_code;
use rosela_domain::finance::PurchaseDomain;
use rosela_domain::ids::FacilityId;
use rosela_domain::permission::codes;
use rosela_domain::stock::{Lot, MovementKind, StockDocument, StoreKind, allocate_fefo};
use rust_decimal::Decimal;
use std::collections::HashSet;
use uuid::Uuid;

const MAX_LINES: usize = 200;

fn store_dto(s: StoreRow) -> Store {
    Store {
        id: s.id,
        code: s.code,
        name: s.name,
        kind: StoreKind::parse(&s.kind).unwrap_or(StoreKind::Dispensary),
        serves_outpatient: s.serves_outpatient,
        is_active: s.is_active,
    }
}

fn supplier_dto(s: SupplierRow) -> Supplier {
    Supplier {
        id: s.id,
        code: s.code,
        name: s.name,
        phone: s.phone,
        address: s.address,
        is_active: s.is_active,
        payment_days: s.payment_days,
    }
}

fn quantity(field: &'static str, q: Decimal, allow_zero: bool) -> AppResult<Decimal> {
    if q.is_sign_negative() || q.scale() > 2 || (!allow_zero && q.is_zero()) {
        return Err(AppError::invalid(field, "stock.quantity_invalid"));
    }
    Ok(q.round_dp(2))
}

// ----- stores and suppliers ------------------------------------------------------

pub async fn list_stores(app: &App, p: &Principal, facility: Uuid) -> AppResult<Vec<Store>> {
    p.require(FacilityId(facility), codes::STOCK_READ)?;
    let mut tx = app.facility_tx(facility).await?;
    Ok(repo::list_stores(&mut tx, facility)
        .await?
        .into_iter()
        .map(store_dto)
        .collect())
}

async fn save_store(tx: &mut Tx, row: &StoreRow, new: bool) -> AppResult<()> {
    if row.serves_outpatient {
        repo::clear_outpatient(tx, row.facility_id, row.id).await?;
    }
    if new {
        repo::insert_store(tx, row).await?;
    } else {
        repo::update_store(tx, row).await?;
    }
    Ok(())
}

pub async fn create_store(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    input: &StoreInput,
) -> AppResult<Store> {
    p.require(FacilityId(facility), codes::STOCK_MANAGE)?;
    let code = validate::required("code", &input.code, 32)?.to_uppercase();
    validate_code("code", &code)?;
    let row = StoreRow {
        id: Uuid::now_v7(),
        facility_id: facility,
        code,
        name: validate::required("name", &input.name, 120)?,
        kind: input.kind.as_str().into(),
        serves_outpatient: input.serves_outpatient && input.is_active,
        is_active: input.is_active,
    };
    let mut tx = app.facility_tx(facility).await?;
    save_store(&mut tx, &row, true).await?;
    let mut r = audit_for(meta, p, facility, "pharmacy.store.create", "store", row.id);
    r.details = serde_json::json!({ "code": row.code, "kind": row.kind });
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    tx.commit().await?;
    Ok(store_dto(row))
}

pub async fn update_store(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
    input: &StoreInput,
) -> AppResult<Store> {
    p.require(FacilityId(facility), codes::STOCK_MANAGE)?;
    let mut tx = app.facility_tx(facility).await?;
    let mut row = repo::get_store(&mut tx, facility, id)
        .await?
        .ok_or(AppError::NotFound("stock.store_not_found"))?;
    row.name = validate::required("name", &input.name, 120)?;
    row.kind = input.kind.as_str().into();
    row.is_active = input.is_active;
    row.serves_outpatient = input.serves_outpatient && input.is_active;
    save_store(&mut tx, &row, false).await?;
    let mut r = audit_for(meta, p, facility, "pharmacy.store.update", "store", id);
    r.details = serde_json::json!({ "is_active": row.is_active, "serves_outpatient": row.serves_outpatient });
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    tx.commit().await?;
    Ok(store_dto(row))
}

pub async fn list_suppliers(app: &App, p: &Principal, facility: Uuid) -> AppResult<Vec<Supplier>> {
    if !p.can(FacilityId(facility), codes::PAYABLE_READ) {
        p.require(FacilityId(facility), codes::STOCK_READ)?;
    }
    let mut tx = app.facility_tx(facility).await?;
    Ok(repo::list_suppliers(&mut tx, facility)
        .await?
        .into_iter()
        .map(supplier_dto)
        .collect())
}

fn fill_supplier(row: &mut SupplierRow, input: &SupplierInput) -> AppResult<()> {
    row.name = validate::required("name", &input.name, 200)?;
    row.phone = validate::optional("phone", input.phone.as_deref(), 40)?;
    row.address = validate::optional("address", input.address.as_deref(), 500)?;
    row.is_active = input.is_active;
    if let Some(days) = input.payment_days {
        if !(0..=365).contains(&days) {
            return Err(AppError::invalid("payment_days", "billing.days_invalid"));
        }
        row.payment_days = days;
    }
    Ok(())
}

pub async fn create_supplier(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    input: &SupplierInput,
) -> AppResult<Supplier> {
    p.require(FacilityId(facility), codes::STOCK_MANAGE)?;
    let code = validate::required("code", &input.code, 32)?.to_uppercase();
    validate_code("code", &code)?;
    let mut row = SupplierRow {
        id: Uuid::now_v7(),
        facility_id: facility,
        code,
        name: String::new(),
        phone: None,
        address: None,
        is_active: true,
        payment_days: 30,
    };
    fill_supplier(&mut row, input)?;
    let mut tx = app.facility_tx(facility).await?;
    repo::insert_supplier(&mut tx, &row).await?;
    let r = audit_for(
        meta,
        p,
        facility,
        "pharmacy.supplier.create",
        "supplier",
        row.id,
    );
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    tx.commit().await?;
    Ok(supplier_dto(row))
}

pub async fn update_supplier(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
    input: &SupplierInput,
) -> AppResult<Supplier> {
    p.require(FacilityId(facility), codes::STOCK_MANAGE)?;
    let mut tx = app.facility_tx(facility).await?;
    let mut row = repo::get_supplier(&mut tx, facility, id)
        .await?
        .ok_or(AppError::NotFound("stock.supplier_not_found"))?;
    fill_supplier(&mut row, input)?;
    repo::update_supplier(&mut tx, &row).await?;
    let r = audit_for(
        meta,
        p,
        facility,
        "pharmacy.supplier.update",
        "supplier",
        id,
    );
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    tx.commit().await?;
    Ok(supplier_dto(row))
}

// ----- stock -------------------------------------------------------------------

/// Stock of each active drug, in one store or all.
pub async fn stock(
    app: &App,
    p: &Principal,
    facility: Uuid,
    q: &StockQuery,
) -> AppResult<Vec<StockLine>> {
    p.require(FacilityId(facility), codes::STOCK_READ)?;
    let query = q.q.as_deref().map(str::trim).filter(|q| !q.is_empty());
    let mut tx = app.facility_tx(facility).await?;
    let today = core::facility_today(&mut tx, facility).await?.0;
    let rows = repo::summary(&mut tx, facility, q.store_id, query, today).await?;
    Ok(rows
        .into_iter()
        .map(|r| StockLine {
            low: r.quantity <= r.min_stock,
            drug_id: r.drug_id,
            code: r.code,
            name: r.name,
            strength: r.strength,
            unit: r.unit,
            quantity: r.quantity,
            expired: r.expired,
            min_stock: r.min_stock,
            nearest_expiry: r.nearest_expiry,
        })
        .filter(|l| !q.low || l.low)
        .collect())
}

/// The batches of one drug in every store.
pub async fn lots(
    app: &App,
    p: &Principal,
    facility: Uuid,
    drug: Uuid,
    store: Option<Uuid>,
) -> AppResult<Vec<StockLot>> {
    p.require(FacilityId(facility), codes::STOCK_READ)?;
    let mut tx = app.facility_tx(facility).await?;
    let today = core::facility_today(&mut tx, facility).await?.0;
    Ok(repo::lots(&mut tx, facility, store, Some(drug))
        .await?
        .into_iter()
        .map(|l| StockLot {
            store_id: l.store_id,
            batch_id: l.batch_id,
            batch_no: l.batch_no,
            expired: l.expiry_date < today,
            expiry_date: l.expiry_date,
            quantity: l.quantity,
        })
        .collect())
}

/// The stock card of a drug in a store, newest first.
pub async fn ledger(
    app: &App,
    p: &Principal,
    facility: Uuid,
    drug: Uuid,
    store: Uuid,
) -> AppResult<Vec<LedgerLine>> {
    p.require(FacilityId(facility), codes::STOCK_READ)?;
    let mut tx = app.facility_tx(facility).await?;
    Ok(repo::ledger(&mut tx, facility, store, drug, 500)
        .await?
        .into_iter()
        .map(|l| LedgerLine {
            id: l.id,
            kind: MovementKind::parse(&l.kind).unwrap_or(MovementKind::Adjustment),
            batch_no: l.batch_no,
            expiry_date: l.expiry_date,
            quantity: l.quantity,
            balance_after: l.balance_after,
            reference_no: l.reference_no,
            user_name: l.user_name,
            created_at: l.created_at,
        })
        .collect())
}

async fn active_store(
    tx: &mut Tx,
    facility: Uuid,
    id: Uuid,
    field: &'static str,
) -> AppResult<StoreRow> {
    let s = repo::get_store(tx, facility, id)
        .await?
        .ok_or(AppError::NotFound("stock.store_not_found"))?;
    if !s.is_active {
        return Err(AppError::invalid(field, "stock.store_inactive"));
    }
    Ok(s)
}

async fn number(tx: &mut Tx, facility: Uuid, kind: StockDocument) -> AppResult<String> {
    let (today, _) = core::facility_today(tx, facility).await?;
    let n = repo::next_number(tx, facility, kind.as_str(), today.year()).await?;
    Ok(kind.number(today.year(), n))
}

/// Changes a balance and writes the ledger line for it.
#[allow(clippy::too_many_arguments)]
async fn book(
    tx: &mut Tx,
    facility: Uuid,
    store: Uuid,
    batch: Uuid,
    drug: Uuid,
    kind: MovementKind,
    delta: Decimal,
    reference: (Uuid, &str),
    user: Uuid,
) -> AppResult<()> {
    let balance = repo::change_stock(tx, facility, store, batch, drug, delta)
        .await
        .map_err(|e| {
            if e.as_database_error().and_then(|d| d.code()).as_deref() == Some("23514") {
                AppError::invalid("items", "stock.insufficient")
            } else {
                e.into()
            }
        })?
        .ok_or(AppError::invalid("items", "stock.insufficient"))?;
    repo::insert_movement(
        tx,
        &MovementRow {
            id: Uuid::now_v7(),
            facility_id: facility,
            store_id: store,
            batch_id: batch,
            drug_id: drug,
            kind: kind.as_str().into(),
            quantity: delta,
            balance_after: balance,
            reference_id: reference.0,
            reference_no: reference.1.into(),
            created_by: user,
        },
    )
    .await?;
    Ok(())
}

fn items_required(n: usize) -> AppResult<()> {
    if n == 0 || n > MAX_LINES {
        return Err(AppError::invalid("items", "stock.items_required"));
    }
    Ok(())
}

/// Records goods received from a supplier, by batch.
pub async fn receive(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    input: &ReceiptInput,
) -> AppResult<StockDocumentDetail> {
    p.require(FacilityId(facility), codes::STOCK_MANAGE)?;
    items_required(input.items.len())?;
    let invoice_no = validate::required("invoice_no", &input.invoice_no, 60)?;
    let note = validate::optional("note", input.note.as_deref(), 1000)?;
    let mut tx = app.facility_tx(facility).await?;
    let store = active_store(&mut tx, facility, input.store_id, "store_id").await?;
    let supplier = repo::get_supplier(&mut tx, facility, input.supplier_id)
        .await?
        .filter(|s| s.is_active)
        .ok_or(AppError::NotFound("stock.supplier_not_found"))?;
    let today = core::facility_today(&mut tx, facility).await?.0;
    if input.invoice_date > today {
        return Err(AppError::invalid("invoice_date", "stock.date_in_future"));
    }
    let id = Uuid::now_v7();
    let no = number(&mut tx, facility, StockDocument::Receipt).await?;
    repo::insert_receipt(
        &mut tx,
        id,
        facility,
        &no,
        store.id,
        supplier.id,
        &invoice_no,
        input.invoice_date,
        note.as_deref(),
        p.user_id.0,
    )
    .await?;
    let mut total = Decimal::ZERO;
    for item in &input.items {
        let q = quantity("quantity", item.quantity, false)?;
        if item.unit_cost.is_sign_negative() || item.unit_cost.scale() > 2 {
            return Err(AppError::invalid("unit_cost", "billing.amount_invalid"));
        }
        total += (q * item.unit_cost).round_dp(2);
        let batch_no = validate::required("batch_no", &item.batch_no, 40)?.to_uppercase();
        if item.expiry_date <= today {
            return Err(AppError::invalid("expiry_date", "stock.expiry_passed"));
        }
        rosela_db::repo::pharmacy::get_drug(&mut tx, facility, item.drug_id)
            .await?
            .filter(|d| d.is_active)
            .ok_or(AppError::NotFound("pharmacy.drug_not_found"))?;
        let batch =
            repo::batch_id(&mut tx, facility, item.drug_id, &batch_no, item.expiry_date).await?;
        repo::insert_receipt_item(
            &mut tx,
            facility,
            id,
            batch,
            item.drug_id,
            q,
            item.unit_cost.round_dp(2),
        )
        .await?;
        book(
            &mut tx,
            facility,
            store.id,
            batch,
            item.drug_id,
            MovementKind::Receipt,
            q,
            (id, &no),
            p.user_id.0,
        )
        .await?;
    }
    received(
        &mut tx,
        facility,
        Received {
            domain: PurchaseDomain::Pharmacy,
            supplier_id: supplier.id,
            payment_days: supplier.payment_days,
            receipt_id: Some(id),
            document_id: None,
            number: &no,
            supplier_name: &supplier.name,
            invoice_no: Some(&invoice_no),
            day: input.invoice_date,
            amount: total,
            by: p.user_id.0,
        },
    )
    .await?;
    let mut r = audit_for(
        meta,
        p,
        facility,
        "pharmacy.stock.receive",
        "stock_receipt",
        id,
    );
    r.details = serde_json::json!({ "number": no, "items": input.items.len() });
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    let out = detail(&mut tx, facility, id).await?;
    tx.commit().await?;
    Ok(out)
}

/// Moves batches from one store to another at once.
pub async fn transfer(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    input: &TransferInput,
) -> AppResult<StockDocumentDetail> {
    p.require(FacilityId(facility), codes::STOCK_MANAGE)?;
    items_required(input.items.len())?;
    if input.from_store_id == input.to_store_id {
        return Err(AppError::invalid("to_store_id", "stock.same_store"));
    }
    let note = validate::optional("note", input.note.as_deref(), 1000)?;
    let mut tx = app.facility_tx(facility).await?;
    let from = active_store(&mut tx, facility, input.from_store_id, "from_store_id").await?;
    let to = active_store(&mut tx, facility, input.to_store_id, "to_store_id").await?;
    let today = core::facility_today(&mut tx, facility).await?.0;
    let id = Uuid::now_v7();
    let no = number(&mut tx, facility, StockDocument::Transfer).await?;
    repo::insert_transfer(
        &mut tx,
        id,
        facility,
        &no,
        from.id,
        to.id,
        note.as_deref(),
        p.user_id.0,
    )
    .await?;
    let mut seen = HashSet::new();
    for item in &input.items {
        if !seen.insert(item.batch_id) {
            return Err(AppError::invalid("items", "stock.duplicate_line"));
        }
        let q = quantity("quantity", item.quantity, false)?;
        let lot = repo::lock_lot(&mut tx, facility, from.id, item.batch_id)
            .await?
            .ok_or(AppError::NotFound("stock.batch_not_found"))?;
        if lot.expiry_date < today {
            return Err(AppError::invalid("items", "stock.batch_expired"));
        }
        if lot.quantity < q {
            return Err(AppError::invalid("items", "stock.insufficient"));
        }
        repo::insert_transfer_item(&mut tx, facility, id, lot.batch_id, lot.drug_id, q).await?;
        let r = (id, no.as_str());
        book(
            &mut tx,
            facility,
            from.id,
            lot.batch_id,
            lot.drug_id,
            MovementKind::TransferOut,
            -q,
            r,
            p.user_id.0,
        )
        .await?;
        book(
            &mut tx,
            facility,
            to.id,
            lot.batch_id,
            lot.drug_id,
            MovementKind::TransferIn,
            q,
            r,
            p.user_id.0,
        )
        .await?;
    }
    let mut r = audit_for(
        meta,
        p,
        facility,
        "pharmacy.stock.transfer",
        "stock_transfer",
        id,
    );
    r.details = serde_json::json!({ "number": no, "items": input.items.len() });
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    let out = detail(&mut tx, facility, id).await?;
    tx.commit().await?;
    Ok(out)
}

/// Posts a stock count: each counted batch is set to what was counted, and
/// a difference is booked as an adjustment with its reason. Expired
/// batches are counted out this way too.
pub async fn count(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    input: &StockCountInput,
) -> AppResult<StockDocumentDetail> {
    p.require(FacilityId(facility), codes::STOCK_MANAGE)?;
    items_required(input.items.len())?;
    let note = validate::optional("note", input.note.as_deref(), 1000)?;
    let mut tx = app.facility_tx(facility).await?;
    let store = active_store(&mut tx, facility, input.store_id, "store_id").await?;
    let id = Uuid::now_v7();
    let no = number(&mut tx, facility, StockDocument::StockCount).await?;
    repo::insert_count(
        &mut tx,
        id,
        facility,
        &no,
        store.id,
        note.as_deref(),
        p.user_id.0,
    )
    .await?;
    let mut seen = HashSet::new();
    let mut changed = 0;
    for item in &input.items {
        if !seen.insert(item.batch_id) {
            return Err(AppError::invalid("items", "stock.duplicate_line"));
        }
        let counted = quantity("counted_qty", item.counted_qty, true)?;
        let lot = repo::lock_lot(&mut tx, facility, store.id, item.batch_id)
            .await?
            .ok_or(AppError::NotFound("stock.batch_not_found"))?;
        let reason = validate::optional("reason", item.reason.as_deref(), 500)?;
        let diff = counted - lot.quantity;
        if !diff.is_zero() && reason.is_none() {
            return Err(AppError::invalid("reason", "stock.reason_required"));
        }
        repo::insert_count_item(
            &mut tx,
            facility,
            id,
            lot.batch_id,
            lot.drug_id,
            lot.quantity,
            counted,
            if diff.is_zero() {
                None
            } else {
                reason.as_deref()
            },
        )
        .await?;
        if !diff.is_zero() {
            changed += 1;
            book(
                &mut tx,
                facility,
                store.id,
                lot.batch_id,
                lot.drug_id,
                MovementKind::Adjustment,
                diff,
                (id, &no),
                p.user_id.0,
            )
            .await?;
        }
    }
    let mut r = audit_for(meta, p, facility, "pharmacy.stock.count", "stock_count", id);
    r.details =
        serde_json::json!({ "number": no, "items": input.items.len(), "adjusted": changed });
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    let out = detail(&mut tx, facility, id).await?;
    tx.commit().await?;
    Ok(out)
}

fn entry_dto(d: repo::DocRow) -> StockDocumentEntry {
    StockDocumentEntry {
        id: d.id,
        kind: StockDocument::parse(&d.kind).unwrap_or(StockDocument::Receipt),
        number: d.number,
        store_name: d.store_name,
        other_name: d.other_name,
        reference: d.reference,
        note: d.note,
        user_name: d.user_name,
        created_at: d.created_at,
        item_count: d.item_count,
    }
}

async fn detail(tx: &mut Tx, facility: Uuid, id: Uuid) -> AppResult<StockDocumentDetail> {
    let doc = repo::documents(tx, facility, Some(id), 1)
        .await?
        .into_iter()
        .next()
        .ok_or(AppError::NotFound("stock.document_not_found"))?;
    let lines = repo::document_lines(tx, facility, id).await?;
    Ok(StockDocumentDetail {
        document: entry_dto(doc),
        lines: lines
            .into_iter()
            .map(|l| StockDocumentLine {
                drug_name: l.drug_name,
                unit: l.unit,
                batch_no: l.batch_no,
                expiry_date: l.expiry_date,
                quantity: l.quantity,
                unit_cost: l.unit_cost,
                system_qty: l.system_qty,
                reason: l.reason,
            })
            .collect(),
    })
}

/// Receipts, transfers and stock counts, newest first.
pub async fn documents(
    app: &App,
    p: &Principal,
    facility: Uuid,
) -> AppResult<Vec<StockDocumentEntry>> {
    p.require(FacilityId(facility), codes::STOCK_READ)?;
    let mut tx = app.facility_tx(facility).await?;
    Ok(repo::documents(&mut tx, facility, None, 200)
        .await?
        .into_iter()
        .map(entry_dto)
        .collect())
}

pub async fn document(
    app: &App,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
) -> AppResult<StockDocumentDetail> {
    p.require(FacilityId(facility), codes::STOCK_READ)?;
    let mut tx = app.facility_tx(facility).await?;
    detail(&mut tx, facility, id).await
}

// ----- handover ------------------------------------------------------------------

/// Usable stock of a drug in the store that serves the outpatient pharmacy,
/// or `None` while the facility keeps no stock.
pub(crate) async fn outpatient_available(
    tx: &mut Tx,
    facility: Uuid,
    drug: Uuid,
) -> AppResult<Option<Decimal>> {
    let Some(store) = repo::outpatient_store(tx, facility).await? else {
        return Ok(None);
    };
    let today = core::facility_today(tx, facility).await?.0;
    Ok(Some(
        repo::available(tx, facility, store.id, drug, today).await?,
    ))
}

/// One dispensed item to take out of stock.
pub(crate) struct Take {
    pub dispense_item_id: Uuid,
    pub drug_id: Uuid,
    pub quantity: Decimal,
}

/// Takes handed-over drugs out of the outpatient store, first expiry first,
/// never from an expired batch. Does nothing while the facility keeps no
/// stock. Fails when a drug is short, before anything is booked.
pub(crate) async fn take_for_dispense(
    tx: &mut Tx,
    facility: Uuid,
    user: Uuid,
    reference: (Uuid, &str),
    items: &[Take],
) -> AppResult<()> {
    let Some(store) = repo::outpatient_store(tx, facility).await? else {
        return Ok(());
    };
    let today = core::facility_today(tx, facility).await?.0;
    let mut plan = Vec::new();
    // Lock each drug's batches once, in a fixed order, so concurrent
    // handovers wait for each other instead of deadlocking.
    let mut drugs: Vec<Uuid> = items.iter().map(|i| i.drug_id).collect();
    drugs.sort();
    drugs.dedup();
    let mut lots = std::collections::HashMap::new();
    for drug in drugs {
        let rows = repo::lock_lots(tx, facility, store.id, drug).await?;
        let usable: Vec<Lot> = rows
            .iter()
            .filter(|l| l.expiry_date >= today)
            .map(|l| Lot {
                batch_id: l.batch_id,
                expiry: l.expiry_date.to_julian_day(),
                quantity: l.quantity,
            })
            .collect();
        lots.insert(drug, usable);
    }
    for item in items.iter().filter(|i| i.quantity > Decimal::ZERO) {
        let available = lots
            .get_mut(&item.drug_id)
            .map(std::mem::take)
            .unwrap_or_default();
        let taken = allocate_fefo(&available, item.quantity)
            .map_err(|_| AppError::invalid("quantity", "stock.insufficient"))?;
        // What is left of each batch stays available to the next item of the same drug.
        let left: Vec<Lot> = available
            .into_iter()
            .map(|mut l| {
                if let Some((_, q)) = taken.iter().find(|(b, _)| *b == l.batch_id) {
                    l.quantity -= *q;
                }
                l
            })
            .collect();
        lots.insert(item.drug_id, left);
        plan.push((item, taken));
    }
    for (item, taken) in plan {
        for (batch, q) in taken {
            repo::insert_dispense_batch(tx, facility, item.dispense_item_id, store.id, batch, q)
                .await?;
            book(
                tx,
                facility,
                store.id,
                batch,
                item.drug_id,
                MovementKind::Dispense,
                -q,
                reference,
                user,
            )
            .await?;
        }
    }
    Ok(())
}
