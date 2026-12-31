// SPDX-License-Identifier: AGPL-3.0-or-later
//! Finance: the chart of accounts, posting rules, journals (made by Rosela
//! for paid and voided invoices, or by hand), closing the books, and the
//! trial balance, ledger, income statement and balance sheet.
//!
//! An invoice is journalised through the outbox once it is paid: the
//! payment method's account is debited with the total and the account of
//! each line kind is credited with its lines. A voided invoice gets the
//! reversal. When a posting rule is missing the invoice waits on a list
//! until the rules are set and the catch-up is run.

use super::{audit_for, lookup, validate};
use crate::dto::{
    Account, AccountInput, AccountLedgerQuery, BalanceRow, BalanceSheet, CashAccountBalance,
    CashFlow, CashFlowLine, CloseInput, FinanceStatus, IncomeStatement, Journal, JournalInput,
    JournalLine, Ledger, LedgerEntry, PendingPosting, PeriodQuery, PostingRule, PostingRulesInput,
    ReverseInput, TrialBalance,
};
use crate::state::Tx;
use crate::usecase::outbox::Outcome;
use crate::{App, AppError, AppResult, RequestMeta};
use rosela_auth::authz::Principal;
use rosela_db::repo::core;
use rosela_db::repo::finance::{
    self as repo, AccountRow, InvoiceFacts, JournalRow, NewJournal, NewLine, PendingEntryRow,
    SumRow,
};
use rosela_domain::billing::{LineKind, PaymentMethod};
use rosela_domain::finance::{
    AccountKind, BASIC_CHART, JournalSource, check_balanced, is_cash, journal_number, line_key,
    payment_key, rule_accounts, rule_keys,
};
use rosela_domain::ids::FacilityId;
use rosela_domain::permission::codes;
use rust_decimal::Decimal;
use serde_json::{Value, json};
use std::collections::HashMap;
use time::Date;
use uuid::Uuid;

pub const KIND: &str = "finance.post_invoice";

/// Queues the journal of an invoice that was just paid or voided.
pub(crate) async fn queue_invoice(
    tx: &mut Tx,
    facility: Uuid,
    invoice_id: Uuid,
    event: &str,
) -> AppResult<()> {
    crate::usecase::outbox::enqueue(
        tx,
        Some(facility),
        KIND,
        &json!({ "invoice_id": invoice_id, "event": event }),
    )
    .await?;
    Ok(())
}

fn account_dto(a: AccountRow) -> Account {
    Account {
        id: a.id,
        code: a.code,
        name: a.name,
        kind: AccountKind::parse(&a.kind).unwrap_or(AccountKind::Asset),
        is_active: a.is_active,
        is_cash: a.is_cash,
    }
}

/// Only an asset can hold cash.
fn check_cash(a: &AccountRow) -> AppResult<()> {
    if a.is_cash && a.kind != AccountKind::Asset.as_str() {
        return Err(AppError::invalid("is_cash", "finance.cash_not_asset"));
    }
    Ok(())
}

fn can_read(p: &Principal, facility: Uuid) -> AppResult<()> {
    if p.can(FacilityId(facility), codes::ACCOUNT_MANAGE) {
        return Ok(());
    }
    p.require(FacilityId(facility), codes::FINANCE_REPORT)?;
    Ok(())
}

// ----- accounts and rules -----------------------------------------------------------

pub async fn accounts(app: &App, p: &Principal, facility: Uuid) -> AppResult<Vec<Account>> {
    let others = [
        codes::JOURNAL_WRITE,
        codes::PAYABLE_MANAGE,
        codes::CASH_MANAGE,
    ];
    if !others.iter().any(|c| p.can(FacilityId(facility), c)) {
        can_read(p, facility)?;
    }
    let mut tx = app.facility_tx(facility).await?;
    Ok(repo::list_accounts(&mut tx, facility)
        .await?
        .into_iter()
        .map(account_dto)
        .collect())
}

pub async fn create_account(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    input: &AccountInput,
) -> AppResult<Account> {
    p.require(FacilityId(facility), codes::ACCOUNT_MANAGE)?;
    let code = validate::required("code", &input.code, 20)?;
    if !code.starts_with(|c: char| c.is_ascii_digit())
        || !code.chars().all(|c| c.is_ascii_digit() || c == '.')
    {
        return Err(AppError::invalid("code", "finance.account_code_invalid"));
    }
    let row = AccountRow {
        id: Uuid::now_v7(),
        facility_id: facility,
        code,
        name: validate::required("name", &input.name, 120)?,
        kind: input.kind.as_str().into(),
        is_active: input.is_active,
        is_cash: input.is_cash.unwrap_or_default(),
    };
    check_cash(&row)?;
    let mut tx = app.facility_tx(facility).await?;
    repo::insert_account(&mut tx, &row).await?;
    let r = audit_for(
        meta,
        p,
        facility,
        "finance.account.create",
        "account",
        row.id,
    );
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    tx.commit().await?;
    Ok(account_dto(row))
}

