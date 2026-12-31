// SPDX-License-Identifier: AGPL-3.0-or-later
//! Payments to suppliers and creditors through the bank, over SNAP BI.
//!
//! One person asks for a transfer and another approves it. Only the approval
//! reaches the bank, once: the transfer is written down as being sent before
//! the request leaves, and whatever goes wrong after that is settled by
//! asking the bank, never by sending again. The debts count as paid when the
//! bank says so. Until then nothing else can pay or change them.

use super::cashier::number;
use super::payable::{Settlement, settle_debts};
use super::payments::{connect, to_rupiah};
use super::{audit, audit_for, validate};
use crate::dto::{
    BankTransfer, BankTransferDecision, BankTransferInput, BankTransferLine, BankTransferQuery,
    PayeeAccount, PayeeAccountInput,
};
use crate::state::Tx;
use crate::usecase::finance::cash_account;
use crate::{App, AppError, AppResult, RequestMeta};
use rosela_auth::authz::Principal;
use rosela_db::repo::bank_transfer::{
    self as repo, BankTransferLineRow, BankTransferRow, NewBankTransfer, NewPayeeAccount,
    PayeeAccountRow,
};
use rosela_db::repo::payable::{PayableFilter, lock_payables, payables};
use rosela_db::repo::{audit as audits, core};
use rosela_domain::finance::{
    AccountHolderKind, BankTransferPurpose, BankTransferService, BankTransferStatus, LodgingStatus,
    PayMethod, PayableStatus,
};
use rosela_domain::ids::FacilityId;
use rosela_domain::permission::codes;
use rosela_payments_snap::{Error as BankError, Transfer, TransferService, TransferState};
use rust_decimal::Decimal;
use serde_json::json;
use std::collections::HashSet;
use time::{Duration, OffsetDateTime};
use uuid::Uuid;

/// How long the bank may know nothing of a transfer before it counts as not
/// sent.
const GRACE: Duration = Duration::minutes(15);
const MAX_LINES: usize = 200;

fn can_read(p: &Principal, facility: Uuid) -> AppResult<()> {
    let f = FacilityId(facility);
    if p.can(f, codes::PAYABLE_MANAGE) || p.can(f, codes::TRANSFER_APPROVE) {
        return Ok(());
    }
    p.require(f, codes::PAYABLE_READ)?;
    Ok(())
}

fn new_reference() -> String {
    let n = Uuid::new_v4().as_u128().to_string();
    n.chars().take(20).collect()
}

// ----- where they are paid ---------------------------------------------------------------

fn account_dto(r: PayeeAccountRow) -> PayeeAccount {
    PayeeAccount {
        id: r.id,
        supplier_id: r.supplier_id,
        creditor_id: r.creditor_id,
        payee_name: r.payee_name,
        bank_code: r.bank_code,
        bank_name: r.bank_name,
        account_no: r.account_no,
        same_bank: r.same_bank,
        holder_name: r.holder_name,
        holder_kind: AccountHolderKind::parse(&r.holder_kind)
            .unwrap_or(AccountHolderKind::Business),
        checked_name: r.checked_name,
        checked_at: r.checked_at,
        updated_at: r.updated_at,
        updated_by_name: r.updated_by_name,
    }
}

pub async fn accounts(app: &App, p: &Principal, facility: Uuid) -> AppResult<Vec<PayeeAccount>> {
    can_read(p, facility)?;
    let mut tx = app.facility_tx(facility).await?;
    let rows = repo::accounts(&mut tx, facility, None, None).await?;
    Ok(rows.into_iter().map(account_dto).collect())
}

async fn account_of(
    tx: &mut Tx,
    facility: Uuid,
    supplier: Option<Uuid>,
    creditor: Option<Uuid>,
) -> AppResult<PayeeAccountRow> {
    repo::accounts(tx, facility, supplier, creditor)
        .await?
        .into_iter()
        .next()
        .ok_or(AppError::Conflict("finance.payee_account_missing"))
}

