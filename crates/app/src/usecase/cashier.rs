// SPDX-License-Identifier: AGPL-3.0-or-later
//! The cashier beyond paying an invoice: extra charges and discounts,
//! deposits, guarantors, what stays owed and how it is collected, and the
//! cash count of each shift.
//!
//! Money that was taken or given back is recorded once and never changed.
//! Each time, a journal is made at once from the posting rules, or waits on
//! the finance page until its rule is set.

use super::{audit_for, lookup, validate};
use crate::dto::{
    Adjustment, AdjustmentInput, CashPeriodQuery, CashSum, CashierShift, CloseShiftInput,
    Collection, CollectionDecision, CollectionDetail, CollectionInput, CollectionPaymentInput,
    CurrentCashierShift, Deposit, DepositBalance, DepositInput, Guarantor, GuarantorInput,
    InvoiceSettings, OpenShiftInput, PatientDeposit, PaymentInput, Receivable, ReceivableDetail,
    ReceivableInput, ReceivablePayment, ReceivablePaymentInput, ReceivableQuery,
};
use crate::state::Tx;
use crate::usecase::finance::{Record, record};
use crate::{App, AppError, AppResult, RequestMeta};
use rosela_auth::authz::Principal;
use rosela_db::repo::billing::{self as bill, InvoiceRow, PaymentRow};
use rosela_db::repo::cashier::{
    self as repo, CollectionRow, DepositRow, GuarantorRow, NewAdjustment, NewCollection,
    NewDeposit, NewReceivable, NewReceivablePayment, ReceivableFilter, ReceivableRow, ShiftRow,
};
use rosela_db::repo::{audit, core, patient, visit};
use rosela_domain::billing::{
    AdjustmentKind, CollectionStatus, Debtor, DepositKind, GuarantorKind, InvoiceStatus,
    MoneyMethod, PaymentMethod, ReceivableKind, ReceivableStatus, check_edc_reference,
    document_number,
};
use rosela_domain::finance::{
    JournalSource, LOANS, RECEIVABLE_DIFFERENCE, SERVICE_INCOME, payment_key,
};
use rosela_domain::ids::FacilityId;
use rosela_domain::permission::codes;
use rust_decimal::Decimal;
use serde_json::json;
use time::{Date, Duration, OffsetDateTime};
use uuid::Uuid;

/// Days a patient has to pay what stays owed, unless a date is given.
pub(crate) const PATIENT_DAYS: i64 = 30;

/// An amount above zero in whole sen.
fn positive(field: &'static str, v: Decimal) -> AppResult<Decimal> {
    if v <= Decimal::ZERO || v.round_dp(2) != v {
        return Err(AppError::invalid(field, "billing.amount_invalid"));
    }
    Ok(v)
}

/// The posting rule of money taken by hand.
pub(crate) fn money_key(m: MoneyMethod) -> String {
    payment_key(match m {
        MoneyMethod::Cash => PaymentMethod::Cash,
        MoneyMethod::Edc => PaymentMethod::Edc,
        MoneyMethod::Transfer => PaymentMethod::Transfer,
    })
}

/// The reference that goes with a method: none for cash, the approval code
/// of an EDC terminal, or anything that identifies a transfer.
pub(crate) fn reference(method: MoneyMethod, given: Option<&str>) -> AppResult<Option<String>> {
    Ok(match method {
        MoneyMethod::Cash => None,
        MoneyMethod::Edc => Some(check_edc_reference(&validate::required(
            "reference",
            given.unwrap_or(""),
            40,
        )?)?),
        MoneyMethod::Transfer => Some(validate::required("reference", given.unwrap_or(""), 60)?),
    })
}

pub(crate) async fn number(tx: &mut Tx, facility: Uuid, prefix: &str) -> AppResult<String> {
    let year = core::facility_today(tx, facility).await?.0.year();
    let n = repo::next_number(tx, facility, prefix, year).await?;
    Ok(document_number(prefix, year, n))
}

// ----- extra charges and discounts -------------------------------------------------

async fn adjustment_list(
    tx: &mut Tx,
    facility: Uuid,
    visit_id: Uuid,
) -> AppResult<Vec<Adjustment>> {
    Ok(repo::adjustments(tx, facility, visit_id)
        .await?
        .into_iter()
        .map(|a| Adjustment {
            id: a.id,
            kind: AdjustmentKind::parse(&a.kind).unwrap_or(AdjustmentKind::Extra),
            description: a.description,
            amount: a.amount,
            created_by_name: a.created_by_name,
            created_at: a.created_at,
        })
        .collect())
}

pub async fn adjustments(
    app: &App,
    p: &Principal,
    facility: Uuid,
    visit_id: Uuid,
) -> AppResult<Vec<Adjustment>> {
    p.require(FacilityId(facility), codes::INVOICE_READ)?;
    let mut tx = app.facility_tx(facility).await?;
    adjustment_list(&mut tx, facility, visit_id).await
}

/// A visit whose invoice was not paid yet.
pub(crate) async fn unpaid_visit(tx: &mut Tx, facility: Uuid, visit_id: Uuid) -> AppResult<()> {
    visit::get(tx, facility, visit_id)
        .await?
        .ok_or(AppError::NotFound("visit.not_found"))?;
    if bill::invoice_of_visit(tx, facility, visit_id)
        .await?
        .is_some_and(|i| i.status == InvoiceStatus::Paid.as_str())
    {
        return Err(AppError::Conflict("billing.invoice_paid"));
    }
    Ok(())
}