pub async fn update_account(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
    input: &AccountInput,
) -> AppResult<Account> {
    p.require(FacilityId(facility), codes::ACCOUNT_MANAGE)?;
    let name = validate::required("name", &input.name, 120)?;
    let mut tx = app.facility_tx(facility).await?;
    let mut row = repo::list_accounts(&mut tx, facility)
        .await?
        .into_iter()
        .find(|a| a.id == id)
        .ok_or(AppError::NotFound("finance.account_not_found"))?;
    row.name = name;
    row.is_active = input.is_active;
    row.is_cash = input.is_cash.unwrap_or(row.is_cash);
    check_cash(&row)?;
    repo::update_account(&mut tx, &row).await?;
    let r = audit_for(meta, p, facility, "finance.account.update", "account", id);
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    tx.commit().await?;
    Ok(account_dto(row))
}

/// Adds the basic hospital chart of accounts and its posting rules to a
/// facility that has no accounts yet.
pub async fn use_basic_chart(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
) -> AppResult<Vec<Account>> {
    p.require(FacilityId(facility), codes::ACCOUNT_MANAGE)?;
    let mut tx = app.facility_tx(facility).await?;
    if !repo::list_accounts(&mut tx, facility).await?.is_empty() {
        return Err(AppError::Conflict("finance.chart_exists"));
    }
    for (code, name, kind, keys) in BASIC_CHART {
        let id = Uuid::now_v7();
        repo::insert_account(
            &mut tx,
            &AccountRow {
                id,
                facility_id: facility,
                code: (*code).into(),
                name: (*name).into(),
                kind: kind.as_str().into(),
                is_active: true,
                is_cash: is_cash(keys),
            },
        )
        .await?;
        for key in *keys {
            repo::set_rule(&mut tx, facility, key, Some(id)).await?;
        }
    }
    let r = audit_for(
        meta,
        p,
        facility,
        "finance.chart.basic",
        "facility",
        facility,
    );
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    let out = repo::list_accounts(&mut tx, facility)
        .await?
        .into_iter()
        .map(account_dto)
        .collect();
    tx.commit().await?;
    Ok(out)
}

pub async fn rules(app: &App, p: &Principal, facility: Uuid) -> AppResult<Vec<PostingRule>> {
    can_read(p, facility)?;
    let mut tx = app.facility_tx(facility).await?;
    let set: HashMap<String, Uuid> = repo::list_rules(&mut tx, facility)
        .await?
        .into_iter()
        .collect();
    Ok(rule_keys()
        .into_iter()
        .map(|key| PostingRule {
            account_id: set.get(&key).copied(),
            key,
        })
        .collect())
}

pub async fn save_rules(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    input: &PostingRulesInput,
) -> AppResult<Vec<PostingRule>> {
    p.require(FacilityId(facility), codes::ACCOUNT_MANAGE)?;
    let known = rule_keys();
    let mut tx = app.facility_tx(facility).await?;
    let accounts = repo::list_accounts(&mut tx, facility).await?;
    for r in &input.rules {
        if !known.contains(&r.key) {
            return Err(AppError::invalid("rules", "finance.rule_unknown"));
        }
        if let Some(a) = r.account_id {
            let acc = accounts
                .iter()
                .find(|x| x.id == a && x.is_active)
                .ok_or(AppError::invalid("rules", "finance.account_not_found"))?;
            if !rule_accounts(&r.key)
                .iter()
                .any(|kind| kind.as_str() == acc.kind)
            {
                return Err(AppError::invalid("rules", "finance.rule_kind_mismatch"));
            }
        }
        repo::set_rule(&mut tx, facility, &r.key, r.account_id).await?;
    }
    let a = audit_for(
        meta,
        p,
        facility,
        "finance.rules.save",
        "facility",
        facility,
    );
    rosela_db::repo::audit::append(&mut tx, &a).await?;
    tx.commit().await?;
    rules(app, p, facility).await
}

// ----- journals ---------------------------------------------------------------------

