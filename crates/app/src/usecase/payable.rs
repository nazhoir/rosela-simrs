// SPDX-License-Identifier: AGPL-3.0-or-later
//! What the facility owes. Goods received from a supplier become a debt at
//! once; loans and other costs are written down by hand. Invoices that a
//! supplier hands in are checked before they are paid, and one payment can
//! cover several debts to the same supplier.
//!
//! Every step is journalised through the posting rules, like the money of
//! the cashier. Payments are never changed.

use super::cashier::number;
use super::{audit_for, lookup, validate};
use crate::dto::{
    Creditor, CreditorInput, InvoiceLodging, InvoiceLodgingDecision, InvoiceLodgingDetail,
    InvoiceLodgingInput, Payable, PayableChangeInput, PayableDetail, PayableInput, PayablePayment,
    PayablePaymentInput, PayableQuery, PayableVoid, PeriodQuery,
};
use crate::state::Tx;
use crate::usecase::finance::{Record, account_key, cash_account, chosen_account, record};
use crate::{App, AppError, AppResult, RequestMeta};
use rosela_auth::authz::Principal;
use rosela_db::repo::payable::{
    self as repo, CreditorRow, LodgingRow, NewLodging, NewPayable, NewPayablePayment,
    PayableChange, PayableFilter, PayablePaymentRow, PayableRow,
};
use rosela_db::repo::{audit, bank_transfer, core, stock};
use rosela_domain::finance::{
    AccountKind, JournalSource, LodgingStatus, OTHER_DEBT, PAYABLE_DIFFERENCE, PayMethod,
    PayableKind, PayableStatus, PurchaseDomain, SUPPLIER_DEBT, payment_key, purchase_key,
};
use rosela_domain::ids::FacilityId;
use rosela_domain::permission::codes;
use rust_decimal::Decimal;
use serde_json::json;
use std::collections::HashSet;
use time::{Date, Duration};
use uuid::Uuid;

/// Days to pay a creditor, unless a date is given.
const CREDITOR_DAYS: i64 = 30;
/// The most debts one payment or hand-in may cover.
const MAX_LINES: usize = 200;

fn can_read(p: &Principal, facility: Uuid) -> AppResult<()> {
    let f = FacilityId(facility);
    if p.can(f, codes::PAYABLE_MANAGE) || p.can(f, codes::PAYABLE_VALIDATE) {
        return Ok(());
    }
    p.require(f, codes::PAYABLE_READ)?;
    Ok(())
}

/// An amount in whole sen that is not below zero.
fn amount(field: &'static str, v: Decimal) -> AppResult<Decimal> {
    if v.is_sign_negative() || v.round_dp(2) != v {
        return Err(AppError::invalid(field, "billing.amount_invalid"));
    }
    Ok(v)
}

fn positive(field: &'static str, v: Decimal) -> AppResult<Decimal> {
    if v.is_zero() {
        return Err(AppError::invalid(field, "billing.amount_invalid"));
    }
    amount(field, v)
}

// ----- creditors --------------------------------------------------------------------------

fn creditor_dto(r: CreditorRow) -> Creditor {
    Creditor {
        id: r.id,
        code: r.code,
        name: r.name,
        phone: r.phone,
        address: r.address,
        is_active: r.is_active,
    }
}

pub async fn creditors(app: &App, p: &Principal, facility: Uuid) -> AppResult<Vec<Creditor>> {
    can_read(p, facility)?;
    let mut tx = app.facility_tx(facility).await?;
    Ok(repo::creditors(&mut tx, facility)
        .await?
        .into_iter()
        .map(creditor_dto)
        .collect())
}