/// Adds a charge or a discount. The invoice takes it over when it is
/// prepared again or paid.
pub async fn add_adjustment(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    visit_id: Uuid,
    input: &AdjustmentInput,
) -> AppResult<Vec<Adjustment>> {
    p.require(FacilityId(facility), codes::ADJUSTMENT_MANAGE)?;
    let description = validate::required("description", &input.description, 200)?;
    let amount = positive("amount", input.amount)?;
    let mut tx = app.facility_tx(facility).await?;
    unpaid_visit(&mut tx, facility, visit_id).await?;
    let id = Uuid::now_v7();
    repo::insert_adjustment(
        &mut tx,
        &NewAdjustment {
            id,
            facility_id: facility,
            visit_id,
            kind: input.kind.as_str(),
            description: &description,
            amount,
            created_by: p.user_id.0,
        },
    )
    .await?;
    let mut r = audit_for(
        meta,
        p,
        facility,
        "billing.adjustment.add",
        "visit",
        visit_id,
    );
    r.details =
        json!({ "adjustment": id, "kind": input.kind.as_str(), "amount": amount.to_string() });
    audit::append(&mut tx, &r).await?;
    let out = adjustment_list(&mut tx, facility, visit_id).await?;
    tx.commit().await?;
    app.events.billing_changed(facility, visit_id).await;
    Ok(out)
}

pub async fn remove_adjustment(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    visit_id: Uuid,
    id: Uuid,
) -> AppResult<Vec<Adjustment>> {
    p.require(FacilityId(facility), codes::ADJUSTMENT_MANAGE)?;
    let mut tx = app.facility_tx(facility).await?;
    unpaid_visit(&mut tx, facility, visit_id).await?;
    if !repo::remove_adjustment(&mut tx, facility, visit_id, id, p.user_id.0).await? {
        return Err(AppError::NotFound("billing.adjustment_not_found"));
    }
    let mut r = audit_for(
        meta,
        p,
        facility,
        "billing.adjustment.remove",
        "visit",
        visit_id,
    );
    r.details = json!({ "adjustment": id });
    audit::append(&mut tx, &r).await?;
    let out = adjustment_list(&mut tx, facility, visit_id).await?;
    tx.commit().await?;
    app.events.billing_changed(facility, visit_id).await;
    Ok(out)
}

pub async fn settings(app: &App, p: &Principal, facility: Uuid) -> AppResult<InvoiceSettings> {
    p.require(FacilityId(facility), codes::INVOICE_READ)?;
    let mut tx = app.facility_tx(facility).await?;
    Ok(InvoiceSettings {
        note: repo::invoice_note(&mut tx, facility).await?,
    })
}

pub async fn save_settings(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    input: &InvoiceSettings,
) -> AppResult<InvoiceSettings> {
    p.require(FacilityId(facility), codes::TARIFF_ASSIGN)?;
    let note = validate::optional("note", input.note.as_deref(), 500)?;
    let mut tx = app.facility_tx(facility).await?;
    repo::set_invoice_note(&mut tx, facility, note.as_deref()).await?;
    let r = audit_for(
        meta,
        p,
        facility,
        "billing.settings.save",
        "facility",
        facility,
    );
    audit::append(&mut tx, &r).await?;
    tx.commit().await?;
    Ok(InvoiceSettings { note })
}

// ----- guarantors --------------------------------------------------------------------

fn guarantor_dto(g: GuarantorRow) -> Guarantor {
    Guarantor {
        id: g.id,
        kind: GuarantorKind::parse(&g.kind).unwrap_or(GuarantorKind::Other),
        code: g.code,
        name: g.name,
        contact: g.contact,
        phone: g.phone,
        email: g.email,
        address: g.address,
        payment_days: g.payment_days,
        is_active: g.is_active,
    }
}

pub async fn guarantors(app: &App, p: &Principal, facility: Uuid) -> AppResult<Vec<Guarantor>> {
    let f = FacilityId(facility);
    // Whoever bills, sells to or books for a guarantor picks one.
    let may = [
        codes::RECEIVABLE_READ,
        codes::GUARANTOR_MANAGE,
        codes::SALE_MANAGE,
        codes::VISIT_MANAGE,
    ];
    if !may.iter().any(|c| p.can(f, c)) {
        p.require(f, codes::INVOICE_READ)?;
    }
    let mut tx = app.facility_tx(facility).await?;
    Ok(repo::guarantors(&mut tx, facility)
        .await?
        .into_iter()
        .map(guarantor_dto)
        .collect())
}

/// Adds a guarantor, or changes one when `id` is given.
pub async fn save_guarantor(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Option<Uuid>,
    input: &GuarantorInput,
) -> AppResult<Guarantor> {
    p.require(FacilityId(facility), codes::GUARANTOR_MANAGE)?;
    if !(0..=365).contains(&input.payment_days) {
        return Err(AppError::invalid("payment_days", "billing.days_invalid"));
    }
    rosela_domain::facility::validate_code("code", &input.code)?;
    let row = GuarantorRow {
        id: id.unwrap_or_else(Uuid::now_v7),
        facility_id: facility,
        kind: input.kind.as_str().into(),
        code: input.code.clone(),
        name: validate::required("name", &input.name, 150)?,
        contact: validate::optional("contact", input.contact.as_deref(), 120)?,
        phone: validate::optional("phone", input.phone.as_deref(), 40)?,
        email: validate::email(input.email.as_deref())?,
        address: validate::optional("address", input.address.as_deref(), 300)?,
        payment_days: input.payment_days,
        is_active: input.is_active,
    };
    let mut tx = app.facility_tx(facility).await?;
    if let Some(id) = id {
        repo::get_guarantor(&mut tx, facility, id)
            .await?
            .ok_or(AppError::NotFound("billing.guarantor_not_found"))?;
    }
    repo::save_guarantor(&mut tx, &row).await?;
    let r = audit_for(
        meta,
        p,
        facility,
        "billing.guarantor.save",
        "guarantor",
        row.id,
    );
    audit::append(&mut tx, &r).await?;
    tx.commit().await?;
    Ok(guarantor_dto(row))
}

