// SPDX-License-Identifier: AGPL-3.0-or-later
//! Finance: accounts, posting rules, journals, closing and the sums the
//! reports are built from.

use rust_decimal::Decimal;
use sqlx::PgConnection;
use time::{Date, OffsetDateTime};
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct AccountRow {
    pub id: Uuid,
    pub facility_id: Uuid,
    pub code: String,
    pub name: String,
    pub kind: String,
    pub is_active: bool,
    /// Cash in hand or at the bank.
    pub is_cash: bool,
}

pub async fn list_accounts(
    c: &mut PgConnection,
    facility_id: Uuid,
) -> sqlx::Result<Vec<AccountRow>> {
    sqlx::query_as!(
        AccountRow,
        "SELECT id, facility_id, code, name, kind, is_active, is_cash
         FROM finance.account WHERE facility_id = $1 ORDER BY code",
        facility_id
    )
    .fetch_all(c)
    .await
}

pub async fn insert_account(c: &mut PgConnection, a: &AccountRow) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO finance.account (id, facility_id, code, name, kind, is_active, is_cash)
         VALUES ($1, $2, $3, $4, $5, $6, $7)",
        a.id,
        a.facility_id,
        a.code,
        a.name,
        a.kind,
        a.is_active,
        a.is_cash
    )
    .execute(c)
    .await?;
    Ok(())
}

pub async fn update_account(c: &mut PgConnection, a: &AccountRow) -> sqlx::Result<bool> {
    let done = sqlx::query!(
        "UPDATE finance.account SET name = $3, is_active = $4, is_cash = $5
         WHERE facility_id = $1 AND id = $2",
        a.facility_id,
        a.id,
        a.name,
        a.is_active,
        a.is_cash
    )
    .execute(c)
    .await?;
    Ok(done.rows_affected() == 1)
}

pub async fn list_rules(
    c: &mut PgConnection,
    facility_id: Uuid,
) -> sqlx::Result<Vec<(String, Uuid)>> {
    let rows = sqlx::query!(
        "SELECT key, account_id FROM finance.posting_rule WHERE facility_id = $1 ORDER BY key",
        facility_id
    )
    .fetch_all(c)
    .await?;
    Ok(rows.into_iter().map(|r| (r.key, r.account_id)).collect())
}

pub async fn set_rule(
    c: &mut PgConnection,
    facility_id: Uuid,
    key: &str,
    account_id: Option<Uuid>,
) -> sqlx::Result<()> {
    match account_id {
        Some(a) => {
            sqlx::query!(
                "INSERT INTO finance.posting_rule (facility_id, key, account_id) VALUES ($1, $2, $3)
                 ON CONFLICT (facility_id, key) DO UPDATE SET account_id = EXCLUDED.account_id",
                facility_id,
                key,
                a
            )
            .execute(c)
            .await?;
        }
        None => {
            sqlx::query!(
                "DELETE FROM finance.posting_rule WHERE facility_id = $1 AND key = $2",
                facility_id,
                key
            )
            .execute(c)
            .await?;
        }
    }
    Ok(())
}

pub async fn next_number(c: &mut PgConnection, facility_id: Uuid, year: i32) -> sqlx::Result<i32> {
    sqlx::query_scalar!(
        "INSERT INTO finance.document_counter (facility_id, year, last_value) VALUES ($1, $2, 1)
         ON CONFLICT (facility_id, year)
         DO UPDATE SET last_value = finance.document_counter.last_value + 1
         RETURNING last_value",
        facility_id,
        year
    )
    .fetch_one(c)
    .await
}

pub async fn closed_to(c: &mut PgConnection, facility_id: Uuid) -> sqlx::Result<Option<Date>> {
    sqlx::query_scalar!(
        "SELECT closed_to FROM finance.closing WHERE facility_id = $1",
        facility_id
    )
    .fetch_optional(c)
    .await
}

pub async fn set_closed_to(
    c: &mut PgConnection,
    facility_id: Uuid,
    day: Date,
    by: Uuid,
) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO finance.closing (facility_id, closed_to, closed_by) VALUES ($1, $2, $3)
         ON CONFLICT (facility_id) DO UPDATE
         SET closed_to = EXCLUDED.closed_to, closed_by = EXCLUDED.closed_by, closed_at = now()",
        facility_id,
        day,
        by
    )
    .execute(c)
    .await?;
    Ok(())
}

// ----- journals ---------------------------------------------------------------------