pub async fn save_creditor(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Option<Uuid>,
    input: &CreditorInput,
) -> AppResult<Creditor> {
    p.require(FacilityId(facility), codes::PAYABLE_MANAGE)?;
    let code = validate::required("code", &input.code, 32)?.to_uppercase();
    rosela_domain::facility::validate_code("code", &code)?;
    let row = CreditorRow {
        id: id.unwrap_or_else(Uuid::now_v7),
        facility_id: facility,
        code,
        name: validate::required("name", &input.name, 200)?,
        phone: validate::optional("phone", input.phone.as_deref(), 40)?,
        address: validate::optional("address", input.address.as_deref(), 500)?,
        is_active: input.is_active,
    };
    let mut tx = app.facility_tx(facility).await?;
    if id.is_some() && creditor(&mut tx, facility, row.id).await?.is_none() {
        return Err(AppError::NotFound("finance.creditor_not_found"));
    }
    repo::save_creditor(&mut tx, &row).await?;
    let action = if id.is_some() {
        "finance.creditor.update"
    } else {
        "finance.creditor.create"
    };
    let r = audit_for(meta, p, facility, action, "creditor", row.id);
    audit::append(&mut tx, &r).await?;
    tx.commit().await?;
    Ok(creditor_dto(row))
}

async fn creditor(tx: &mut Tx, facility: Uuid, id: Uuid) -> AppResult<Option<CreditorRow>> {
    Ok(repo::creditors(tx, facility)
        .await?
        .into_iter()
        .find(|c| c.id == id))
}

// ----- debts ------------------------------------------------------------------------------

fn payable_dto(r: PayableRow, today: Date) -> Payable {
    let status = PayableStatus::parse(&r.status).unwrap_or(PayableStatus::Open);
    Payable {
        id: r.id,
        number: r.number,
        kind: PayableKind::parse(&r.kind).unwrap_or(PayableKind::Expense),
        domain: r.domain.as_deref().and_then(PurchaseDomain::parse),
        supplier_id: r.supplier_id,
        creditor_id: r.creditor_id,
        owed_to: r.owed_to,
        receipt_number: r.receipt_number,
        lodging_id: r.lodging_id,
        lodging_number: r.lodging_number,
        lodging_status: r.lodging_status.as_deref().and_then(LodgingStatus::parse),
        invoice_no: r.invoice_no,
        description: r.description,
        amount: r.amount,
        settled: r.settled,
        outstanding: if status == PayableStatus::Open {
            r.amount - r.settled
        } else {
            Decimal::ZERO
        },
        status,
        issued_on: r.issued_on,
        due_on: r.due_on,
        overdue: status == PayableStatus::Open && r.due_on < today,
    }
}

fn payment_dto(r: PayablePaymentRow) -> PayablePayment {
    PayablePayment {
        id: r.id,
        payable_id: r.payable_id,
        payable_number: r.payable_number,
        invoice_no: r.invoice_no,
        owed_to: r.owed_to,
        number: r.number,
        paid_on: r.paid_on,
        method: PayMethod::parse(&r.method).unwrap_or(PayMethod::Cash),
        account_name: r.account_name,
        amount: r.amount,
        deduction: r.deduction,
        reference: r.reference,
        note: r.note,
        paid_by_name: r.paid_by_name,
    }
}

async fn list(tx: &mut Tx, facility: Uuid, f: &PayableFilter<'_>) -> AppResult<Vec<Payable>> {
    let today = core::facility_today(tx, facility).await?.0;
    Ok(repo::payables(tx, facility, f)
        .await?
        .into_iter()
        .map(|r| payable_dto(r, today))
        .collect())
}

pub async fn payables(
    app: &App,
    p: &Principal,
    facility: Uuid,
    q: &PayableQuery,
) -> AppResult<Vec<Payable>> {
    can_read(p, facility)?;
    let mut tx = app.facility_tx(facility).await?;
    list(
        &mut tx,
        facility,
        &PayableFilter {
            supplier_id: q.supplier_id,
            creditor_id: q.creditor_id,
            kind: q.kind.map(PayableKind::as_str),
            domain: q.domain.map(PurchaseDomain::as_str),
            status: q.status.map(PayableStatus::as_str),
            from: q.from,
            to: q.to,
            ..PayableFilter::default()
        },
    )
    .await
}

async fn one(tx: &mut Tx, facility: Uuid, id: Uuid) -> AppResult<PayableRow> {
    repo::payables(
        tx,
        facility,
        &PayableFilter {
            ids: Some(&[id]),
            ..PayableFilter::default()
        },
    )
    .await?
    .into_iter()
    .next()
    .ok_or(AppError::NotFound("finance.payable_not_found"))
}