async fn build(tx: &mut Tx, facility: Uuid, rows: Vec<JournalRow>) -> AppResult<Vec<Journal>> {
    let ids: Vec<Uuid> = rows.iter().map(|r| r.id).collect();
    let mut lines: HashMap<Uuid, Vec<JournalLine>> = HashMap::new();
    for l in repo::lines_of(tx, facility, &ids).await? {
        lines.entry(l.journal_id).or_default().push(JournalLine {
            account_id: l.account_id,
            account_code: l.account_code,
            account_name: l.account_name,
            debit: l.debit,
            credit: l.credit,
            memo: l.memo,
        });
    }
    Ok(rows
        .into_iter()
        .map(|j| Journal {
            lines: lines.remove(&j.id).unwrap_or_default(),
            id: j.id,
            number: j.number,
            entry_date: j.entry_date,
            description: j.description,
            source: JournalSource::parse(&j.source).unwrap_or(JournalSource::Manual),
            source_id: j.source_id,
            total: j.total,
            reversed_by: j.reversed_by,
            posted_by_name: j.posted_by_name,
            posted_at: j.posted_at,
        })
        .collect())
}

async fn load(tx: &mut Tx, facility: Uuid, id: Uuid) -> AppResult<Journal> {
    let j = repo::get_journal(tx, facility, id)
        .await?
        .ok_or(AppError::NotFound("finance.journal_not_found"))?;
    build(tx, facility, vec![j])
        .await?
        .pop()
        .ok_or(AppError::NotFound("finance.journal_not_found"))
}

async fn period(tx: &mut Tx, facility: Uuid, q: &PeriodQuery) -> AppResult<(Date, Date)> {
    lookup::period(tx, facility, q.from, q.to, "finance.period_invalid").await
}

pub async fn journals(
    app: &App,
    p: &Principal,
    facility: Uuid,
    q: &PeriodQuery,
) -> AppResult<Vec<Journal>> {
    can_read(p, facility)?;
    let mut tx = app.facility_tx(facility).await?;
    let (from, to) = period(&mut tx, facility, q).await?;
    let rows = repo::list_journals(&mut tx, facility, from, to).await?;
    build(&mut tx, facility, rows).await
}

pub async fn journal(app: &App, p: &Principal, facility: Uuid, id: Uuid) -> AppResult<Journal> {
    can_read(p, facility)?;
    let mut tx = app.facility_tx(facility).await?;
    load(&mut tx, facility, id).await
}

/// Refuses a date in a closed period.
async fn check_open(tx: &mut Tx, facility: Uuid, day: Date) -> AppResult<()> {
    if repo::closed_to(tx, facility)
        .await?
        .is_some_and(|closed| day <= closed)
    {
        return Err(AppError::invalid("entry_date", "finance.period_closed"));
    }
    Ok(())
}

struct Entry<'a> {
    date: Date,
    description: &'a str,
    source: JournalSource,
    source_id: Option<Uuid>,
    by: Option<Uuid>,
    lines: Vec<NewLine<'a>>,
}

/// A journal line without a memo.
fn line(account_id: Uuid, debit: Decimal, credit: Decimal) -> NewLine<'static> {
    NewLine {
        account_id,
        debit,
        credit,
        memo: None,
    }
}

async fn post(tx: &mut Tx, facility: Uuid, e: Entry<'_>) -> AppResult<Uuid> {
    let total = check_balanced(
        &e.lines
            .iter()
            .map(|l| (l.debit, l.credit))
            .collect::<Vec<_>>(),
    )?;
    let n = repo::next_number(tx, facility, e.date.year()).await?;
    let id = Uuid::now_v7();
    repo::insert_journal(
        tx,
        &NewJournal {
            id,
            facility_id: facility,
            number: &journal_number(e.date.year(), n),
            entry_date: e.date,
            description: e.description,
            source: e.source.as_str(),
            source_id: e.source_id,
            total,
            posted_by: e.by,
        },
        &e.lines,
    )
    .await?;
    Ok(id)
}

/// Posts a manual journal: balanced lines on active accounts, dated in an
/// open period.
pub async fn create_journal(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    input: &JournalInput,
) -> AppResult<Journal> {
    p.require(FacilityId(facility), codes::JOURNAL_WRITE)?;
    let description = validate::required("description", &input.description, 300)?;
    let mut tx = app.facility_tx(facility).await?;
    check_open(&mut tx, facility, input.entry_date).await?;
    let accounts = repo::list_accounts(&mut tx, facility).await?;
    let mut memos = Vec::with_capacity(input.lines.len());
    for l in &input.lines {
        if !accounts.iter().any(|a| a.id == l.account_id && a.is_active) {
            return Err(AppError::invalid("lines", "finance.account_not_found"));
        }
        memos.push(validate::optional("memo", l.memo.as_deref(), 200)?);
    }
    let lines = input
        .lines
        .iter()
        .zip(&memos)
        .map(|(l, memo)| NewLine {
            account_id: l.account_id,
            debit: l.debit,
            credit: l.credit,
            memo: memo.as_deref(),
        })
        .collect();
    let id = post(
        &mut tx,
        facility,
        Entry {
            date: input.entry_date,
            description: &description,
            source: JournalSource::Manual,
            source_id: None,
            by: Some(p.user_id.0),
            lines,
        },
    )
    .await?;
    let r = audit_for(meta, p, facility, "finance.journal.create", "journal", id);
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    let out = load(&mut tx, facility, id).await?;
    tx.commit().await?;
    Ok(out)
}