pub async fn save_account(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    input: &PayeeAccountInput,
) -> AppResult<PayeeAccount> {
    p.require(FacilityId(facility), codes::PAYABLE_MANAGE)?;
    if input.supplier_id.is_some() == input.creditor_id.is_some() {
        return Err(AppError::invalid("supplier_id", "finance.one_creditor"));
    }
    let bank_code = validate::required("bank_code", &input.bank_code, 11)?.to_ascii_uppercase();
    if bank_code.len() < 3 || !bank_code.bytes().all(|b| b.is_ascii_alphanumeric()) {
        return Err(AppError::invalid("bank_code", "finance.bank_code_invalid"));
    }
    let account_no: String = input
        .account_no
        .chars()
        .filter(|c| !matches!(c, ' ' | '-' | '.'))
        .collect();
    if !(5..=34).contains(&account_no.len()) || !account_no.bytes().all(|b| b.is_ascii_digit()) {
        return Err(AppError::invalid(
            "account_no",
            "finance.account_no_invalid",
        ));
    }
    let bank_name = validate::required("bank_name", &input.bank_name, 80)?;
    let holder_name = validate::required("holder_name", &input.holder_name, 100)?;
    let mut tx = app.facility_tx(facility).await?;
    if !repo::payee_exists(&mut tx, facility, input.supplier_id, input.creditor_id).await? {
        return Err(AppError::NotFound("finance.creditor_not_found"));
    }
    let before = repo::accounts(&mut tx, facility, input.supplier_id, input.creditor_id)
        .await?
        .into_iter()
        .next();
    repo::save_account(
        &mut tx,
        &NewPayeeAccount {
            facility_id: facility,
            supplier_id: input.supplier_id,
            creditor_id: input.creditor_id,
            bank_code: &bank_code,
            bank_name: &bank_name,
            account_no: &account_no,
            same_bank: input.same_bank,
            holder_name: &holder_name,
            holder_kind: input.holder_kind.as_str(),
            by: p.user_id.0,
        },
    )
    .await?;
    let out = account_of(&mut tx, facility, input.supplier_id, input.creditor_id).await?;
    let mut r = audit_for(
        meta,
        p,
        facility,
        "finance.payee_account.save",
        "payee_account",
        out.id,
    );
    r.details = json!({
        "payee": out.payee_name,
        "from": before.map(|b| format!("{} {}", b.bank_code, b.account_no)),
        "to": format!("{bank_code} {account_no}"),
    });
    audits::append(&mut tx, &r).await?;
    tx.commit().await?;
    Ok(account_dto(out))
}

fn bank_says(e: &BankError) -> AppError {
    AppError::Refused {
        code: "payments.bank_refused",
        message: e.to_string(),
    }
}

/// Asks the bank whose account it is.
pub async fn check_account(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
) -> AppResult<PayeeAccount> {
    p.require(FacilityId(facility), codes::PAYABLE_MANAGE)?;
    let find = async |tx: &mut Tx| -> AppResult<PayeeAccountRow> {
        repo::accounts(tx, facility, None, None)
            .await?
            .into_iter()
            .find(|a| a.id == id)
            .ok_or(AppError::NotFound("finance.payee_account_not_found"))
    };
    let mut tx = app.facility_tx(facility).await?;
    let a = find(&mut tx).await?;
    drop(tx);
    let gw = connect(app, facility).await?;
    if !gw.transfer_enabled {
        return Err(AppError::Conflict("finance.transfer_off"));
    }
    let name = gw
        .client
        .account_holder(a.same_bank, &a.bank_code, &a.account_no, &new_reference())
        .await
        .map_err(|e| bank_says(&e))?;
    let name: String = name.chars().take(100).collect();
    let mut tx = app.facility_tx(facility).await?;
    repo::account_checked(&mut tx, facility, id, &a.account_no, &name).await?;
    let mut r = audit_for(
        meta,
        p,
        facility,
        "finance.payee_account.check",
        "payee_account",
        id,
    );
    r.details = json!({ "holder": name });
    audits::append(&mut tx, &r).await?;
    let out = find(&mut tx).await?;
    tx.commit().await?;
    Ok(account_dto(out))
}