async fn detail(tx: &mut Tx, facility: Uuid, id: Uuid) -> AppResult<PayableDetail> {
    let today = core::facility_today(tx, facility).await?.0;
    let payable = payable_dto(one(tx, facility, id).await?, today);
    let payments = repo::payments(tx, facility, Some(id), None)
        .await?
        .into_iter()
        .map(payment_dto)
        .collect();
    Ok(PayableDetail { payable, payments })
}

pub async fn payable(
    app: &App,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
) -> AppResult<PayableDetail> {
    can_read(p, facility)?;
    let mut tx = app.facility_tx(facility).await?;
    detail(&mut tx, facility, id).await
}

/// The liability a debt stands on.
fn debt_key(kind: PayableKind) -> String {
    if kind == PayableKind::Purchase {
        SUPPLIER_DEBT.into()
    } else {
        OTHER_DEBT.into()
    }
}

/// What the debt was for: the account given, or the rule of the goods.
fn booked_on(domain: Option<PurchaseDomain>, account: Option<Uuid>) -> String {
    match (account, domain) {
        (Some(a), _) => account_key(a),
        (None, d) => purchase_key(d.unwrap_or(PurchaseDomain::General)),
    }
}

/// Goods that were received from a supplier.
pub(crate) struct Received<'a> {
    pub domain: PurchaseDomain,
    pub supplier_id: Uuid,
    pub payment_days: i16,
    /// The receipt of the pharmacy store, or the document of the supplies.
    pub receipt_id: Option<Uuid>,
    pub document_id: Option<Uuid>,
    pub number: &'a str,
    pub supplier_name: &'a str,
    pub invoice_no: Option<&'a str>,
    pub day: Date,
    pub amount: Decimal,
    pub by: Uuid,
}

/// Writes down what is owed for goods; goods without a price owe nothing.
pub(crate) async fn received(tx: &mut Tx, facility: Uuid, r: Received<'_>) -> AppResult<()> {
    let total = r.amount.round_dp(2);
    if total <= Decimal::ZERO {
        return Ok(());
    }
    let id = Uuid::now_v7();
    let no = number(tx, facility, "UT").await?;
    repo::insert_payable(
        tx,
        &NewPayable {
            id,
            facility_id: facility,
            number: &no,
            kind: PayableKind::Purchase.as_str(),
            domain: Some(r.domain.as_str()),
            supplier_id: Some(r.supplier_id),
            creditor_id: None,
            account_id: None,
            receipt_id: r.receipt_id,
            document_id: r.document_id,
            invoice_no: r.invoice_no,
            description: &format!("Penerimaan {}", r.number),
            amount: total,
            issued_on: r.day,
            due_on: r.day + Duration::days(i64::from(r.payment_days)),
            created_by: r.by,
        },
    )
    .await?;
    record(
        tx,
        facility,
        Record {
            source: JournalSource::Payable,
            source_id: id,
            date: r.day,
            description: &format!("Pembelian {} ({})", r.number, r.supplier_name),
            lines: vec![
                (purchase_key(r.domain), total),
                (SUPPLIER_DEBT.into(), -total),
            ],
            by: Some(r.by),
        },
    )
    .await
}