pub(crate) async fn active_guarantor(
    tx: &mut Tx,
    facility: Uuid,
    id: Uuid,
) -> AppResult<GuarantorRow> {
    repo::get_guarantor(tx, facility, id)
        .await?
        .filter(|g| g.is_active)
        .ok_or(AppError::invalid(
            "guarantor_id",
            "billing.guarantor_not_found",
        ))
}

// ----- deposits ----------------------------------------------------------------------

fn deposit_dto(d: DepositRow) -> Deposit {
    Deposit {
        id: d.id,
        number: d.number,
        patient_id: d.patient_id,
        mrn: d.mrn,
        patient_name: d.patient_name,
        kind: DepositKind::parse(&d.kind).unwrap_or(DepositKind::Received),
        amount: d.amount,
        method: d.method.as_deref().and_then(MoneyMethod::parse),
        reference: d.reference,
        invoice_number: d.invoice_number,
        note: d.note,
        created_by_name: d.created_by_name,
        created_at: d.created_at,
    }
}

async fn load_deposit(tx: &mut Tx, facility: Uuid, patient_id: Uuid) -> AppResult<PatientDeposit> {
    let pat = patient::get(tx, facility, patient_id)
        .await?
        .ok_or(AppError::NotFound("patient.not_found"))?;
    Ok(PatientDeposit {
        patient_id,
        mrn: pat.mrn,
        patient_name: pat.full_name,
        balance: repo::deposit_balance(tx, facility, patient_id).await?,
        entries: repo::deposits(tx, facility, Some(patient_id), None, None)
            .await?
            .into_iter()
            .map(deposit_dto)
            .collect(),
    })
}

pub async fn patient_deposit(
    app: &App,
    p: &Principal,
    facility: Uuid,
    patient_id: Uuid,
) -> AppResult<PatientDeposit> {
    p.require(FacilityId(facility), codes::INVOICE_READ)?;
    let mut tx = app.facility_tx(facility).await?;
    load_deposit(&mut tx, facility, patient_id).await
}

pub async fn deposits(
    app: &App,
    p: &Principal,
    facility: Uuid,
    q: &CashPeriodQuery,
) -> AppResult<Vec<Deposit>> {
    p.require(FacilityId(facility), codes::INVOICE_READ)?;
    let mut tx = app.facility_tx(facility).await?;
    let (from, to) =
        lookup::period(&mut tx, facility, q.from, q.to, "billing.period_invalid").await?;
    Ok(
        repo::deposits(&mut tx, facility, None, Some(from), Some(to))
            .await?
            .into_iter()
            .map(deposit_dto)
            .collect(),
    )
}

/// Patients with money on deposit.
pub async fn deposit_balances(
    app: &App,
    p: &Principal,
    facility: Uuid,
) -> AppResult<Vec<DepositBalance>> {
    p.require(FacilityId(facility), codes::INVOICE_READ)?;
    let mut tx = app.facility_tx(facility).await?;
    Ok(repo::deposit_balances(&mut tx, facility)
        .await?
        .into_iter()
        .map(|b| DepositBalance {
            patient_id: b.patient_id,
            mrn: b.mrn,
            patient_name: b.patient_name,
            balance: b.balance,
        })
        .collect())
}

/// Takes a deposit, or gives back what is left of it.
pub async fn save_deposit(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    patient_id: Uuid,
    input: &DepositInput,
) -> AppResult<PatientDeposit> {
    p.require(FacilityId(facility), codes::DEPOSIT_MANAGE)?;
    let amount = positive("amount", input.amount)?;
    let reference = reference(input.method, input.reference.as_deref())?;
    let note = validate::optional("note", input.note.as_deref(), 300)?;
    let mut tx = app.facility_tx(facility).await?;
    let pat = patient::get(&mut tx, facility, patient_id)
        .await?
        .ok_or(AppError::NotFound("patient.not_found"))?;
    repo::lock_deposit(&mut tx, patient_id).await?;
    let (kind, signed) = if input.refund {
        if repo::deposit_balance(&mut tx, facility, patient_id).await? < amount {
            return Err(AppError::Conflict("billing.deposit_too_small"));
        }
        (DepositKind::Refunded, -amount)
    } else {
        (DepositKind::Received, amount)
    };
    let id = Uuid::now_v7();
    let number = number(&mut tx, facility, "UM").await?;
    repo::insert_deposit(
        &mut tx,
        &NewDeposit {
            id,
            facility_id: facility,
            patient_id,
            number: &number,
            kind: kind.as_str(),
            amount: signed,
            method: Some(input.method.as_str()),
            reference: reference.as_deref(),
            invoice_id: None,
            note: note.as_deref(),
            created_by: p.user_id.0,
        },
    )
    .await?;
    let what = if input.refund {
        "Pengembalian uang muka"
    } else {
        "Uang muka"
    };
    let date = core::facility_today(&mut tx, facility).await?.0;
    record(
        &mut tx,
        facility,
        Record {
            source: JournalSource::Deposit,
            source_id: id,
            date,
            description: &format!("{what} {number} ({})", pat.full_name),
            lines: vec![
                (money_key(input.method), signed),
                (payment_key(PaymentMethod::Deposit), -signed),
            ],
            by: Some(p.user_id.0),
        },
    )
    .await?;
    let mut r = audit_for(
        meta,
        p,
        facility,
        "billing.deposit.record",
        "patient",
        patient_id,
    );
    r.details = json!({ "number": number, "kind": kind.as_str(), "amount": signed.to_string() });
    audit::append(&mut tx, &r).await?;
    let out = load_deposit(&mut tx, facility, patient_id).await?;
    tx.commit().await?;
    Ok(out)
}

// ----- the parts of an invoice not paid now ---------------------------------------------