// ----- transfers -------------------------------------------------------------------------

fn dto(r: BankTransferRow, lines: &[BankTransferLineRow]) -> BankTransfer {
    BankTransfer {
        lines: lines
            .iter()
            .filter(|l| l.transfer_id == r.id)
            .map(|l| BankTransferLine {
                payable_id: l.payable_id,
                number: l.number.clone(),
                invoice_no: l.invoice_no.clone(),
                amount: l.amount,
            })
            .collect(),
        id: r.id,
        number: r.number,
        payee_name: r.payee_name,
        bank_code: r.bank_code,
        bank_name: r.bank_name,
        account_no: r.account_no,
        holder_name: r.holder_name,
        checked_name: r.checked_name,
        account_changed_at: r.account_changed_at,
        account_changed_by_name: r.account_changed_by_name,
        service: BankTransferService::parse(&r.service).unwrap_or(BankTransferService::Online),
        purpose: r.purpose.as_deref().and_then(BankTransferPurpose::parse),
        amount: r.amount,
        remark: r.remark,
        status: BankTransferStatus::parse(&r.status).unwrap_or(BankTransferStatus::Requested),
        reference: r.reference,
        bank_reference: r.bank_reference,
        error: r.error,
        requested_by: r.requested_by,
        requested_by_name: r.requested_by_name,
        requested_at: r.requested_at,
        decided_by_name: r.decided_by_name,
        decided_at: r.decided_at,
        decision_note: r.decision_note,
        finished_at: r.finished_at,
    }
}

async fn row(tx: &mut Tx, facility: Uuid, id: Uuid) -> AppResult<BankTransferRow> {
    repo::transfers(tx, facility, Some(id), None)
        .await?
        .into_iter()
        .next()
        .ok_or(AppError::NotFound("finance.transfer_not_found"))
}

async fn one(app: &App, facility: Uuid, id: Uuid) -> AppResult<BankTransfer> {
    let mut tx = app.facility_tx(facility).await?;
    let r = row(&mut tx, facility, id).await?;
    let lines = repo::lines(&mut tx, facility, &[id]).await?;
    Ok(dto(r, &lines))
}

pub async fn list(
    app: &App,
    p: &Principal,
    facility: Uuid,
    q: &BankTransferQuery,
) -> AppResult<Vec<BankTransfer>> {
    can_read(p, facility)?;
    let mut tx = app.facility_tx(facility).await?;
    let rows = repo::transfers(
        &mut tx,
        facility,
        None,
        q.status.map(BankTransferStatus::as_str),
    )
    .await?;
    let ids: Vec<Uuid> = rows.iter().map(|r| r.id).collect();
    let lines = repo::lines(&mut tx, facility, &ids).await?;
    Ok(rows.into_iter().map(|r| dto(r, &lines)).collect())
}

/// The bank passes on letters, digits and a few signs only.
fn plain(text: &str, max: usize) -> String {
    text.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || " .,-/".contains(c) {
                c
            } else {
                ' '
            }
        })
        .take(max)
        .collect::<String>()
        .trim()
        .to_owned()
}