/// Reverses a manual journal with a reason; Rosela's own journals are
/// reversed by voiding their invoice.
pub async fn reverse(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
    input: &ReverseInput,
) -> AppResult<Journal> {
    p.require(FacilityId(facility), codes::JOURNAL_WRITE)?;
    let reason = validate::required("reason", &input.reason, 300)?;
    let mut tx = app.facility_tx(facility).await?;
    let j = load(&mut tx, facility, id).await?;
    if j.source != JournalSource::Manual {
        return Err(AppError::Conflict("finance.not_manual"));
    }
    if j.reversed_by.is_some() {
        return Err(AppError::Conflict("finance.already_reversed"));
    }
    let date = input.entry_date.unwrap_or(j.entry_date);
    check_open(&mut tx, facility, date).await?;
    let description = format!("Pembalik {}: {reason}", j.number);
    let lines = j
        .lines
        .iter()
        .map(|l| NewLine {
            account_id: l.account_id,
            debit: l.credit,
            credit: l.debit,
            memo: l.memo.as_deref(),
        })
        .collect();
    let rid = post(
        &mut tx,
        facility,
        Entry {
            date,
            description: &description,
            source: JournalSource::Reversal,
            source_id: Some(id),
            by: Some(p.user_id.0),
            lines,
        },
    )
    .await?;
    if !repo::set_reversed_by(&mut tx, facility, id, rid).await? {
        return Err(AppError::Conflict("finance.already_reversed"));
    }
    let mut r = audit_for(meta, p, facility, "finance.journal.reverse", "journal", id);
    r.details = json!({ "reversal": rid, "reason": reason });
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    let out = load(&mut tx, facility, rid).await?;
    tx.commit().await?;
    Ok(out)
}

// ----- invoices ---------------------------------------------------------------------

/// The lines of an invoice's journal, or the posting rule key that is
/// missing.
async fn invoice_lines(
    tx: &mut Tx,
    facility: Uuid,
    invoice_id: Uuid,
    method: PaymentMethod,
    inv: &InvoiceFacts,
) -> AppResult<Result<Vec<NewLine<'static>>, String>> {
    let rules: HashMap<String, Uuid> = repo::list_rules(tx, facility).await?.into_iter().collect();
    let mut out = Vec::new();
    // What was paid now, what the deposit covered and what stays owed.
    for (part, amount) in [
        (
            method,
            inv.total - inv.deposit_amount - inv.receivable_amount,
        ),
        (PaymentMethod::Deposit, inv.deposit_amount),
        (PaymentMethod::Receivable, inv.receivable_amount),
    ] {
        if amount.is_zero() {
            continue;
        }
        let key = payment_key(part);
        let Some(&account) = rules.get(&key) else {
            return Ok(Err(key));
        };
        out.push(line(account, amount, Decimal::ZERO));
    }
    // One credit per revenue account, adding up the kinds it takes.
    let mut credits: Vec<(Uuid, Decimal)> = Vec::new();
    for (kind, amount) in repo::invoice_kinds(tx, facility, invoice_id).await? {
        if amount.is_zero() {
            continue;
        }
        let key = line_key(LineKind::parse(&kind).unwrap_or(LineKind::Procedure));
        let Some(&account) = rules.get(&key) else {
            return Ok(Err(key));
        };
        match credits.iter_mut().find(|(a, _)| *a == account) {
            Some((_, sum)) => *sum += amount,
            None => credits.push((account, amount)),
        }
    }
    for (account, amount) in credits {
        // A discount booked on its own account is a debit.
        if amount.is_sign_negative() {
            out.push(line(account, -amount, Decimal::ZERO));
        } else if !amount.is_zero() {
            out.push(line(account, Decimal::ZERO, amount));
        }
    }
    Ok(Ok(out))
}

/// The day to book on: the day itself, or the first open day when its
/// period is closed.
async fn open_day(tx: &mut Tx, facility: Uuid, day: Date) -> AppResult<Date> {
    Ok(match repo::closed_to(tx, facility).await? {
        Some(closed) if day <= closed => closed.next_day().unwrap_or(day),
        _ => day,
    })
}