/// Writes down a loan, a cost that is paid later, or an older purchase.
pub async fn create_payable(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    input: &PayableInput,
) -> AppResult<PayableDetail> {
    p.require(FacilityId(facility), codes::PAYABLE_MANAGE)?;
    let total = positive("amount", input.amount)?;
    let description = validate::required("description", &input.description, 300)?;
    let invoice_no = validate::optional("invoice_no", input.invoice_no.as_deref(), 60)?;
    let mut tx = app.facility_tx(facility).await?;
    let today = core::facility_today(&mut tx, facility).await?.0;
    let issued_on = input.issued_on.unwrap_or(today);
    if issued_on > today {
        return Err(AppError::invalid("issued_on", "billing.date_in_future"));
    }
    let missing = |field| AppError::invalid(field, "common.required");
    let purchase = input.kind == PayableKind::Purchase;
    let (supplier_id, creditor_id, name, days) = if purchase {
        let id = input.supplier_id.ok_or(missing("supplier_id"))?;
        let s = stock::get_supplier(&mut tx, facility, id)
            .await?
            .filter(|s| s.is_active)
            .ok_or(AppError::NotFound("stock.supplier_not_found"))?;
        (Some(id), None, s.name, i64::from(s.payment_days))
    } else {
        let id = input.creditor_id.ok_or(missing("creditor_id"))?;
        let c = creditor(&mut tx, facility, id)
            .await?
            .filter(|c| c.is_active)
            .ok_or(AppError::NotFound("finance.creditor_not_found"))?;
        (None, Some(id), c.name, CREDITOR_DAYS)
    };
    let domain = if purchase {
        Some(input.domain.ok_or(missing("domain"))?)
    } else {
        None
    };
    match (input.kind, input.account_id) {
        (PayableKind::Purchase, None) => {}
        (_, None) => return Err(missing("account_id")),
        // The money came in on this account.
        (PayableKind::Loan, Some(a)) => {
            cash_account(&mut tx, facility, a).await?;
        }
        (_, Some(a)) => {
            chosen_account(
                &mut tx,
                facility,
                a,
                &[AccountKind::Expense, AccountKind::Asset],
            )
            .await?;
        }
    }
    let due_on = input.due_on.unwrap_or(issued_on + Duration::days(days));
    if due_on < issued_on {
        return Err(AppError::invalid("due_on", "billing.due_before_issue"));
    }
    let id = Uuid::now_v7();
    let no = number(&mut tx, facility, "UT").await?;
    repo::insert_payable(
        &mut tx,
        &NewPayable {
            id,
            facility_id: facility,
            number: &no,
            kind: input.kind.as_str(),
            domain: domain.map(PurchaseDomain::as_str),
            supplier_id,
            creditor_id,
            account_id: input.account_id,
            receipt_id: None,
            document_id: None,
            invoice_no: invoice_no.as_deref(),
            description: &description,
            amount: total,
            issued_on,
            due_on,
            created_by: p.user_id.0,
        },
    )
    .await?;
    record(
        &mut tx,
        facility,
        Record {
            source: JournalSource::Payable,
            source_id: id,
            date: issued_on,
            description: &format!("Utang {no} ({name}): {description}"),
            lines: vec![
                (booked_on(domain, input.account_id), total),
                (debt_key(input.kind), -total),
            ],
            by: Some(p.user_id.0),
        },
    )
    .await?;
    let mut r = audit_for(meta, p, facility, "finance.payable.create", "payable", id);
    r.details = json!({ "number": no, "kind": input.kind.as_str(), "amount": total.to_string() });
    audit::append(&mut tx, &r).await?;
    let out = detail(&mut tx, facility, id).await?;
    tx.commit().await?;
    Ok(out)
}

/// Journalises a correction of what is owed.
async fn journal_change(
    tx: &mut Tx,
    facility: Uuid,
    by: Uuid,
    r: &PayableRow,
    change: Decimal,
) -> AppResult<()> {
    let domain = r.domain.as_deref().and_then(PurchaseDomain::parse);
    let kind = PayableKind::parse(&r.kind).unwrap_or(PayableKind::Expense);
    let date = core::facility_today(tx, facility).await?.0;
    record(
        tx,
        facility,
        Record {
            source: JournalSource::PayableChange,
            // A debt can be corrected more than once.
            source_id: Uuid::now_v7(),
            date,
            description: &format!("Koreksi utang {} ({})", r.number, r.owed_to),
            lines: vec![
                (booked_on(domain, r.account_id), change),
                (debt_key(kind), -change),
            ],
            by: Some(by),
        },
    )
    .await
}

/// Locks an open debt whose invoice was not validated yet.
async fn changeable(tx: &mut Tx, facility: Uuid, id: Uuid) -> AppResult<PayableRow> {
    repo::lock_payables(tx, facility, &[id]).await?;
    let row = one(tx, facility, id).await?;
    if row.status != PayableStatus::Open.as_str() {
        return Err(AppError::Conflict("finance.payable_closed"));
    }
    if row.lodging_status.as_deref() == Some(LodgingStatus::Validated.as_str()) {
        return Err(AppError::Conflict("finance.invoice_validated"));
    }
    not_on_the_way(tx, facility, &[id]).await?;
    Ok(row)
}