/// Takes the deposit's part of a payment off the deposit and writes down
/// what stays owed. A BPJS visit stays owed by BPJS until the claim is paid.
pub(crate) async fn settle_parts(
    tx: &mut Tx,
    facility: Uuid,
    by: Uuid,
    inv: &InvoiceRow,
    paid: &PaymentRow,
    input: &PaymentInput,
) -> AppResult<()> {
    let today = core::facility_today(tx, facility).await?.0;
    if !paid.deposit_amount.is_zero() {
        repo::lock_deposit(tx, inv.patient_id).await?;
        if repo::deposit_balance(tx, facility, inv.patient_id).await? < paid.deposit_amount {
            return Err(AppError::Conflict("billing.deposit_too_small"));
        }
        let number = number(tx, facility, "UM").await?;
        repo::insert_deposit(
            tx,
            &NewDeposit {
                id: Uuid::now_v7(),
                facility_id: facility,
                patient_id: inv.patient_id,
                number: &number,
                kind: DepositKind::Applied.as_str(),
                amount: -paid.deposit_amount,
                method: None,
                reference: None,
                invoice_id: Some(inv.id),
                note: None,
                created_by: by,
            },
        )
        .await?;
    }
    let bpjs = paid.method == PaymentMethod::Bpjs.as_str();
    let amount = if bpjs {
        paid.amount
    } else {
        paid.receivable_amount
    };
    if amount.is_zero() {
        return Ok(());
    }
    let owed = input.receivable.as_ref().filter(|_| !bpjs);
    let guarantor = match owed.and_then(|o| o.guarantor_id) {
        Some(id) => Some(active_guarantor(tx, facility, id).await?),
        None => None,
    };
    let days = guarantor
        .as_ref()
        .map_or(PATIENT_DAYS, |g| i64::from(g.payment_days));
    let due_on = owed
        .and_then(|o| o.due_on)
        .unwrap_or(today + Duration::days(days));
    if due_on < today {
        return Err(AppError::invalid("due_on", "billing.due_before_issue"));
    }
    let debtor = if bpjs {
        Debtor::Bpjs
    } else if guarantor.is_some() {
        Debtor::Guarantor
    } else {
        Debtor::Patient
    };
    let number = number(tx, facility, "PT").await?;
    repo::insert_receivable(
        tx,
        &NewReceivable {
            id: Uuid::now_v7(),
            facility_id: facility,
            number: &number,
            kind: ReceivableKind::Invoice.as_str(),
            debtor: debtor.as_str(),
            patient_id: Some(inv.patient_id),
            guarantor_id: guarantor.map(|g| g.id),
            person_name: None,
            invoice_id: Some(inv.id),
            category: None,
            description: &format!("Tagihan {}", inv.number),
            amount,
            issued_on: today,
            due_on,
            created_by: by,
        },
    )
    .await?;
    Ok(())
}

/// Puts the deposit back and cancels what was owed when an invoice is
/// voided. Refused once something was paid on the receivable.
pub(crate) async fn undo_parts(
    tx: &mut Tx,
    facility: Uuid,
    by: Uuid,
    inv: &InvoiceRow,
) -> AppResult<()> {
    let Some(paid) = bill::payment_of(tx, facility, inv.id).await? else {
        return Ok(());
    };
    let filter = ReceivableFilter {
        invoice_id: Some(inv.id),
        ..ReceivableFilter::default()
    };
    for r in repo::receivables(tx, facility, &filter).await? {
        if !repo::void_receivable(tx, facility, r.id).await? {
            return Err(AppError::Conflict("billing.receivable_paid"));
        }
    }
    if !paid.deposit_amount.is_zero() {
        repo::lock_deposit(tx, inv.patient_id).await?;
        let number = number(tx, facility, "UM").await?;
        repo::insert_deposit(
            tx,
            &NewDeposit {
                id: Uuid::now_v7(),
                facility_id: facility,
                patient_id: inv.patient_id,
                number: &number,
                kind: DepositKind::Returned.as_str(),
                amount: paid.deposit_amount,
                method: None,
                reference: None,
                invoice_id: Some(inv.id),
                note: None,
                created_by: by,
            },
        )
        .await?;
    }
    Ok(())
}

// ----- receivables ------------------------------------------------------------------------

const BPJS_NAME: &str = "BPJS Kesehatan";

fn receivable_dto(r: ReceivableRow) -> Receivable {
    let debtor = Debtor::parse(&r.debtor).unwrap_or(Debtor::Person);
    let debtor_name = match debtor {
        Debtor::Bpjs => Some(BPJS_NAME.to_owned()),
        Debtor::Guarantor => r.guarantor_name,
        Debtor::Patient => r.patient_name.clone(),
        Debtor::Person => r.person_name,
    };
    Receivable {
        id: r.id,
        number: r.number,
        kind: ReceivableKind::parse(&r.kind).unwrap_or(ReceivableKind::Service),
        debtor,
        debtor_name: debtor_name.unwrap_or_default(),
        patient_id: r.patient_id,
        mrn: r.mrn,
        patient_name: r.patient_name,
        guarantor_id: r.guarantor_id,
        invoice_id: r.invoice_id,
        invoice_number: r.invoice_number,
        collection_id: r.collection_id,
        collection_number: r.collection_number,
        category: r.category,
        description: r.description,
        amount: r.amount,
        settled: r.settled,
        outstanding: if r.status == ReceivableStatus::Void.as_str() {
            Decimal::ZERO
        } else {
            r.amount - r.settled
        },
        status: ReceivableStatus::parse(&r.status).unwrap_or(ReceivableStatus::Open),
        issued_on: r.issued_on,
        due_on: r.due_on,
    }
}