/// Reverses the journal of a voided invoice; false when it has none.
async fn reverse_invoice(
    tx: &mut Tx,
    facility: Uuid,
    invoice_id: Uuid,
    inv: &InvoiceFacts,
) -> AppResult<bool> {
    let kind = JournalSource::Invoice.as_str();
    let Some(original) = repo::journal_of_source(tx, facility, kind, invoice_id).await? else {
        return Ok(false);
    };
    let j = load(tx, facility, original).await?;
    let voided = inv.voided_day.unwrap_or(j.entry_date);
    let entry = Entry {
        date: open_day(tx, facility, voided).await?,
        description: &format!("Pembatalan tagihan {} ({})", inv.number, inv.patient_name),
        source: JournalSource::InvoiceVoid,
        source_id: Some(invoice_id),
        by: None,
        lines: j
            .lines
            .iter()
            .map(|l| line(l.account_id, l.credit, l.debit))
            .collect(),
    };
    let id = post(tx, facility, entry).await?;
    repo::set_reversed_by(tx, facility, original, id).await?;
    Ok(true)
}

/// Journalises one invoice event; safe to run again.
pub async fn post_invoice(
    app: &App,
    facility: Uuid,
    invoice_id: Uuid,
    event: &str,
) -> AppResult<()> {
    let mut tx = app.facility_tx(facility).await?;
    let source = if event == "void" {
        JournalSource::InvoiceVoid
    } else {
        JournalSource::Invoice
    };
    if repo::journal_of_source(&mut tx, facility, source.as_str(), invoice_id)
        .await?
        .is_some()
    {
        repo::clear_pending(&mut tx, facility, invoice_id, event).await?;
        tx.commit().await?;
        return Ok(());
    }
    let Some(inv) = repo::invoice_facts(&mut tx, facility, invoice_id).await? else {
        return Ok(());
    };
    let Some(method) = inv.method.as_deref().and_then(PaymentMethod::parse) else {
        return Ok(());
    };
    if inv.total.is_zero() {
        return Ok(());
    }
    if source == JournalSource::InvoiceVoid {
        if !reverse_invoice(&mut tx, facility, invoice_id, &inv).await? {
            return Ok(());
        }
    } else {
        let lines = match invoice_lines(&mut tx, facility, invoice_id, method, &inv).await? {
            Ok(lines) => lines,
            Err(missing) => {
                repo::note_pending(&mut tx, facility, invoice_id, event, &missing).await?;
                tx.commit().await?;
                return Ok(());
            }
        };
        let paid = inv
            .paid_day
            .unwrap_or(core::facility_today(&mut tx, facility).await?.0);
        let entry = Entry {
            date: open_day(&mut tx, facility, paid).await?,
            description: &format!("Tagihan {} ({})", inv.number, inv.patient_name),
            source,
            source_id: Some(invoice_id),
            by: None,
            lines,
        };
        post(&mut tx, facility, entry).await?;
        // The invoice was voided before this was posted, so its own event
        // found nothing to reverse.
        if inv.voided_day.is_some() {
            reverse_invoice(&mut tx, facility, invoice_id, &inv).await?;
        }
    }
    repo::clear_pending(&mut tx, facility, invoice_id, event).await?;
    tx.commit().await?;
    Ok(())
}

/// An active account of the facility of one of these kinds. Cash accounts
/// are refused: money goes through them, it is not spent on them.
pub(crate) async fn chosen_account(
    tx: &mut Tx,
    facility: Uuid,
    id: Uuid,
    kinds: &[AccountKind],
) -> AppResult<AccountRow> {
    repo::list_accounts(tx, facility)
        .await?
        .into_iter()
        .find(|a| {
            a.id == id
                && a.is_active
                && !a.is_cash
                && AccountKind::parse(&a.kind).is_some_and(|k| kinds.contains(&k))
        })
        .ok_or(AppError::invalid(
            "account_id",
            "finance.account_not_allowed",
        ))
}

/// An active account that holds cash.
pub(crate) async fn cash_account(tx: &mut Tx, facility: Uuid, id: Uuid) -> AppResult<AccountRow> {
    repo::list_accounts(tx, facility)
        .await?
        .into_iter()
        .find(|a| a.id == id && a.is_active && a.is_cash)
        .ok_or(AppError::invalid(
            "account_id",
            "finance.not_a_cash_account",
        ))
}

const ACCOUNT_PREFIX: &str = "account:";

/// The key of a line that names its account itself instead of a rule.
pub(crate) fn account_key(id: Uuid) -> String {
    format!("{ACCOUNT_PREFIX}{id}")
}