/// Goods of a receipt went back to the supplier: the facility owes that
/// much less. What was already paid is not touched; the amount taken off is
/// returned.
pub(crate) async fn returned(
    tx: &mut Tx,
    facility: Uuid,
    by: Uuid,
    receipt_id: Uuid,
    value: Decimal,
) -> AppResult<Decimal> {
    let Some(id) = repo::payable_of_receipt(tx, facility, receipt_id).await? else {
        return Ok(Decimal::ZERO);
    };
    repo::lock_payables(tx, facility, &[id]).await?;
    let row = one(tx, facility, id).await?;
    // What a transfer is about to pay stays owed.
    let going = bank_transfer::on_the_way(tx, facility, &[id]).await?;
    let off = value.round_dp(2).min(row.amount - row.settled - going);
    if row.status != PayableStatus::Open.as_str() || off <= Decimal::ZERO {
        return Ok(Decimal::ZERO);
    }
    let total = row.amount - off;
    let status = if total == row.settled {
        // Nothing was paid and everything went back.
        if total.is_zero() {
            PayableStatus::Void
        } else {
            PayableStatus::Settled
        }
    } else {
        PayableStatus::Open
    };
    repo::update_payable(
        tx,
        &PayableChange {
            id,
            facility_id: facility,
            invoice_no: row.invoice_no.as_deref(),
            amount: if total.is_zero() { row.amount } else { total },
            due_on: row.due_on,
            status: status.as_str(),
        },
    )
    .await?;
    journal_change(tx, facility, by, &row, -off).await?;
    Ok(off)
}

/// Makes an open debt match the invoice that came with it.
pub async fn change_payable(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
    input: &PayableChangeInput,
) -> AppResult<PayableDetail> {
    p.require(FacilityId(facility), codes::PAYABLE_MANAGE)?;
    let total = positive("amount", input.amount)?;
    let invoice_no = validate::optional("invoice_no", input.invoice_no.as_deref(), 60)?;
    let mut tx = app.facility_tx(facility).await?;
    let row = changeable(&mut tx, facility, id).await?;
    if total < row.settled {
        return Err(AppError::invalid("amount", "finance.less_than_paid"));
    }
    if input.due_on < row.issued_on {
        return Err(AppError::invalid("due_on", "billing.due_before_issue"));
    }
    let status = if total == row.settled {
        PayableStatus::Settled
    } else {
        PayableStatus::Open
    };
    repo::update_payable(
        &mut tx,
        &PayableChange {
            id,
            facility_id: facility,
            invoice_no: invoice_no.as_deref(),
            amount: total,
            due_on: input.due_on,
            status: status.as_str(),
        },
    )
    .await?;
    journal_change(&mut tx, facility, p.user_id.0, &row, total - row.amount).await?;
    let mut r = audit_for(meta, p, facility, "finance.payable.update", "payable", id);
    r.details = json!({ "from": row.amount.to_string(), "to": total.to_string() });
    audit::append(&mut tx, &r).await?;
    let out = detail(&mut tx, facility, id).await?;
    tx.commit().await?;
    Ok(out)
}

pub async fn void_payable(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
    input: &PayableVoid,
) -> AppResult<PayableDetail> {
    p.require(FacilityId(facility), codes::PAYABLE_MANAGE)?;
    let reason = validate::required("reason", &input.reason, 300)?;
    let mut tx = app.facility_tx(facility).await?;
    let row = changeable(&mut tx, facility, id).await?;
    if !row.settled.is_zero() {
        return Err(AppError::Conflict("finance.payable_paid"));
    }
    repo::update_payable(
        &mut tx,
        &PayableChange {
            id,
            facility_id: facility,
            invoice_no: row.invoice_no.as_deref(),
            amount: row.amount,
            due_on: row.due_on,
            status: PayableStatus::Void.as_str(),
        },
    )
    .await?;
    journal_change(&mut tx, facility, p.user_id.0, &row, -row.amount).await?;
    let mut r = audit_for(meta, p, facility, "finance.payable.void", "payable", id);
    r.reason = Some(reason);
    audit::append(&mut tx, &r).await?;
    let out = detail(&mut tx, facility, id).await?;
    tx.commit().await?;
    Ok(out)
}

// ----- payments ---------------------------------------------------------------------------