pub struct NewJournal<'a> {
    pub id: Uuid,
    pub facility_id: Uuid,
    pub number: &'a str,
    pub entry_date: Date,
    pub description: &'a str,
    pub source: &'a str,
    pub source_id: Option<Uuid>,
    pub total: Decimal,
    pub posted_by: Option<Uuid>,
}

pub struct NewLine<'a> {
    pub account_id: Uuid,
    pub debit: Decimal,
    pub credit: Decimal,
    pub memo: Option<&'a str>,
}

pub async fn insert_journal(
    c: &mut PgConnection,
    j: &NewJournal<'_>,
    lines: &[NewLine<'_>],
) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO finance.journal (id, facility_id, number, entry_date, description, source,
                source_id, total, posted_by)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)",
        j.id,
        j.facility_id,
        j.number,
        j.entry_date,
        j.description,
        j.source,
        j.source_id,
        j.total,
        j.posted_by
    )
    .execute(&mut *c)
    .await?;
    for (n, l) in lines.iter().enumerate() {
        sqlx::query!(
            "INSERT INTO finance.journal_line (id, facility_id, journal_id, position, account_id,
                    debit, credit, memo)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
            Uuid::now_v7(),
            j.facility_id,
            j.id,
            i16::try_from(n + 1).unwrap_or(i16::MAX),
            l.account_id,
            l.debit,
            l.credit,
            l.memo
        )
        .execute(&mut *c)
        .await?;
    }
    Ok(())
}

pub async fn set_reversed_by(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Uuid,
    by: Uuid,
) -> sqlx::Result<bool> {
    let done = sqlx::query!(
        "UPDATE finance.journal SET reversed_by = $3
         WHERE facility_id = $1 AND id = $2 AND reversed_by IS NULL",
        facility_id,
        id,
        by
    )
    .execute(c)
    .await?;
    Ok(done.rows_affected() == 1)
}

#[derive(Debug, Clone)]
pub struct JournalRow {
    pub id: Uuid,
    pub number: String,
    pub entry_date: Date,
    pub description: String,
    pub source: String,
    pub source_id: Option<Uuid>,
    pub total: Decimal,
    pub reversed_by: Option<Uuid>,
    pub posted_by_name: Option<String>,
    pub posted_at: OffsetDateTime,
}

/// Reads `JournalRow`: the columns and tables every query of it shares, then the
/// rest of the query.
macro_rules! select_journal {
    ($rest:literal, $($arg:expr),+ $(,)?) => {
        sqlx::query_as!(
            JournalRow,
            r#"SELECT j.id, j.number, j.entry_date, j.description, j.source, j.source_id, j.total,
                  j.reversed_by, u.display_name AS "posted_by_name?", j.posted_at
           FROM finance.journal j LEFT JOIN iam.user_account u ON u.id = j.posted_by"# + $rest,
            $($arg),+
        )
    };
}

pub async fn get_journal(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Uuid,
) -> sqlx::Result<Option<JournalRow>> {
    select_journal!(
        r#"
           WHERE j.facility_id = $1 AND j.id = $2"#,
        facility_id,
        id
    )
    .fetch_optional(c)
    .await
}

pub async fn journal_of_source(
    c: &mut PgConnection,
    facility_id: Uuid,
    source: &str,
    source_id: Uuid,
) -> sqlx::Result<Option<Uuid>> {
    sqlx::query_scalar!(
        "SELECT id FROM finance.journal WHERE facility_id = $1 AND source = $2 AND source_id = $3",
        facility_id,
        source,
        source_id
    )
    .fetch_optional(c)
    .await
}

/// Journals dated between two days, newest first, at most 500.
pub async fn list_journals(
    c: &mut PgConnection,
    facility_id: Uuid,
    from: Date,
    to: Date,
) -> sqlx::Result<Vec<JournalRow>> {
    select_journal!(
        r#"
           WHERE j.facility_id = $1 AND j.entry_date BETWEEN $2 AND $3
           ORDER BY j.entry_date DESC, j.number DESC
           LIMIT 500"#,
        facility_id,
        from,
        to
    )
    .fetch_all(c)
    .await
}

#[derive(Debug, Clone)]
pub struct LineRow {
    pub journal_id: Uuid,
    pub account_id: Uuid,
    pub account_code: String,
    pub account_name: String,
    pub debit: Decimal,
    pub credit: Decimal,
    pub memo: Option<String>,
}