/// Something other than an invoice to journalise: each line names a posting
/// rule or an account and is on the debit side when above zero.
pub(crate) struct Record<'a> {
    pub source: JournalSource,
    pub source_id: Uuid,
    pub date: Date,
    pub description: &'a str,
    pub lines: Vec<(String, Decimal)>,
    pub by: Option<Uuid>,
}

/// Journalises a record at once, or keeps it on the waiting list when one
/// of its posting rules is missing.
pub(crate) async fn record(tx: &mut Tx, facility: Uuid, r: Record<'_>) -> AppResult<()> {
    let rules: HashMap<String, Uuid> = repo::list_rules(tx, facility).await?.into_iter().collect();
    let mut lines = Vec::new();
    let mut missing = None;
    for (key, amount) in r.lines.iter().filter(|(_, a)| !a.is_zero()) {
        let named = key
            .strip_prefix(ACCOUNT_PREFIX)
            .and_then(|id| id.parse::<Uuid>().ok());
        match named.or_else(|| rules.get(key).copied()) {
            Some(account) if amount.is_sign_negative() => {
                lines.push(line(account, Decimal::ZERO, -*amount));
            }
            Some(account) => lines.push(line(account, *amount, Decimal::ZERO)),
            None => missing = missing.or(Some(key.clone())),
        }
    }
    if let Some(reason) = missing {
        let row = PendingEntryRow {
            source: r.source.as_str().into(),
            source_id: r.source_id,
            entry_date: r.date,
            description: r.description.into(),
            lines: json!(
                r.lines
                    .iter()
                    .map(|(k, a)| json!([k, a.to_string()]))
                    .collect::<Vec<_>>()
            ),
            reason,
            noted_at: time::OffsetDateTime::now_utc(),
        };
        repo::note_pending_entry(tx, facility, &row).await?;
        return Ok(());
    }
    if lines.is_empty() {
        return Ok(());
    }
    let entry = Entry {
        date: open_day(tx, facility, r.date).await?,
        description: r.description,
        source: r.source,
        source_id: Some(r.source_id),
        by: r.by,
        lines,
    };
    post(tx, facility, entry).await?;
    Ok(())
}

/// Takes back what `record` did: a waiting record is dropped, a journal is
/// reversed today.
pub(crate) async fn undo(
    tx: &mut Tx,
    facility: Uuid,
    source: JournalSource,
    as_source: JournalSource,
    source_id: Uuid,
    description: &str,
    by: Uuid,
) -> AppResult<()> {
    if repo::clear_pending_entry(tx, facility, source.as_str(), source_id).await? {
        return Ok(());
    }
    let Some(original) = repo::journal_of_source(tx, facility, source.as_str(), source_id).await?
    else {
        return Ok(());
    };
    let j = load(tx, facility, original).await?;
    let today = core::facility_today(tx, facility).await?.0;
    let entry = Entry {
        date: open_day(tx, facility, today).await?,
        description,
        source: as_source,
        source_id: Some(source_id),
        by: Some(by),
        lines: j
            .lines
            .iter()
            .map(|l| line(l.account_id, l.credit, l.debit))
            .collect(),
    };
    let id = post(tx, facility, entry).await?;
    repo::set_reversed_by(tx, facility, original, id).await?;
    Ok(())
}

/// Tries a waiting record again.
async fn retry(tx: &mut Tx, facility: Uuid, r: PendingEntryRow) -> AppResult<()> {
    let Some(source) = JournalSource::parse(&r.source) else {
        return Ok(());
    };
    let lines = r
        .lines
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|l| {
            Some((
                l.get(0)?.as_str()?.to_owned(),
                l.get(1)?.as_str()?.parse().ok()?,
            ))
        })
        .collect();
    repo::clear_pending_entry(tx, facility, &r.source, r.source_id).await?;
    record(
        tx,
        facility,
        Record {
            source,
            source_id: r.source_id,
            date: r.entry_date,
            description: &r.description,
            lines,
            by: None,
        },
    )
    .await
}

/// The outbox job queued when an invoice is paid or voided.
pub async fn post_job(app: &App, facility: Uuid, payload: &Value) -> AppResult<Outcome> {
    let Some(id) = payload["invoice_id"]
        .as_str()
        .and_then(|v| v.parse::<Uuid>().ok())
    else {
        return Ok(Outcome::Done);
    };
    let event = payload["event"].as_str().unwrap_or("paid");
    post_invoice(app, facility, id, event).await?;
    Ok(Outcome::Done)
}