pub async fn payments(
    app: &App,
    p: &Principal,
    facility: Uuid,
    q: &PeriodQuery,
) -> AppResult<Vec<PayablePayment>> {
    can_read(p, facility)?;
    let mut tx = app.facility_tx(facility).await?;
    let days = lookup::period(&mut tx, facility, q.from, q.to, "finance.period_invalid").await?;
    Ok(repo::payments(&mut tx, facility, None, Some(days))
        .await?
        .into_iter()
        .map(payment_dto)
        .collect())
}

/// The reference of a payment: required for a transfer, none for cash.
pub(crate) fn pay_reference(method: PayMethod, given: Option<&str>) -> AppResult<Option<String>> {
    match method {
        PayMethod::Cash => validate::optional("reference", given, 60),
        PayMethod::Transfer => {
            validate::required("reference", given.unwrap_or_default(), 60).map(Some)
        }
    }
}

/// The posting rule key the money goes through: the account chosen, or the
/// method's.
pub(crate) async fn money_through(
    tx: &mut Tx,
    facility: Uuid,
    method: PayMethod,
    account: Option<Uuid>,
) -> AppResult<String> {
    match account {
        Some(a) => {
            cash_account(tx, facility, a).await?;
            Ok(account_key(a))
        }
        None => Ok(payment_key(method.payment_method())),
    }
}

/// The day money moved: today by default, never later.
pub(crate) async fn money_day(
    tx: &mut Tx,
    facility: Uuid,
    field: &'static str,
    given: Option<Date>,
) -> AppResult<Date> {
    let today = core::facility_today(tx, facility).await?.0;
    match given {
        Some(d) if d > today => Err(AppError::invalid(field, "billing.date_in_future")),
        Some(d) => Ok(d),
        None => Ok(today),
    }
}

/// Pays debts to one supplier or creditor under one number.
pub async fn pay(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    input: &PayablePaymentInput,
) -> AppResult<Vec<PayablePayment>> {
    p.require(FacilityId(facility), codes::PAYABLE_MANAGE)?;
    let ids: Vec<Uuid> = input.lines.iter().map(|l| l.payable_id).collect();
    let distinct: HashSet<Uuid> = ids.iter().copied().collect();
    if ids.is_empty() || ids.len() > MAX_LINES || distinct.len() != ids.len() {
        return Err(AppError::invalid("lines", "finance.payment_lines_invalid"));
    }
    let reference = pay_reference(input.method, input.reference.as_deref())?;
    let note = validate::optional("note", input.note.as_deref(), 300)?;
    let mut tx = app.facility_tx(facility).await?;
    let paid_on = money_day(&mut tx, facility, "paid_on", input.paid_on).await?;
    repo::lock_payables(&mut tx, facility, &ids).await?;
    not_on_the_way(&mut tx, facility, &ids).await?;
    let mut lines = Vec::with_capacity(input.lines.len());
    for l in &input.lines {
        let deduction = amount("deduction", l.deduction.unwrap_or_default())?;
        lines.push((l.payable_id, amount("amount", l.amount)?, deduction));
    }
    let settlement = Settlement {
        method: input.method,
        account_id: input.account_id,
        paid_on,
        reference: reference.as_deref(),
        note: note.as_deref(),
        by: p.user_id.0,
    };
    let no = settle_debts(&mut tx, facility, &settlement, &lines).await?;
    for (id, money, deduction) in &lines {
        let mut r = audit_for(meta, p, facility, "finance.payable.pay", "payable", *id);
        r.details = json!({
            "number": no,
            "amount": money.to_string(),
            "deduction": deduction.to_string(),
        });
        audit::append(&mut tx, &r).await?;
    }
    let out = repo::payments(&mut tx, facility, None, Some((paid_on, paid_on)))
        .await?
        .into_iter()
        .filter(|r| r.number == no)
        .map(payment_dto)
        .collect();
    tx.commit().await?;
    Ok(out)
}

/// A debt that a transfer is about to pay can't be paid or changed.
async fn not_on_the_way(tx: &mut Tx, facility: Uuid, ids: &[Uuid]) -> AppResult<()> {
    if bank_transfer::on_the_way(tx, facility, ids).await? > Decimal::ZERO {
        return Err(AppError::Conflict("finance.transfer_pending"));
    }
    Ok(())
}