pub async fn lines_of(
    c: &mut PgConnection,
    facility_id: Uuid,
    journal_ids: &[Uuid],
) -> sqlx::Result<Vec<LineRow>> {
    sqlx::query_as!(
        LineRow,
        "SELECT l.journal_id, l.account_id, a.code AS account_code, a.name AS account_name,
                l.debit, l.credit, l.memo
         FROM finance.journal_line l JOIN finance.account a ON a.id = l.account_id
         WHERE l.facility_id = $1 AND l.journal_id = ANY($2)
         ORDER BY l.journal_id, l.position",
        facility_id,
        journal_ids
    )
    .fetch_all(c)
    .await
}

// ----- posting invoices -------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct InvoiceFacts {
    pub number: String,
    pub status: String,
    pub total: Decimal,
    pub patient_name: String,
    pub paid_day: Option<Date>,
    pub voided_day: Option<Date>,
    pub method: Option<String>,
    /// The parts the deposit covered and that stay owed.
    pub deposit_amount: Decimal,
    pub receivable_amount: Decimal,
}

pub async fn invoice_facts(
    c: &mut PgConnection,
    facility_id: Uuid,
    invoice_id: Uuid,
) -> sqlx::Result<Option<InvoiceFacts>> {
    sqlx::query_as!(
        InvoiceFacts,
        r#"SELECT i.number, i.status, i.total, p.full_name AS patient_name,
                  (i.paid_at AT TIME ZONE f.time_zone)::date AS paid_day,
                  (i.voided_at AT TIME ZONE f.time_zone)::date AS voided_day,
                  pay.method AS "method?",
                  coalesce(pay.deposit_amount, 0) AS "deposit_amount!",
                  coalesce(pay.receivable_amount, 0) AS "receivable_amount!"
           FROM billing.invoice i
           JOIN core.facility f ON f.id = i.facility_id
           JOIN patient.patient p ON p.id = i.patient_id
           LEFT JOIN billing.payment pay ON pay.invoice_id = i.id
           WHERE i.facility_id = $1 AND i.id = $2"#,
        facility_id,
        invoice_id
    )
    .fetch_optional(c)
    .await
}

/// The invoice's current lines summed by kind.
pub async fn invoice_kinds(
    c: &mut PgConnection,
    facility_id: Uuid,
    invoice_id: Uuid,
) -> sqlx::Result<Vec<(String, Decimal)>> {
    let rows = sqlx::query!(
        r#"SELECT kind, sum(amount) AS "amount!" FROM billing.invoice_line
           WHERE facility_id = $1 AND invoice_id = $2 AND removed_at IS NULL
           GROUP BY kind ORDER BY kind"#,
        facility_id,
        invoice_id
    )
    .fetch_all(c)
    .await?;
    Ok(rows.into_iter().map(|r| (r.kind, r.amount)).collect())
}

/// A journal that waits for a posting rule, with its lines as JSON.
#[derive(Debug, Clone)]
pub struct PendingEntryRow {
    pub source: String,
    pub source_id: Uuid,
    pub entry_date: Date,
    pub description: String,
    pub lines: serde_json::Value,
    pub reason: String,
    pub noted_at: OffsetDateTime,
}

pub async fn note_pending_entry(
    c: &mut PgConnection,
    facility_id: Uuid,
    r: &PendingEntryRow,
) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO finance.pending_entry (source, source_id, facility_id, entry_date, description,
                lines, reason)
         VALUES ($1, $2, $3, $4, $5, $6, $7)
         ON CONFLICT (source, source_id) DO UPDATE SET reason = EXCLUDED.reason, noted_at = now()",
        r.source,
        r.source_id,
        facility_id,
        r.entry_date,
        r.description,
        r.lines,
        r.reason
    )
    .execute(c)
    .await?;
    Ok(())
}

pub async fn pending_entries(
    c: &mut PgConnection,
    facility_id: Uuid,
) -> sqlx::Result<Vec<PendingEntryRow>> {
    sqlx::query_as!(
        PendingEntryRow,
        "SELECT source, source_id, entry_date, description, lines, reason, noted_at
         FROM finance.pending_entry WHERE facility_id = $1 ORDER BY noted_at",
        facility_id
    )
    .fetch_all(c)
    .await
}