/// Asks for debts to be paid through the bank. Nothing is sent yet.
pub async fn request(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    input: &BankTransferInput,
) -> AppResult<BankTransfer> {
    p.require(FacilityId(facility), codes::PAYABLE_MANAGE)?;
    let ids: Vec<Uuid> = input.lines.iter().map(|l| l.payable_id).collect();
    let distinct: HashSet<Uuid> = ids.iter().copied().collect();
    if ids.is_empty() || ids.len() > MAX_LINES || distinct.len() != ids.len() {
        return Err(AppError::invalid("lines", "finance.payment_lines_invalid"));
    }
    let gw = connect(app, facility).await?;
    if !gw.transfer_enabled {
        return Err(AppError::Conflict("finance.transfer_off"));
    }
    let remark = validate::optional("remark", input.remark.as_deref(), 40)?;
    let mut tx = app.facility_tx(facility).await?;
    if let Some(a) = input.account_id {
        cash_account(&mut tx, facility, a).await?;
    }
    lock_payables(&mut tx, facility, &ids).await?;
    let filter = PayableFilter {
        ids: Some(&ids),
        ..PayableFilter::default()
    };
    let rows = payables(&mut tx, facility, &filter).await?;
    if rows.len() != ids.len() {
        return Err(AppError::NotFound("finance.payable_not_found"));
    }
    let to = (rows[0].supplier_id, rows[0].creditor_id);
    if rows.iter().any(|r| (r.supplier_id, r.creditor_id) != to) {
        return Err(AppError::invalid("lines", "finance.one_creditor"));
    }
    if repo::on_the_way(&mut tx, facility, &ids).await? > Decimal::ZERO {
        return Err(AppError::Conflict("finance.transfer_pending"));
    }
    let mut lines = Vec::with_capacity(ids.len());
    for r in &rows {
        if r.status != PayableStatus::Open.as_str() {
            return Err(AppError::Conflict("finance.payable_closed"));
        }
        if r.lodging_status.as_deref() == Some(LodgingStatus::Lodged.as_str()) {
            return Err(AppError::Conflict("finance.invoice_not_validated"));
        }
        let amount = input
            .lines
            .iter()
            .find(|l| l.payable_id == r.id)
            .map_or(Decimal::ZERO, |l| l.amount);
        if amount <= Decimal::ZERO || amount.round_dp(2) != amount {
            return Err(AppError::invalid("amount", "billing.amount_invalid"));
        }
        if amount > r.amount - r.settled {
            return Err(AppError::invalid("amount", "billing.more_than_owed"));
        }
        lines.push((r.id, amount));
    }
    let account = account_of(&mut tx, facility, to.0, to.1).await?;
    if account.same_bank != (input.service == BankTransferService::Internal) {
        return Err(AppError::invalid("service", "finance.transfer_service"));
    }
    let id = Uuid::now_v7();
    let no = number(&mut tx, facility, "TF").await?;
    let remark = plain(remark.as_deref().unwrap_or(&format!("Pembayaran {no}")), 40);
    let total: Decimal = lines.iter().map(|l| l.1).sum();
    to_rupiah(total)?;
    repo::insert(
        &mut tx,
        &NewBankTransfer {
            id,
            facility_id: facility,
            number: &no,
            account: &account,
            service: input.service.as_str(),
            purpose: input.purpose.map(BankTransferPurpose::as_str),
            amount: total,
            remark: &remark,
            account_id: input.account_id,
            reference: &new_reference(),
            by: p.user_id.0,
        },
        &lines,
    )
    .await?;
    let mut r = audit_for(
        meta,
        p,
        facility,
        "finance.transfer.request",
        "bank_transfer",
        id,
    );
    r.details = json!({ "number": no, "amount": total.to_string(), "payee": account.payee_name,
                        "account": format!("{} {}", account.bank_code, account.account_no) });
    audits::append(&mut tx, &r).await?;
    tx.commit().await?;
    one(app, facility, id).await
}