/// How a payment of debts was made.
pub(crate) struct Settlement<'a> {
    pub method: PayMethod,
    pub account_id: Option<Uuid>,
    pub paid_on: Date,
    pub reference: Option<&'a str>,
    pub note: Option<&'a str>,
    pub by: Uuid,
}

/// Records one payment of several debts to the same supplier or creditor:
/// the debt, what was paid and what was let off. Returns its number.
pub(crate) async fn settle_debts(
    tx: &mut Tx,
    facility: Uuid,
    s: &Settlement<'_>,
    lines: &[(Uuid, Decimal, Decimal)],
) -> AppResult<String> {
    let ids: Vec<Uuid> = lines.iter().map(|l| l.0).collect();
    let from = money_through(tx, facility, s.method, s.account_id).await?;
    repo::lock_payables(tx, facility, &ids).await?;
    let rows = repo::payables(
        tx,
        facility,
        &PayableFilter {
            ids: Some(&ids),
            ..PayableFilter::default()
        },
    )
    .await?;
    let first = rows
        .first()
        .ok_or(AppError::NotFound("finance.payable_not_found"))?;
    if rows
        .iter()
        .any(|r| (r.supplier_id, r.creditor_id) != (first.supplier_id, first.creditor_id))
    {
        return Err(AppError::invalid("lines", "finance.one_creditor"));
    }
    let no = number(tx, facility, "BK").await?;
    for &(payable, money, deduction) in lines {
        let row = rows
            .iter()
            .find(|r| r.id == payable)
            .ok_or(AppError::NotFound("finance.payable_not_found"))?;
        let settles = money + deduction;
        if row.status != PayableStatus::Open.as_str() {
            return Err(AppError::Conflict("finance.payable_closed"));
        }
        if row.lodging_status.as_deref() == Some(LodgingStatus::Lodged.as_str()) {
            return Err(AppError::Conflict("finance.invoice_not_validated"));
        }
        if settles.is_zero() || settles > row.amount - row.settled {
            return Err(AppError::invalid("amount", "billing.more_than_owed"));
        }
        let id = Uuid::now_v7();
        repo::insert_payment(
            tx,
            &NewPayablePayment {
                id,
                facility_id: facility,
                payable_id: row.id,
                number: &no,
                paid_on: s.paid_on,
                method: s.method.as_str(),
                account_id: s.account_id,
                amount: money,
                deduction,
                reference: s.reference,
                note: s.note,
                paid_by: s.by,
            },
        )
        .await?;
        if !repo::settle_payable(tx, facility, row.id, settles).await? {
            return Err(AppError::Conflict("finance.payable_closed"));
        }
        let kind = PayableKind::parse(&row.kind).unwrap_or(PayableKind::Expense);
        record(
            tx,
            facility,
            Record {
                source: JournalSource::PayablePayment,
                source_id: id,
                date: s.paid_on,
                description: &format!("Pembayaran utang {} ({no}, {})", row.number, row.owed_to),
                lines: vec![
                    (debt_key(kind), settles),
                    (from.clone(), -money),
                    (PAYABLE_DIFFERENCE.into(), -deduction),
                ],
                by: Some(s.by),
            },
        )
        .await?;
    }
    Ok(no)
}

// ----- invoices handed in -----------------------------------------------------------------

fn lodging_dto(r: LodgingRow) -> InvoiceLodging {
    InvoiceLodging {
        id: r.id,
        number: r.number,
        supplier_id: r.supplier_id,
        supplier_name: r.supplier_name,
        lodged_on: r.lodged_on,
        handed_by: r.handed_by,
        note: r.note,
        status: LodgingStatus::parse(&r.status).unwrap_or(LodgingStatus::Lodged),
        items: r.items,
        amount: r.amount,
        created_by_name: r.created_by_name,
        decided_by_name: r.decided_by_name,
        decided_at: r.decided_at,
        decision_note: r.decision_note,
    }
}

pub async fn lodgings(app: &App, p: &Principal, facility: Uuid) -> AppResult<Vec<InvoiceLodging>> {
    can_read(p, facility)?;
    let mut tx = app.facility_tx(facility).await?;
    Ok(repo::lodgings(&mut tx, facility, None)
        .await?
        .into_iter()
        .map(lodging_dto)
        .collect())
}