/// Takes an entry off the waiting list; false when it was not on it.
pub async fn clear_pending_entry(
    c: &mut PgConnection,
    facility_id: Uuid,
    source: &str,
    source_id: Uuid,
) -> sqlx::Result<bool> {
    let done = sqlx::query!(
        "DELETE FROM finance.pending_entry
         WHERE facility_id = $1 AND source = $2 AND source_id = $3",
        facility_id,
        source,
        source_id
    )
    .execute(c)
    .await?;
    Ok(done.rows_affected() == 1)
}

pub async fn note_pending(
    c: &mut PgConnection,
    facility_id: Uuid,
    invoice_id: Uuid,
    event: &str,
    reason: &str,
) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO finance.pending_posting (invoice_id, facility_id, event, reason)
         VALUES ($1, $2, $3, $4)
         ON CONFLICT (invoice_id, event) DO UPDATE SET reason = EXCLUDED.reason, noted_at = now()",
        invoice_id,
        facility_id,
        event,
        reason
    )
    .execute(c)
    .await?;
    Ok(())
}

pub async fn clear_pending(
    c: &mut PgConnection,
    facility_id: Uuid,
    invoice_id: Uuid,
    event: &str,
) -> sqlx::Result<()> {
    sqlx::query!(
        "DELETE FROM finance.pending_posting
         WHERE facility_id = $1 AND invoice_id = $2 AND event = $3",
        facility_id,
        invoice_id,
        event
    )
    .execute(c)
    .await?;
    Ok(())
}

#[derive(Debug, Clone)]
pub struct PendingRow {
    pub invoice_id: Uuid,
    pub invoice_number: String,
    pub event: String,
    pub reason: String,
    pub noted_at: OffsetDateTime,
}

pub async fn list_pending(
    c: &mut PgConnection,
    facility_id: Uuid,
) -> sqlx::Result<Vec<PendingRow>> {
    sqlx::query_as!(
        PendingRow,
        "SELECT p.invoice_id, i.number AS invoice_number, p.event, p.reason, p.noted_at
         FROM finance.pending_posting p JOIN billing.invoice i ON i.id = p.invoice_id
         WHERE p.facility_id = $1 ORDER BY p.noted_at",
        facility_id
    )
    .fetch_all(c)
    .await
}

// ----- reports ----------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct SumRow {
    pub account_id: Uuid,
    pub code: String,
    pub name: String,
    pub kind: String,
    pub debit: Decimal,
    pub credit: Decimal,
}

/// Debit and credit totals per account of journals dated between two days
/// (from the beginning when `from` is none).
pub async fn sums(
    c: &mut PgConnection,
    facility_id: Uuid,
    from: Option<Date>,
    to: Date,
) -> sqlx::Result<Vec<SumRow>> {
    sqlx::query_as!(
        SumRow,
        r#"SELECT a.id AS account_id, a.code, a.name, a.kind,
                  coalesce(sum(l.debit), 0) AS "debit!", coalesce(sum(l.credit), 0) AS "credit!"
           FROM finance.account a
           LEFT JOIN finance.journal_line l ON l.account_id = a.id
               AND EXISTS (SELECT FROM finance.journal j
                           WHERE j.id = l.journal_id
                             AND ($2::date IS NULL OR j.entry_date >= $2) AND j.entry_date <= $3)
           WHERE a.facility_id = $1
           GROUP BY a.id, a.code, a.name, a.kind
           ORDER BY a.code"#,
        facility_id,
        from,
        to
    )
    .fetch_all(c)
    .await
}

#[derive(Debug, Clone)]
pub struct LedgerRow {
    pub journal_id: Uuid,
    pub number: String,
    pub entry_date: Date,
    pub description: String,
    pub debit: Decimal,
    pub credit: Decimal,
    pub memo: Option<String>,
}

pub async fn ledger(
    c: &mut PgConnection,
    facility_id: Uuid,
    account_id: Uuid,
    from: Date,
    to: Date,
) -> sqlx::Result<Vec<LedgerRow>> {
    sqlx::query_as!(
        LedgerRow,
        "SELECT j.id AS journal_id, j.number, j.entry_date, j.description, l.debit, l.credit,
                l.memo
         FROM finance.journal_line l JOIN finance.journal j ON j.id = l.journal_id
         WHERE l.facility_id = $1 AND l.account_id = $2 AND j.entry_date BETWEEN $3 AND $4
         ORDER BY j.entry_date, j.number, l.position
         LIMIT 5000",
        facility_id,
        account_id,
        from,
        to
    )
    .fetch_all(c)
    .await
}