/// Approves a transfer, which sends the money at once, or turns it down.
/// Whoever asked for it may take it back but not approve it.
pub async fn decide(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
    input: &BankTransferDecision,
) -> AppResult<BankTransfer> {
    let f = FacilityId(facility);
    if input.approve || !p.can(f, codes::PAYABLE_MANAGE) {
        p.require(f, codes::TRANSFER_APPROVE)?;
    }
    let note = validate::optional("note", input.note.as_deref(), 300)?;
    if !input.approve && note.is_none() {
        return Err(AppError::invalid("note", "common.required"));
    }
    let gw = if input.approve {
        let gw = connect(app, facility).await?;
        if !gw.transfer_enabled {
            return Err(AppError::Conflict("finance.transfer_off"));
        }
        Some(gw)
    } else {
        None
    };
    let mut tx = app.facility_tx(facility).await?;
    let status = repo::lock(&mut tx, facility, id)
        .await?
        .ok_or(AppError::NotFound("finance.transfer_not_found"))?;
    if status != BankTransferStatus::Requested.as_str() {
        return Err(AppError::Conflict("finance.transfer_decided"));
    }
    let r = row(&mut tx, facility, id).await?;
    let own = r.requested_by == p.user_id.0;
    if input.approve && own {
        return Err(AppError::Conflict("finance.transfer_own"));
    }
    if !input.approve && !own {
        p.require(f, codes::TRANSFER_APPROVE)?;
    }
    let (to, action) = if input.approve {
        (BankTransferStatus::Sending, "finance.transfer.approve")
    } else {
        (BankTransferStatus::Rejected, "finance.transfer.reject")
    };
    repo::decide(
        &mut tx,
        facility,
        id,
        to.as_str(),
        note.as_deref(),
        p.user_id.0,
    )
    .await?;
    let mut a = audit_for(meta, p, facility, action, "bank_transfer", id);
    a.reason = note;
    a.details = json!({ "number": r.number, "amount": r.amount.to_string() });
    audits::append(&mut tx, &a).await?;
    tx.commit().await?;
    if let Some(gw) = gw {
        let service = service_of(&r.service);
        let sent = gw
            .client
            .transfer(&Transfer {
                service,
                reference: &r.reference,
                amount: to_rupiah(r.amount)?,
                bank_code: &r.bank_code,
                bank_name: &r.bank_name,
                account_no: &r.account_no,
                holder_name: &r.holder_name,
                holder_is_business: r.holder_kind == AccountHolderKind::Business.as_str(),
                remark: &r.remark,
                purpose_code: r
                    .purpose
                    .as_deref()
                    .and_then(BankTransferPurpose::parse)
                    .filter(|_| service == TransferService::Online)
                    .map(BankTransferPurpose::code),
                at: OffsetDateTime::now_utc(),
            })
            .await;
        let known = match sent {
            Ok(state) => state,
            // The bank turned it down, so no money moved.
            Err(
                e @ (BankError::Refused { .. } | BankError::Unauthorized | BankError::Config(_)),
            ) => TransferState::Failed {
                message: e.to_string(),
            },
            // It may have gone. Only the bank can tell.
            Err(e) => {
                tracing::warn!(error = ?e, %facility, transfer = %id, "bank transfer unanswered");
                let mut tx = app.facility_tx(facility).await?;
                repo::note(&mut tx, facility, id, None, Some(&e.to_string())).await?;
                tx.commit().await?;
                return one(app, facility, id).await;
            }
        };
        settle(app, facility, id, known).await?;
    }
    one(app, facility, id).await
}

fn service_of(s: &str) -> TransferService {
    match BankTransferService::parse(s) {
        Some(BankTransferService::Internal) => TransferService::Internal,
        Some(BankTransferService::Clearing) => TransferService::Clearing,
        Some(BankTransferService::Rtgs) => TransferService::Rtgs,
        Some(BankTransferService::Online) | None => TransferService::Online,
    }
}