async fn lodging_detail(tx: &mut Tx, facility: Uuid, id: Uuid) -> AppResult<InvoiceLodgingDetail> {
    let lodging = repo::lodgings(tx, facility, Some(id))
        .await?
        .into_iter()
        .next()
        .map(lodging_dto)
        .ok_or(AppError::NotFound("finance.lodging_not_found"))?;
    let payables = list(
        tx,
        facility,
        &PayableFilter {
            lodging_id: Some(id),
            ..PayableFilter::default()
        },
    )
    .await?;
    Ok(InvoiceLodgingDetail { lodging, payables })
}

pub async fn lodging(
    app: &App,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
) -> AppResult<InvoiceLodgingDetail> {
    can_read(p, facility)?;
    let mut tx = app.facility_tx(facility).await?;
    lodging_detail(&mut tx, facility, id).await
}

pub async fn create_lodging(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    input: &InvoiceLodgingInput,
) -> AppResult<InvoiceLodgingDetail> {
    p.require(FacilityId(facility), codes::PAYABLE_MANAGE)?;
    let ids: HashSet<Uuid> = input.payable_ids.iter().copied().collect();
    if ids.is_empty() || ids.len() > MAX_LINES {
        return Err(AppError::invalid("payable_ids", "common.required"));
    }
    let ids: Vec<Uuid> = ids.into_iter().collect();
    let handed_by = validate::required("handed_by", &input.handed_by, 120)?;
    let note = validate::optional("note", input.note.as_deref(), 500)?;
    let mut tx = app.facility_tx(facility).await?;
    let lodged_on = money_day(&mut tx, facility, "lodged_on", input.lodged_on).await?;
    let supplier = stock::get_supplier(&mut tx, facility, input.supplier_id)
        .await?
        .ok_or(AppError::NotFound("stock.supplier_not_found"))?;
    let id = Uuid::now_v7();
    let no = number(&mut tx, facility, "TF").await?;
    repo::insert_lodging(
        &mut tx,
        &NewLodging {
            id,
            facility_id: facility,
            number: &no,
            supplier_id: supplier.id,
            lodged_on,
            handed_by: &handed_by,
            note: note.as_deref(),
            created_by: p.user_id.0,
        },
    )
    .await?;
    let taken = repo::take_into_lodging(&mut tx, facility, id, supplier.id, &ids).await?;
    if usize::try_from(taken).ok() != Some(ids.len()) {
        return Err(AppError::Conflict("finance.invoice_not_open"));
    }
    let mut r = audit_for(
        meta,
        p,
        facility,
        "finance.lodging.create",
        "invoice_lodging",
        id,
    );
    r.details = json!({ "number": no, "items": ids.len() });
    audit::append(&mut tx, &r).await?;
    let out = lodging_detail(&mut tx, facility, id).await?;
    tx.commit().await?;
    Ok(out)
}

/// Validates the invoices, so that they can be paid, or sends them back.
pub async fn decide_lodging(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
    input: &InvoiceLodgingDecision,
) -> AppResult<InvoiceLodgingDetail> {
    p.require(FacilityId(facility), codes::PAYABLE_VALIDATE)?;
    let note = if input.validate {
        validate::optional("note", input.note.as_deref(), 500)?
    } else {
        Some(validate::required(
            "note",
            input.note.as_deref().unwrap_or_default(),
            500,
        )?)
    };
    let (status, action) = if input.validate {
        (LodgingStatus::Validated, "finance.lodging.validate")
    } else {
        (LodgingStatus::Rejected, "finance.lodging.reject")
    };
    let mut tx = app.facility_tx(facility).await?;
    lodging_detail(&mut tx, facility, id).await?;
    if !repo::decide_lodging(
        &mut tx,
        facility,
        id,
        status.as_str(),
        note.as_deref(),
        p.user_id.0,
    )
    .await?
    {
        return Err(AppError::Conflict("finance.already_decided"));
    }
    if !input.validate {
        repo::release_lodging(&mut tx, id).await?;
    }
    let mut r = audit_for(meta, p, facility, action, "invoice_lodging", id);
    r.reason = note;
    audit::append(&mut tx, &r).await?;
    let out = lodging_detail(&mut tx, facility, id).await?;
    tx.commit().await?;
    Ok(out)
}