pub async fn status(app: &App, p: &Principal, facility: Uuid) -> AppResult<FinanceStatus> {
    can_read(p, facility)?;
    let mut tx = app.facility_tx(facility).await?;
    let entries = repo::pending_entries(&mut tx, facility).await?;
    Ok(FinanceStatus {
        has_accounts: !repo::list_accounts(&mut tx, facility).await?.is_empty(),
        closed_to: repo::closed_to(&mut tx, facility).await?,
        pending: repo::list_pending(&mut tx, facility)
            .await?
            .into_iter()
            .map(|r| PendingPosting {
                invoice_id: r.invoice_id,
                invoice_number: r.invoice_number,
                event: r.event,
                reason: r.reason,
                noted_at: r.noted_at,
            })
            .chain(entries.into_iter().map(|r| PendingPosting {
                invoice_id: r.source_id,
                invoice_number: r.description,
                event: r.source,
                reason: r.reason,
                noted_at: r.noted_at,
            }))
            .collect(),
    })
}

/// Journalises every paid or voided invoice that has no journal yet, and
/// the other records on the waiting list.
pub async fn catch_up(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
) -> AppResult<FinanceStatus> {
    p.require(FacilityId(facility), codes::JOURNAL_WRITE)?;
    let mut tx = app.facility_tx(facility).await?;
    let todo = repo::unposted_invoices(&mut tx, facility).await?;
    drop(tx);
    for (id, event) in &todo {
        post_invoice(app, facility, *id, event).await?;
    }
    let mut tx = app.facility_tx(facility).await?;
    for r in repo::pending_entries(&mut tx, facility).await? {
        retry(&mut tx, facility, r).await?;
    }
    let mut r = audit_for(
        meta,
        p,
        facility,
        "finance.journal.catch_up",
        "facility",
        facility,
    );
    r.details = json!({ "invoices": todo.len() });
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    tx.commit().await?;
    status(app, p, facility).await
}

/// Closes the books up to a day; it can only move forward.
pub async fn close(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    input: &CloseInput,
) -> AppResult<FinanceStatus> {
    p.require(FacilityId(facility), codes::PERIOD_CLOSE)?;
    let mut tx = app.facility_tx(facility).await?;
    let today = core::facility_today(&mut tx, facility).await?.0;
    if input.closed_to >= today {
        return Err(AppError::invalid("closed_to", "finance.close_future"));
    }
    if repo::closed_to(&mut tx, facility)
        .await?
        .is_some_and(|c| input.closed_to <= c)
    {
        return Err(AppError::invalid("closed_to", "finance.close_backwards"));
    }
    repo::set_closed_to(&mut tx, facility, input.closed_to, p.user_id.0).await?;
    let mut r = audit_for(
        meta,
        p,
        facility,
        "finance.period.close",
        "facility",
        facility,
    );
    r.details = json!({ "closed_to": input.closed_to.to_string() });
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    tx.commit().await?;
    status(app, p, facility).await
}

// ----- reports ----------------------------------------------------------------------

fn row(s: &SumRow) -> BalanceRow {
    let kind = AccountKind::parse(&s.kind).unwrap_or(AccountKind::Asset);
    BalanceRow {
        account_id: s.account_id,
        code: s.code.clone(),
        name: s.name.clone(),
        kind,
        debit: s.debit,
        credit: s.credit,
        balance: kind.balance(s.debit, s.credit),
    }
}

fn used(s: &SumRow) -> bool {
    !(s.debit.is_zero() && s.credit.is_zero())
}

pub async fn trial_balance(
    app: &App,
    p: &Principal,
    facility: Uuid,
    q: &PeriodQuery,
) -> AppResult<TrialBalance> {
    can_read(p, facility)?;
    let mut tx = app.facility_tx(facility).await?;
    let (_, to) = period(&mut tx, facility, q).await?;
    let sums = repo::sums(&mut tx, facility, None, to).await?;
    let rows: Vec<BalanceRow> = sums.iter().filter(|s| used(s)).map(row).collect();
    // Each account's net on its own side, as a trial balance shows it.
    let mut debit_total = Decimal::ZERO;
    let mut credit_total = Decimal::ZERO;
    for r in &rows {
        let net = r.debit - r.credit;
        if net >= Decimal::ZERO {
            debit_total += net;
        } else {
            credit_total -= net;
        }
    }
    Ok(TrialBalance {
        to,
        rows,
        debit_total,
        credit_total,
    })
}