/// Debit and credit of an account before a day.
pub async fn opening(
    c: &mut PgConnection,
    facility_id: Uuid,
    account_id: Uuid,
    before: Date,
) -> sqlx::Result<(Decimal, Decimal)> {
    let r = sqlx::query!(
        r#"SELECT coalesce(sum(l.debit), 0) AS "debit!", coalesce(sum(l.credit), 0) AS "credit!"
           FROM finance.journal_line l JOIN finance.journal j ON j.id = l.journal_id
           WHERE l.facility_id = $1 AND l.account_id = $2 AND j.entry_date < $3"#,
        facility_id,
        account_id,
        before
    )
    .fetch_one(c)
    .await?;
    Ok((r.debit, r.credit))
}

/// Where cash came from and went to between two days: the other accounts of
/// every journal that touched a cash account. `credit` is what came in and
/// `debit` what went out.
pub async fn cash_flow(
    c: &mut PgConnection,
    facility_id: Uuid,
    from: Date,
    to: Date,
) -> sqlx::Result<Vec<SumRow>> {
    sqlx::query_as!(
        SumRow,
        r#"SELECT a.id AS account_id, a.code, a.name, a.kind, sum(l.debit) AS "debit!",
                  sum(l.credit) AS "credit!"
           FROM finance.journal j
           JOIN finance.journal_line l ON l.journal_id = j.id
           JOIN finance.account a ON a.id = l.account_id AND NOT a.is_cash
           WHERE j.facility_id = $1 AND j.entry_date BETWEEN $2 AND $3
             AND EXISTS (SELECT FROM finance.journal_line x
                         JOIN finance.account k ON k.id = x.account_id
                         WHERE x.journal_id = j.id AND k.is_cash)
           GROUP BY a.id, a.code, a.name, a.kind
           ORDER BY a.code"#,
        facility_id,
        from,
        to
    )
    .fetch_all(c)
    .await
}

/// What each cash account held before a day and at the end of another.
pub async fn cash_balances(
    c: &mut PgConnection,
    facility_id: Uuid,
    before: Date,
    to: Date,
) -> sqlx::Result<Vec<CashBalanceRow>> {
    sqlx::query_as!(
        CashBalanceRow,
        r#"SELECT a.id AS account_id, a.code, a.name,
                  coalesce(sum(m.debit - m.credit) FILTER (WHERE m.entry_date < $2), 0) AS "opening!",
                  coalesce(sum(m.debit - m.credit), 0) AS "closing!"
           FROM finance.account a
           LEFT JOIN (SELECT l.account_id, l.debit, l.credit, j.entry_date
                      FROM finance.journal_line l
                      JOIN finance.journal j ON j.id = l.journal_id
                      WHERE j.entry_date <= $3) m ON m.account_id = a.id
           WHERE a.facility_id = $1 AND a.is_cash
           GROUP BY a.id, a.code, a.name
           ORDER BY a.code"#,
        facility_id,
        before,
        to
    )
    .fetch_all(c)
    .await
}

#[derive(Debug, Clone)]
pub struct CashBalanceRow {
    pub account_id: Uuid,
    pub code: String,
    pub name: String,
    pub opening: Decimal,
    pub closing: Decimal,
}

/// Paid or voided invoices without their journal, for catching up.
pub async fn unposted_invoices(
    c: &mut PgConnection,
    facility_id: Uuid,
) -> sqlx::Result<Vec<(Uuid, String)>> {
    let rows = sqlx::query!(
        r#"SELECT i.id, 'paid' AS "event!" FROM billing.invoice i
           JOIN billing.payment p ON p.invoice_id = i.id
           WHERE i.facility_id = $1 AND i.total > 0
             AND NOT EXISTS (SELECT FROM finance.journal j
                             WHERE j.source = 'invoice' AND j.source_id = i.id)
           UNION ALL
           SELECT i.id, 'void' FROM billing.invoice i
           WHERE i.facility_id = $1 AND i.status = 'void'
             AND EXISTS (SELECT FROM finance.journal j WHERE j.source = 'invoice' AND j.source_id = i.id)
             AND NOT EXISTS (SELECT FROM finance.journal j
                             WHERE j.source = 'invoice_void' AND j.source_id = i.id)"#,
        facility_id
    )
    .fetch_all(c)
    .await?;
    Ok(rows
        .into_iter()
        .map(|r| (r.id.unwrap_or_default(), r.event))
        .collect())
}
