// SPDX-License-Identifier: AGPL-3.0-or-later
//! Medical service fees. When an invoice is paid, each line with a tariff
//! is shared the way the tariff says: between the facility, the people who
//! did the work, supplies, management and partners. Fees are paid out per
//! person and period.
//!
//! Discounts are the facility's: shares follow what the services cost.

use super::cashier::number;
use super::payable::{money_day, money_through, pay_reference};
use super::{audit_for, lookup, validate};
use crate::dto::{
    Fee, FeeAssignInput, FeeEarned, FeePayment, FeePaymentDetail, FeePaymentInput, FeePaymentVoid,
    FeeQuery, PeriodQuery,
};
use crate::state::Tx;
use crate::usecase::finance::{Record, record, undo};
use crate::{App, AppError, AppResult, RequestMeta};
use rosela_auth::authz::Principal;
use rosela_db::repo::billing::{self, InvoiceRow, LineRow};
use rosela_db::repo::fee::{self as repo, FeeFilter, FeePaymentRow, FeeRow, NewFee, NewFeePayment};
use rosela_db::repo::{audit, core};
use rosela_domain::fee::{FeePart, share_out};
use rosela_domain::finance::{
    FEE_EXPENSE, FEE_PARTNER, FEE_PAYABLE, FEE_TAX, JournalSource, PayMethod,
};
use rosela_domain::ids::FacilityId;
use rosela_domain::permission::codes;
use rosela_domain::visit::Payer;
use rust_decimal::Decimal;
use serde_json::json;
use uuid::Uuid;

/// The most shares a list shows.
const LIST_LIMIT: i64 = 2000;

fn can_read(p: &Principal, facility: Uuid) -> AppResult<()> {
    let f = FacilityId(facility);
    if p.can(f, codes::FEE_MANAGE) {
        return Ok(());
    }
    p.require(f, codes::FEE_READ)?;
    Ok(())
}

// ----- when an invoice is paid or voided ------------------------------------------------------

fn performer(l: &LineRow, part: FeePart) -> Option<Uuid> {
    match part {
        FeePart::Doctor => l.doctor_id,
        FeePart::Nurse => l.nurse_id,
        FeePart::Anaesthetist => l.anaesthetist_id,
        FeePart::Referral => l.referrer_id,
        _ => None,
    }
}

/// Shares out the lines of an invoice that was just paid.
pub(crate) async fn accrue(tx: &mut Tx, facility: Uuid, inv: &InvoiceRow) -> AppResult<()> {
    let lines = billing::lines_of(tx, facility, inv.id).await?;
    let ids: Vec<Uuid> = lines.iter().filter_map(|l| l.tariff_id).collect();
    if ids.is_empty() {
        return Ok(());
    }
    let tariffs = core::list_tariffs(tx, facility).await?;
    let shares = core::tariff_shares(tx, facility, Some(&ids)).await?;
    let mut fees = Vec::new();
    let (mut people, mut partners) = (Decimal::ZERO, Decimal::ZERO);
    for l in &lines {
        let Some(t) = l
            .tariff_id
            .and_then(|id| tariffs.iter().find(|t| t.id == id))
        else {
            continue;
        };
        let of_tariff: Vec<(FeePart, Decimal)> = shares
            .iter()
            .filter(|s| s.tariff_id == t.id)
            .filter_map(|s| Some((FeePart::parse(&s.part)?, s.amount)))
            .collect();
        let base = (t.amount * l.quantity).round_dp(2);
        for (part, amount) in share_out(l.amount, base, l.quantity, &of_tariff) {
            if part.personal() {
                people += amount;
            } else if part == FeePart::Partner {
                partners += amount;
            }
            fees.push(NewFee {
                id: Uuid::now_v7(),
                line_id: l.id,
                part: part.as_str(),
                employee_id: performer(l, part),
                amount,
            });
        }
    }
    let day = core::facility_today(tx, facility).await?.0;
    repo::insert(tx, facility, inv.id, day, &fees).await?;
    record(
        tx,
        facility,
        Record {
            source: JournalSource::Fee,
            source_id: inv.id,
            date: day,
            description: &format!("Jasa medis tagihan {}", inv.number),
            lines: vec![
                (FEE_EXPENSE.into(), people + partners),
                (FEE_PAYABLE.into(), -people),
                (FEE_PARTNER.into(), -partners),
            ],
            by: None,
        },
    )
    .await
}

/// Takes back the shares of an invoice that was voided.
pub(crate) async fn take_back(
    tx: &mut Tx,
    facility: Uuid,
    by: Uuid,
    inv: &InvoiceRow,
) -> AppResult<()> {
    let day = core::facility_today(tx, facility).await?.0;
    repo::void_of_invoice(tx, facility, inv.id, day).await?;
    undo(
        tx,
        facility,
        JournalSource::Fee,
        JournalSource::FeeVoid,
        inv.id,
        &format!("Pembatalan jasa medis tagihan {}", inv.number),
        by,
    )
    .await
}

// ----- what was earned ------------------------------------------------------------------------