pub async fn receivables(
    app: &App,
    p: &Principal,
    facility: Uuid,
    q: &ReceivableQuery,
) -> AppResult<Vec<Receivable>> {
    p.require(FacilityId(facility), codes::RECEIVABLE_READ)?;
    let mut tx = app.facility_tx(facility).await?;
    let filter = ReceivableFilter {
        kind: q.kind.map(ReceivableKind::as_str),
        debtor: q.debtor.map(Debtor::as_str),
        status: q.status.map(ReceivableStatus::as_str),
        guarantor_id: q.guarantor_id,
        patient_id: q.patient_id,
        from: q.from,
        to: q.to,
        ..ReceivableFilter::default()
    };
    Ok(repo::receivables(&mut tx, facility, &filter)
        .await?
        .into_iter()
        .map(receivable_dto)
        .collect())
}

async fn one_receivable(tx: &mut Tx, facility: Uuid, id: Uuid) -> AppResult<ReceivableRow> {
    let filter = ReceivableFilter {
        id: Some(id),
        ..ReceivableFilter::default()
    };
    repo::receivables(tx, facility, &filter)
        .await?
        .pop()
        .ok_or(AppError::NotFound("billing.receivable_not_found"))
}

async fn detail(tx: &mut Tx, facility: Uuid, id: Uuid) -> AppResult<ReceivableDetail> {
    let row = one_receivable(tx, facility, id).await?;
    Ok(ReceivableDetail {
        receivable: receivable_dto(row),
        payments: repo::receivable_payments(tx, facility, id)
            .await?
            .into_iter()
            .map(|p| ReceivablePayment {
                id: p.id,
                number: p.number,
                paid_on: p.paid_on,
                method: p.method.as_deref().and_then(MoneyMethod::parse),
                amount: p.amount,
                difference: p.difference,
                reference: p.reference,
                note: p.note,
                received_by_name: p.received_by_name,
            })
            .collect(),
    })
}

pub async fn receivable(
    app: &App,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
) -> AppResult<ReceivableDetail> {
    p.require(FacilityId(facility), codes::RECEIVABLE_READ)?;
    let mut tx = app.facility_tx(facility).await?;
    detail(&mut tx, facility, id).await
}

/// Writes down a service to a company or person outside a visit, or money
/// lent.
pub async fn create_receivable(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    input: &ReceivableInput,
) -> AppResult<ReceivableDetail> {
    p.require(FacilityId(facility), codes::RECEIVABLE_MANAGE)?;
    let amount = positive("amount", input.amount)?;
    let description = validate::required("description", &input.description, 300)?;
    let category = validate::optional("category", input.category.as_deref(), 80)?;
    let person = validate::optional("person_name", input.person_name.as_deref(), 150)?;
    let mut tx = app.facility_tx(facility).await?;
    let guarantor = match input.guarantor_id {
        Some(id) => Some(active_guarantor(&mut tx, facility, id).await?),
        None => None,
    };
    let (debtor, person) = match (&guarantor, person) {
        (Some(_), None) => (Debtor::Guarantor, None),
        (None, Some(name)) => (Debtor::Person, Some(name)),
        _ => return Err(AppError::invalid("person_name", "billing.one_debtor")),
    };
    let against = match (input.kind, input.method) {
        (ReceivableKind::Service, _) => (
            payment_key(PaymentMethod::Receivable),
            SERVICE_INCOME.to_owned(),
        ),
        (ReceivableKind::Loan, Some(m)) => (LOANS.to_owned(), money_key(m)),
        (ReceivableKind::Loan, None) => {
            return Err(AppError::invalid("method", "common.required"));
        }
        (ReceivableKind::Invoice | ReceivableKind::DrugSale | ReceivableKind::ShopSale, _) => {
            return Err(AppError::invalid("kind", "billing.receivable_kind"));
        }
    };
    let today = core::facility_today(&mut tx, facility).await?.0;
    let issued_on = input.issued_on.unwrap_or(today);
    if issued_on > today {
        return Err(AppError::invalid("issued_on", "billing.date_in_future"));
    }
    let days = guarantor
        .as_ref()
        .map_or(PATIENT_DAYS, |g| i64::from(g.payment_days));
    let due_on = input.due_on.unwrap_or(issued_on + Duration::days(days));
    if due_on < issued_on {
        return Err(AppError::invalid("due_on", "billing.due_before_issue"));
    }
    let id = Uuid::now_v7();
    let number = number(&mut tx, facility, "PT").await?;
    let name = guarantor
        .as_ref()
        .map(|g| g.name.clone())
        .or_else(|| person.clone())
        .unwrap_or_default();
    repo::insert_receivable(
        &mut tx,
        &NewReceivable {
            id,
            facility_id: facility,
            number: &number,
            kind: input.kind.as_str(),
            debtor: debtor.as_str(),
            patient_id: None,
            guarantor_id: input.guarantor_id,
            person_name: person.as_deref(),
            invoice_id: None,
            category: category.as_deref(),
            description: &description,
            amount,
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
            source: JournalSource::Receivable,
            source_id: id,
            date: issued_on,
            description: &format!("Piutang {number} ({name})"),
            lines: vec![(against.0, amount), (against.1, -amount)],
            by: Some(p.user_id.0),
        },
    )
    .await?;
    let mut r = audit_for(
        meta,
        p,
        facility,
        "billing.receivable.create",
        "receivable",
        id,
    );
    r.details =
        json!({ "number": number, "kind": input.kind.as_str(), "amount": amount.to_string() });
    audit::append(&mut tx, &r).await?;
    let out = detail(&mut tx, facility, id).await?;
    tx.commit().await?;
    Ok(out)
}

/// One payment to write down on a receivable.
struct Paying<'a> {
    paid_on: Date,
    method: Option<MoneyMethod>,
    amount: Decimal,
    difference: Decimal,
    reference: Option<&'a str>,
    note: Option<&'a str>,
}