/// Writes down what the bank says of a transfer under way. The debts are
/// paid in the same transaction as the transfer is closed.
async fn settle(app: &App, facility: Uuid, id: Uuid, known: TransferState) -> AppResult<()> {
    let mut tx = app.facility_tx(facility).await?;
    let status = repo::lock(&mut tx, facility, id).await?;
    if status.as_deref() != Some(BankTransferStatus::Sending.as_str()) {
        return Ok(());
    }
    let r = row(&mut tx, facility, id).await?;
    let (Some(by), Some(sent_at)) = (r.decided_by, r.decided_at) else {
        return Ok(());
    };
    let failed = match known {
        TransferState::Done { bank_reference } => {
            let lines = repo::lines(&mut tx, facility, &[id]).await?;
            let reference = bank_reference.clone().unwrap_or(r.reference.clone());
            let paid_on = core::facility_today(&mut tx, facility).await?.0;
            settle_debts(
                &mut tx,
                facility,
                &Settlement {
                    method: PayMethod::Transfer,
                    account_id: r.account_id,
                    paid_on,
                    reference: Some(&reference),
                    note: Some(&r.number),
                    by,
                },
                &lines
                    .iter()
                    .map(|l| (l.payable_id, l.amount, Decimal::ZERO))
                    .collect::<Vec<_>>(),
            )
            .await?;
            repo::finish(
                &mut tx,
                facility,
                id,
                BankTransferStatus::Paid.as_str(),
                bank_reference.as_deref(),
                None,
            )
            .await?;
            None
        }
        TransferState::InProgress { bank_reference } => {
            repo::note(&mut tx, facility, id, bank_reference.as_deref(), None).await?;
            tx.commit().await?;
            return Ok(());
        }
        TransferState::Unknown if sent_at + GRACE > OffsetDateTime::now_utc() => {
            let text = "the bank does not know it yet";
            repo::note(&mut tx, facility, id, None, Some(text)).await?;
            tx.commit().await?;
            return Ok(());
        }
        TransferState::Unknown => Some("the bank never received it".to_owned()),
        TransferState::Failed { message } => Some(message),
    };
    if let Some(message) = &failed {
        let message: String = message.chars().take(300).collect();
        repo::finish(
            &mut tx,
            facility,
            id,
            BankTransferStatus::Failed.as_str(),
            None,
            Some(&message),
        )
        .await?;
    }
    let mut a = audit(
        &RequestMeta::default(),
        None,
        Some(facility),
        if failed.is_some() {
            "finance.transfer.fail"
        } else {
            "finance.transfer.paid"
        },
        "bank_transfer",
    );
    a.resource_id = Some(id.to_string());
    a.details = json!({ "number": r.number, "amount": r.amount.to_string(), "error": failed });
    audits::append(&mut tx, &a).await?;
    tx.commit().await?;
    Ok(())
}

async fn ask(app: &App, facility: Uuid, id: Uuid) -> AppResult<()> {
    let mut tx = app.facility_tx(facility).await?;
    let r = row(&mut tx, facility, id).await?;
    drop(tx);
    let Some(sent_at) = r
        .decided_at
        .filter(|_| r.status == BankTransferStatus::Sending.as_str())
    else {
        return Ok(());
    };
    let known = connect(app, facility)
        .await?
        .client
        .transfer_state(
            service_of(&r.service),
            &r.reference,
            r.bank_reference.as_deref(),
            to_rupiah(r.amount)?,
            sent_at,
        )
        .await
        .map_err(|e| bank_says(&e))?;
    settle(app, facility, id, known).await
}

/// Asks the bank what became of a transfer.
pub async fn check(app: &App, p: &Principal, facility: Uuid, id: Uuid) -> AppResult<BankTransfer> {
    can_read(p, facility)?;
    ask(app, facility, id).await?;
    one(app, facility, id).await
}

/// Asks about every transfer the bank has not answered for. The worker runs
/// this every hour. Returns how many were asked about.
pub async fn check_unsettled(app: &App) -> AppResult<usize> {
    let mut tx = app.system_tx().await?;
    let waiting = repo::unsettled(&mut tx, 200).await?;
    drop(tx);
    let mut asked = 0;
    for (facility, id) in waiting {
        match ask(app, facility, id).await {
            Ok(()) => asked += 1,
            Err(err) => {
                tracing::warn!(error = ?err, %facility, transfer = %id, "bank transfer not checked");
            }
        }
    }
    Ok(asked)
}