fn fee_dto(r: FeeRow) -> Fee {
    Fee {
        id: r.id,
        fee_date: r.fee_date,
        part: FeePart::parse(&r.part).unwrap_or(FeePart::Doctor),
        employee_id: r.employee_id,
        employee_name: r.employee_name,
        amount: r.amount,
        payment_number: r.payment_number,
        invoice_number: r.invoice_number,
        description: r.description,
        quantity: r.quantity,
        line_amount: r.line_amount,
        unit_name: r.unit_name,
        mrn: r.mrn,
        patient_name: r.patient_name,
        payer: Payer::parse(&r.payer).unwrap_or(Payer::SelfPay),
    }
}

pub async fn list(app: &App, p: &Principal, facility: Uuid, q: &FeeQuery) -> AppResult<Vec<Fee>> {
    can_read(p, facility)?;
    let mut tx = app.facility_tx(facility).await?;
    let (from, to) =
        lookup::period(&mut tx, facility, q.from, q.to, "stats.range_reversed").await?;
    let filter = FeeFilter {
        from: Some(from),
        to: Some(to),
        part: q.part.map(FeePart::as_str),
        employee_id: q.employee_id,
        nameless: q.nameless,
        unpaid: q.unpaid,
        ..FeeFilter::default()
    };
    Ok(repo::list(&mut tx, facility, &filter, LIST_LIMIT)
        .await?
        .into_iter()
        .map(fee_dto)
        .collect())
}

pub async fn earned(
    app: &App,
    p: &Principal,
    facility: Uuid,
    q: &PeriodQuery,
) -> AppResult<Vec<FeeEarned>> {
    can_read(p, facility)?;
    let mut tx = app.facility_tx(facility).await?;
    let (from, to) =
        lookup::period(&mut tx, facility, q.from, q.to, "stats.range_reversed").await?;
    Ok(repo::earned(&mut tx, facility, from, to)
        .await?
        .into_iter()
        .map(|r| FeeEarned {
            employee_id: r.employee_id,
            employee_name: r.employee_name,
            doctor: r.doctor,
            nurse: r.nurse,
            anaesthetist: r.anaesthetist,
            referral: r.referral,
            total: r.total,
            unpaid: r.unpaid,
        })
        .collect())
}

/// Names who earned a share that was not paid out yet.
pub async fn assign(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
    input: &FeeAssignInput,
) -> AppResult<Fee> {
    p.require(FacilityId(facility), codes::FEE_MANAGE)?;
    let mut tx = app.facility_tx(facility).await?;
    active_employee(&mut tx, facility, input.employee_id).await?;
    if !repo::assign(&mut tx, facility, id, input.employee_id).await? {
        return Err(AppError::NotFound("finance.fee_not_found"));
    }
    let mut r = audit_for(meta, p, facility, "finance.fee.assign", "fee", id);
    r.details = json!({ "employee_id": input.employee_id });
    audit::append(&mut tx, &r).await?;
    let filter = FeeFilter {
        employee_id: Some(input.employee_id),
        unpaid: true,
        ..FeeFilter::default()
    };
    let out = repo::list(&mut tx, facility, &filter, i64::MAX)
        .await?
        .into_iter()
        .find(|f| f.id == id)
        .map(fee_dto)
        .ok_or(AppError::NotFound("finance.fee_not_found"))?;
    tx.commit().await?;
    Ok(out)
}

async fn active_employee(tx: &mut Tx, facility: Uuid, id: Uuid) -> AppResult<String> {
    core::get_employee(tx, facility, id)
        .await?
        .filter(|e| e.is_active)
        .map(|e| e.full_name)
        .ok_or(AppError::invalid("employee_id", "core.employee_not_found"))
}

// ----- payments -------------------------------------------------------------------------------

fn payment_dto(r: FeePaymentRow) -> FeePayment {
    FeePayment {
        id: r.id,
        number: r.number,
        employee_id: r.employee_id,
        employee_name: r.employee_name,
        period_from: r.period_from,
        period_to: r.period_to,
        paid_on: r.paid_on,
        net: r.gross - r.tax,
        gross: r.gross,
        tax: r.tax,
        method: PayMethod::parse(&r.method).unwrap_or(PayMethod::Transfer),
        account_name: r.account_name,
        reference: r.reference,
        note: r.note,
        paid_by_name: r.paid_by_name,
        created_at: r.created_at,
        voided_at: r.voided_at,
        void_reason: r.void_reason,
    }
}

pub async fn payments(
    app: &App,
    p: &Principal,
    facility: Uuid,
    q: &PeriodQuery,
) -> AppResult<Vec<FeePayment>> {
    can_read(p, facility)?;
    let mut tx = app.facility_tx(facility).await?;
    let days = lookup::period(&mut tx, facility, q.from, q.to, "stats.range_reversed").await?;
    Ok(repo::payments(&mut tx, facility, None, Some(days))
        .await?
        .into_iter()
        .map(payment_dto)
        .collect())
}