/// Records a payment on a locked receivable and journalises it.
async fn take_payment(
    tx: &mut Tx,
    facility: Uuid,
    by: Uuid,
    r: &ReceivableRow,
    pay: &Paying<'_>,
) -> AppResult<()> {
    if r.status != ReceivableStatus::Open.as_str() {
        return Err(AppError::Conflict("billing.receivable_closed"));
    }
    let settles = pay.amount + pay.difference;
    if settles <= Decimal::ZERO || settles > r.amount - r.settled {
        return Err(AppError::invalid("amount", "billing.more_than_owed"));
    }
    let id = Uuid::now_v7();
    let number = number(tx, facility, "BP").await?;
    repo::insert_receivable_payment(
        tx,
        &NewReceivablePayment {
            id,
            facility_id: facility,
            receivable_id: r.id,
            number: &number,
            paid_on: pay.paid_on,
            method: pay.method.map(MoneyMethod::as_str),
            amount: pay.amount,
            difference: pay.difference,
            reference: pay.reference,
            note: pay.note,
            received_by: by,
        },
    )
    .await?;
    if !repo::settle_receivable(tx, facility, r.id, settles).await? {
        return Err(AppError::Conflict("billing.receivable_closed"));
    }
    let owed_on = match (ReceivableKind::parse(&r.kind), Debtor::parse(&r.debtor)) {
        (Some(ReceivableKind::Loan), _) => LOANS.to_owned(),
        (_, Some(Debtor::Bpjs)) => payment_key(PaymentMethod::Bpjs),
        _ => payment_key(PaymentMethod::Receivable),
    };
    let mut lines = vec![
        (RECEIVABLE_DIFFERENCE.to_owned(), pay.difference),
        (owed_on, -settles),
    ];
    if let Some(m) = pay.method {
        lines.insert(0, (money_key(m), pay.amount));
    }
    record(
        tx,
        facility,
        Record {
            source: JournalSource::ReceivablePayment,
            source_id: id,
            date: pay.paid_on,
            description: &format!("Pembayaran piutang {} ({number})", r.number),
            lines,
            by: Some(by),
        },
    )
    .await
}

/// The day a payment came in: today by default, never later.
async fn day_paid(tx: &mut Tx, facility: Uuid, given: Option<Date>) -> AppResult<Date> {
    let today = core::facility_today(tx, facility).await?.0;
    match given {
        Some(d) if d > today => Err(AppError::invalid("paid_on", "billing.date_in_future")),
        Some(d) => Ok(d),
        None => Ok(today),
    }
}

/// Records money received for a receivable, a part written off, or both.
/// Without money it is a write-off, which needs the right to approve.
pub async fn pay_receivable(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
    input: &ReceivablePaymentInput,
) -> AppResult<ReceivableDetail> {
    let f = FacilityId(facility);
    p.require(f, codes::RECEIVABLE_MANAGE)?;
    let difference = input.difference.unwrap_or_default();
    if input.amount.is_sign_negative()
        || input.amount.round_dp(2) != input.amount
        || difference.round_dp(2) != difference
    {
        return Err(AppError::invalid("amount", "billing.amount_invalid"));
    }
    if difference > Decimal::ZERO {
        p.require(f, codes::RECEIVABLE_APPROVE)?;
    }
    let (method, reference) = if input.amount.is_zero() {
        (None, None)
    } else {
        let m = input
            .method
            .ok_or(AppError::invalid("method", "common.required"))?;
        (Some(m), reference(m, input.reference.as_deref())?)
    };
    let note = validate::optional("note", input.note.as_deref(), 300)?;
    let mut tx = app.facility_tx(facility).await?;
    repo::lock_receivables(&mut tx, facility, &[id]).await?;
    let row = one_receivable(&mut tx, facility, id).await?;
    let paid_on = day_paid(&mut tx, facility, input.paid_on).await?;
    take_payment(
        &mut tx,
        facility,
        p.user_id.0,
        &row,
        &Paying {
            paid_on,
            method,
            amount: input.amount,
            difference,
            reference: reference.as_deref(),
            note: note.as_deref(),
        },
    )
    .await?;
    let mut r = audit_for(
        meta,
        p,
        facility,
        "billing.receivable.pay",
        "receivable",
        id,
    );
    r.details = json!({ "amount": input.amount.to_string(), "difference": difference.to_string() });
    audit::append(&mut tx, &r).await?;
    let out = detail(&mut tx, facility, id).await?;
    tx.commit().await?;
    Ok(out)
}

// ----- bills to guarantors ------------------------------------------------------------------

fn collection_dto(k: CollectionRow) -> Collection {
    let debtor = Debtor::parse(&k.debtor).unwrap_or(Debtor::Guarantor);
    Collection {
        id: k.id,
        number: k.number,
        debtor,
        guarantor_id: k.guarantor_id,
        debtor_name: k.guarantor_name.unwrap_or_else(|| BPJS_NAME.into()),
        debtor_address: k.guarantor_address,
        status: CollectionStatus::parse(&k.status).unwrap_or(CollectionStatus::Draft),
        issued_on: k.issued_on,
        due_on: k.due_on,
        note: k.note,
        items: k.items,
        amount: k.amount,
        settled: k.settled,
        created_by_name: k.created_by_name,
        approved_by_name: k.approved_by_name,
        approved_at: k.approved_at,
    }
}

pub async fn collections(app: &App, p: &Principal, facility: Uuid) -> AppResult<Vec<Collection>> {
    p.require(FacilityId(facility), codes::RECEIVABLE_READ)?;
    let mut tx = app.facility_tx(facility).await?;
    Ok(repo::collections(&mut tx, facility, None)
        .await?
        .into_iter()
        .map(collection_dto)
        .collect())
}