pub async fn income_statement(
    app: &App,
    p: &Principal,
    facility: Uuid,
    q: &PeriodQuery,
) -> AppResult<IncomeStatement> {
    can_read(p, facility)?;
    let mut tx = app.facility_tx(facility).await?;
    let (from, to) = period(&mut tx, facility, q).await?;
    let sums = repo::sums(&mut tx, facility, Some(from), to).await?;
    let pick = |k: &str| -> Vec<BalanceRow> {
        sums.iter()
            .filter(|s| s.kind == k && used(s))
            .map(row)
            .collect()
    };
    let revenue = pick("revenue");
    let expense = pick("expense");
    let revenue_total: Decimal = revenue.iter().map(|r| r.balance).sum();
    let expense_total: Decimal = expense.iter().map(|r| r.balance).sum();
    Ok(IncomeStatement {
        from,
        to,
        revenue,
        expense,
        revenue_total,
        expense_total,
        net: revenue_total - expense_total,
    })
}

pub async fn balance_sheet(
    app: &App,
    p: &Principal,
    facility: Uuid,
    q: &PeriodQuery,
) -> AppResult<BalanceSheet> {
    can_read(p, facility)?;
    let mut tx = app.facility_tx(facility).await?;
    let (_, to) = period(&mut tx, facility, q).await?;
    let sums = repo::sums(&mut tx, facility, None, to).await?;
    let pick = |k: &str| -> Vec<BalanceRow> {
        sums.iter()
            .filter(|s| s.kind == k && used(s))
            .map(row)
            .collect()
    };
    let assets = pick("asset");
    let liabilities = pick("liability");
    let equity = pick("equity");
    let total = |rows: &[BalanceRow]| -> Decimal { rows.iter().map(|r| r.balance).sum() };
    let retained_earnings = total(&pick("revenue")) - total(&pick("expense"));
    Ok(BalanceSheet {
        to,
        assets_total: total(&assets),
        liabilities_and_equity_total: total(&liabilities) + total(&equity) + retained_earnings,
        assets,
        liabilities,
        equity,
        retained_earnings,
    })
}

/// Where cash came from and went to.
pub async fn cash_flow(
    app: &App,
    p: &Principal,
    facility: Uuid,
    q: &PeriodQuery,
) -> AppResult<CashFlow> {
    can_read(p, facility)?;
    let mut tx = app.facility_tx(facility).await?;
    let (from, to) = period(&mut tx, facility, q).await?;
    let accounts: Vec<CashAccountBalance> = repo::cash_balances(&mut tx, facility, from, to)
        .await?
        .into_iter()
        .map(|b| CashAccountBalance {
            account_id: b.account_id,
            code: b.code,
            name: b.name,
            opening: b.opening,
            closing: b.closing,
        })
        .collect();
    let lines: Vec<CashFlowLine> = repo::cash_flow(&mut tx, facility, from, to)
        .await?
        .into_iter()
        .map(|s| CashFlowLine {
            account_id: s.account_id,
            kind: AccountKind::parse(&s.kind).unwrap_or(AccountKind::Asset),
            code: s.code,
            name: s.name,
            money_in: s.credit,
            money_out: s.debit,
        })
        .collect();
    Ok(CashFlow {
        from,
        to,
        opening: accounts.iter().map(|a| a.opening).sum(),
        closing: accounts.iter().map(|a| a.closing).sum(),
        money_in: lines.iter().map(|l| l.money_in).sum(),
        money_out: lines.iter().map(|l| l.money_out).sum(),
        accounts,
        lines,
    })
}

pub async fn ledger(
    app: &App,
    p: &Principal,
    facility: Uuid,
    q: &AccountLedgerQuery,
) -> AppResult<Ledger> {
    can_read(p, facility)?;
    let mut tx = app.facility_tx(facility).await?;
    let (from, to) = period(
        &mut tx,
        facility,
        &PeriodQuery {
            from: q.from,
            to: q.to,
        },
    )
    .await?;
    let account = repo::list_accounts(&mut tx, facility)
        .await?
        .into_iter()
        .find(|a| a.id == q.account_id)
        .ok_or(AppError::NotFound("finance.account_not_found"))?;
    let kind = AccountKind::parse(&account.kind).unwrap_or(AccountKind::Asset);
    let (od, oc) = repo::opening(&mut tx, facility, account.id, from).await?;
    let opening = kind.balance(od, oc);
    let mut balance = opening;
    let entries = repo::ledger(&mut tx, facility, account.id, from, to)
        .await?
        .into_iter()
        .map(|l| {
            balance += kind.balance(l.debit, l.credit);
            LedgerEntry {
                journal_id: l.journal_id,
                number: l.number,
                entry_date: l.entry_date,
                description: l.description,
                memo: l.memo,
                debit: l.debit,
                credit: l.credit,
                balance,
            }
        })
        .collect();
    Ok(Ledger {
        account: account_dto(account),
        from,
        to,
        opening,
        entries,
        closing: balance,
    })
}