async fn detail(tx: &mut Tx, facility: Uuid, id: Uuid) -> AppResult<FeePaymentDetail> {
    let payment = repo::payments(tx, facility, Some(id), None)
        .await?
        .pop()
        .map(payment_dto)
        .ok_or(AppError::NotFound("finance.fee_payment_not_found"))?;
    let filter = FeeFilter {
        payment_id: Some(id),
        ..FeeFilter::default()
    };
    let fees = repo::list(tx, facility, &filter, i64::MAX)
        .await?
        .into_iter()
        .map(fee_dto)
        .collect();
    Ok(FeePaymentDetail { payment, fees })
}

pub async fn payment(
    app: &App,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
) -> AppResult<FeePaymentDetail> {
    can_read(p, facility)?;
    let mut tx = app.facility_tx(facility).await?;
    detail(&mut tx, facility, id).await
}

/// Pays everything a person earned in a period that was not paid yet. If
/// the total is no longer what was shown, nothing is paid.
pub async fn pay(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    input: &FeePaymentInput,
) -> AppResult<FeePaymentDetail> {
    p.require(FacilityId(facility), codes::FEE_MANAGE)?;
    if input.period_from > input.period_to {
        return Err(AppError::invalid("period_from", "stats.range_reversed"));
    }
    let tax = input.tax.unwrap_or_default();
    if tax.is_sign_negative() || tax.round_dp(2) != tax {
        return Err(AppError::invalid("tax", "billing.amount_invalid"));
    }
    let reference = pay_reference(input.method, input.reference.as_deref())?;
    let note = validate::optional("note", input.note.as_deref(), 300)?;
    let mut tx = app.facility_tx(facility).await?;
    let name = core::get_employee(&mut tx, facility, input.employee_id)
        .await?
        .map(|e| e.full_name)
        .ok_or(AppError::invalid("employee_id", "core.employee_not_found"))?;
    let paid_on = money_day(&mut tx, facility, "paid_on", input.paid_on).await?;
    let from = money_through(&mut tx, facility, input.method, input.account_id).await?;
    let period = (input.period_from, input.period_to);
    let (ids, gross) =
        repo::lock_unpaid(&mut tx, facility, input.employee_id, period.0, period.1).await?;
    if gross != input.expected_gross {
        return Err(AppError::Conflict("finance.fees_changed"));
    }
    if gross <= Decimal::ZERO {
        return Err(AppError::Conflict("finance.no_fees_to_pay"));
    }
    if tax >= gross {
        return Err(AppError::invalid("tax", "finance.tax_above_fees"));
    }
    let id = Uuid::now_v7();
    let no = number(&mut tx, facility, "JM").await?;
    repo::insert_payment(
        &mut tx,
        &NewFeePayment {
            id,
            facility_id: facility,
            number: &no,
            employee_id: input.employee_id,
            period,
            paid_on,
            gross,
            tax,
            method: input.method.as_str(),
            account_id: input.account_id,
            reference: reference.as_deref(),
            note: note.as_deref(),
            paid_by: p.user_id.0,
        },
    )
    .await?;
    repo::mark_paid(&mut tx, facility, &ids, id).await?;
    record(
        &mut tx,
        facility,
        Record {
            source: JournalSource::FeePayment,
            source_id: id,
            date: paid_on,
            description: &format!("Pembayaran jasa medis {no} ({name})"),
            lines: vec![
                (FEE_PAYABLE.into(), gross),
                (from, tax - gross),
                (FEE_TAX.into(), -tax),
            ],
            by: Some(p.user_id.0),
        },
    )
    .await?;
    let mut r = audit_for(meta, p, facility, "finance.fee.pay", "fee_payment", id);
    r.details = json!({
        "number": no,
        "employee_id": input.employee_id,
        "gross": gross.to_string(),
        "tax": tax.to_string(),
    });
    audit::append(&mut tx, &r).await?;
    let out = detail(&mut tx, facility, id).await?;
    tx.commit().await?;
    Ok(out)
}

/// Cancels a payment made by mistake; its shares can be paid again.
pub async fn void(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
    input: &FeePaymentVoid,
) -> AppResult<FeePayment> {
    p.require(FacilityId(facility), codes::FEE_MANAGE)?;
    let reason = validate::required("reason", &input.reason, 300)?;
    let mut tx = app.facility_tx(facility).await?;
    let before = detail(&mut tx, facility, id).await?.payment;
    if !repo::void_payment(&mut tx, facility, id, p.user_id.0, &reason).await? {
        return Err(AppError::Conflict("finance.fee_payment_voided"));
    }
    undo(
        &mut tx,
        facility,
        JournalSource::FeePayment,
        JournalSource::FeePaymentVoid,
        id,
        &format!(
            "Pembatalan pembayaran jasa medis {} ({})",
            before.number, before.employee_name
        ),
        p.user_id.0,
    )
    .await?;
    let mut r = audit_for(meta, p, facility, "finance.fee.void", "fee_payment", id);
    r.reason = Some(reason);
    audit::append(&mut tx, &r).await?;
    let out = detail(&mut tx, facility, id).await?.payment;
    tx.commit().await?;
    Ok(out)
}