async fn load_collection(tx: &mut Tx, facility: Uuid, id: Uuid) -> AppResult<CollectionDetail> {
    let k = repo::collections(tx, facility, Some(id))
        .await?
        .pop()
        .ok_or(AppError::NotFound("billing.collection_not_found"))?;
    let filter = ReceivableFilter {
        collection_id: Some(id),
        ..ReceivableFilter::default()
    };
    Ok(CollectionDetail {
        collection: collection_dto(k),
        receivables: repo::receivables(tx, facility, &filter)
            .await?
            .into_iter()
            .map(receivable_dto)
            .collect(),
        invoice_note: repo::invoice_note(tx, facility).await?,
    })
}

pub async fn collection(
    app: &App,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
) -> AppResult<CollectionDetail> {
    p.require(FacilityId(facility), codes::RECEIVABLE_READ)?;
    let mut tx = app.facility_tx(facility).await?;
    load_collection(&mut tx, facility, id).await
}

/// Puts open receivables of one guarantor, or of BPJS, on a bill.
pub async fn create_collection(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    input: &CollectionInput,
) -> AppResult<CollectionDetail> {
    p.require(FacilityId(facility), codes::RECEIVABLE_MANAGE)?;
    let note = validate::optional("note", input.note.as_deref(), 500)?;
    let mut ids = input.receivable_ids.clone();
    ids.sort();
    ids.dedup();
    if ids.is_empty() || ids.len() > 1000 {
        return Err(AppError::invalid(
            "receivable_ids",
            "billing.collection_empty",
        ));
    }
    let mut tx = app.facility_tx(facility).await?;
    let guarantor = match input.guarantor_id {
        Some(id) => Some(active_guarantor(&mut tx, facility, id).await?),
        None => None,
    };
    let today = core::facility_today(&mut tx, facility).await?.0;
    let days = guarantor
        .as_ref()
        .map_or(PATIENT_DAYS, |g| i64::from(g.payment_days));
    let due_on = input.due_on.unwrap_or(today + Duration::days(days));
    if due_on < today {
        return Err(AppError::invalid("due_on", "billing.due_before_issue"));
    }
    let debtor = if guarantor.is_some() {
        Debtor::Guarantor
    } else {
        Debtor::Bpjs
    };
    let id = Uuid::now_v7();
    let number = number(&mut tx, facility, "TG").await?;
    repo::insert_collection(
        &mut tx,
        &NewCollection {
            id,
            facility_id: facility,
            number: &number,
            debtor: debtor.as_str(),
            guarantor_id: input.guarantor_id,
            issued_on: today,
            due_on,
            note: note.as_deref(),
            created_by: p.user_id.0,
        },
    )
    .await?;
    let taken = repo::take_into_collection(
        &mut tx,
        facility,
        id,
        debtor.as_str(),
        input.guarantor_id,
        &ids,
    )
    .await?;
    if usize::try_from(taken).unwrap_or(0) != ids.len() {
        return Err(AppError::Conflict("billing.receivable_not_billable"));
    }
    let mut r = audit_for(
        meta,
        p,
        facility,
        "billing.collection.create",
        "collection",
        id,
    );
    r.details = json!({ "number": number, "items": ids.len() });
    audit::append(&mut tx, &r).await?;
    let out = load_collection(&mut tx, facility, id).await?;
    tx.commit().await?;
    Ok(out)
}

/// Approves a draft so that it can be sent and paid, or cancels it.
pub async fn decide_collection(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
    input: &CollectionDecision,
) -> AppResult<CollectionDetail> {
    p.require(
        FacilityId(facility),
        if input.cancel {
            codes::RECEIVABLE_MANAGE
        } else {
            codes::RECEIVABLE_APPROVE
        },
    )?;
    let status = if input.cancel {
        CollectionStatus::Cancelled
    } else {
        CollectionStatus::Approved
    };
    let mut tx = app.facility_tx(facility).await?;
    load_collection(&mut tx, facility, id).await?;
    if !repo::decide_collection(&mut tx, facility, id, status.as_str(), p.user_id.0).await? {
        return Err(AppError::Conflict("billing.collection_not_draft"));
    }
    if input.cancel {
        repo::release_collection(&mut tx, facility, id).await?;
    }
    let mut r = audit_for(
        meta,
        p,
        facility,
        "billing.collection.decide",
        "collection",
        id,
    );
    r.details = json!({ "status": status.as_str() });
    audit::append(&mut tx, &r).await?;
    let out = load_collection(&mut tx, facility, id).await?;
    tx.commit().await?;
    Ok(out)
}

/// Records one payment for everything still open on an approved bill.
pub async fn pay_collection(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
    input: &CollectionPaymentInput,
) -> AppResult<CollectionDetail> {
    p.require(FacilityId(facility), codes::RECEIVABLE_MANAGE)?;
    let reference = reference(input.method, input.reference.as_deref())?;
    let mut tx = app.facility_tx(facility).await?;
    let bill = load_collection(&mut tx, facility, id).await?;
    if bill.collection.status != CollectionStatus::Approved {
        return Err(AppError::Conflict("billing.collection_not_approved"));
    }
    let ids: Vec<Uuid> = bill.receivables.iter().map(|r| r.id).collect();
    repo::lock_receivables(&mut tx, facility, &ids).await?;
    let filter = ReceivableFilter {
        collection_id: Some(id),
        status: Some(ReceivableStatus::Open.as_str()),
        ..ReceivableFilter::default()
    };
    let open = repo::receivables(&mut tx, facility, &filter).await?;
    let total: Decimal = open.iter().map(|r| r.amount - r.settled).sum();
    if open.is_empty() || input.amount != total {
        return Err(AppError::invalid("amount", "billing.collection_amount"));
    }
    let paid_on = day_paid(&mut tx, facility, input.paid_on).await?;
    for r in &open {
        take_payment(
            &mut tx,
            facility,
            p.user_id.0,
            r,
            &Paying {
                paid_on,
                method: Some(input.method),
                amount: r.amount - r.settled,
                difference: Decimal::ZERO,
                reference: reference.as_deref(),
                note: Some(&bill.collection.number),
            },
        )
        .await?;
    }
    let mut r = audit_for(
        meta,
        p,
        facility,
        "billing.collection.pay",
        "collection",
        id,
    );
    r.details = json!({ "amount": total.to_string(), "items": open.len() });
    audit::append(&mut tx, &r).await?;
    let out = load_collection(&mut tx, facility, id).await?;
    tx.commit().await?;
    Ok(out)
}

// ----- shifts ---------------------------------------------------------------------------------

/// A shift with what came in, and the cash there should be.
async fn shift_dto(tx: &mut Tx, facility: Uuid, s: ShiftRow) -> AppResult<CashierShift> {
    let until = s.closed_at.unwrap_or_else(OffsetDateTime::now_utc);
    let sums: Vec<CashSum> = repo::cash_between(tx, facility, s.user_id, s.opened_at, until)
        .await?
        .into_iter()
        .map(|c| CashSum {
            source: c.source,
            method: PaymentMethod::parse(&c.method).unwrap_or(PaymentMethod::Cash),
            count: c.count,
            amount: c.amount,
        })
        .collect();
    let cash: Decimal = sums
        .iter()
        .filter(|c| c.method == PaymentMethod::Cash)
        .map(|c| c.amount)
        .sum();
    Ok(CashierShift {
        id: s.id,
        user_name: s.user_name,
        opened_at: s.opened_at,
        opening_cash: s.opening_cash,
        closed_at: s.closed_at,
        expected_cash: s.expected_cash.unwrap_or(s.opening_cash + cash),
        counted_cash: s.counted_cash,
        note: s.note,
        sums,
    })
}

pub async fn current_shift(
    app: &App,
    p: &Principal,
    facility: Uuid,
) -> AppResult<CurrentCashierShift> {
    p.require(FacilityId(facility), codes::INVOICE_MANAGE)?;
    let mut tx = app.facility_tx(facility).await?;
    let shift = match repo::current_shift(&mut tx, facility, p.user_id.0).await? {
        Some(s) => Some(shift_dto(&mut tx, facility, s).await?),
        None => None,
    };
    Ok(CurrentCashierShift { shift })
}

/// Starts the user's shift with the cash in the drawer.
pub async fn open_shift(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    input: &OpenShiftInput,
) -> AppResult<CurrentCashierShift> {
    p.require(FacilityId(facility), codes::INVOICE_MANAGE)?;
    if input.opening_cash.is_sign_negative() || input.opening_cash.round_dp(2) != input.opening_cash
    {
        return Err(AppError::invalid("opening_cash", "billing.amount_invalid"));
    }
    let mut tx = app.facility_tx(facility).await?;
    if repo::current_shift(&mut tx, facility, p.user_id.0)
        .await?
        .is_some()
    {
        return Err(AppError::Conflict("billing.shift_open"));
    }
    let id = Uuid::now_v7();
    repo::open_shift(&mut tx, id, facility, p.user_id.0, input.opening_cash).await?;
    let r = audit_for(meta, p, facility, "billing.shift.open", "shift", id);
    audit::append(&mut tx, &r).await?;
    tx.commit().await?;
    current_shift(app, p, facility).await
}

/// Ends the user's shift with the cash that was counted.
pub async fn close_shift(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    input: &CloseShiftInput,
) -> AppResult<CashierShift> {
    p.require(FacilityId(facility), codes::INVOICE_MANAGE)?;
    if input.counted_cash.is_sign_negative() || input.counted_cash.round_dp(2) != input.counted_cash
    {
        return Err(AppError::invalid("counted_cash", "billing.amount_invalid"));
    }
    let note = validate::optional("note", input.note.as_deref(), 500)?;
    let mut tx = app.facility_tx(facility).await?;
    let mut row = repo::current_shift(&mut tx, facility, p.user_id.0)
        .await?
        .ok_or(AppError::Conflict("billing.shift_not_open"))?;
    let now = OffsetDateTime::now_utc();
    row.closed_at = Some(now);
    let mut out = shift_dto(&mut tx, facility, row).await?;
    repo::close_shift(
        &mut tx,
        facility,
        out.id,
        now,
        out.expected_cash,
        input.counted_cash,
        note.as_deref(),
    )
    .await?;
    let mut r = audit_for(meta, p, facility, "billing.shift.close", "shift", out.id);
    r.details = json!({ "expected": out.expected_cash.to_string(),
                        "counted": input.counted_cash.to_string() });
    audit::append(&mut tx, &r).await?;
    tx.commit().await?;
    out.counted_cash = Some(input.counted_cash);
    out.note = note;
    Ok(out)
}

/// Shifts of a period: everyone's for who may void invoices or read the
/// financial reports, otherwise one's own.
pub async fn shifts(
    app: &App,
    p: &Principal,
    facility: Uuid,
    q: &CashPeriodQuery,
) -> AppResult<Vec<CashierShift>> {
    let f = FacilityId(facility);
    p.require(f, codes::INVOICE_READ)?;
    let everyone = p.can(f, codes::INVOICE_VOID) || p.can(f, codes::FINANCE_REPORT);
    let mut tx = app.facility_tx(facility).await?;
    let (from, to) =
        lookup::period(&mut tx, facility, q.from, q.to, "billing.period_invalid").await?;
    let rows = repo::shifts(
        &mut tx,
        facility,
        (!everyone).then_some(p.user_id.0),
        from,
        to,
    )
    .await?;
    let mut out = Vec::with_capacity(rows.len());
    for s in rows {
        out.push(shift_dto(&mut tx, facility, s).await?);
    }
    Ok(out)
}
