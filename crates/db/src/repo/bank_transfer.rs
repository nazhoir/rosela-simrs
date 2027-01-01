// SPDX-License-Identifier: AGPL-3.0-or-later
//! The accounts suppliers and creditors are paid on, and payments to them
//! that go through the bank.

use rust_decimal::Decimal;
use sqlx::PgConnection;
use time::OffsetDateTime;
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct PayeeAccountRow {
    pub id: Uuid,
    pub supplier_id: Option<Uuid>,
    pub creditor_id: Option<Uuid>,
    pub payee_name: String,
    pub bank_code: String,
    pub bank_name: String,
    pub account_no: String,
    pub same_bank: bool,
    pub holder_name: String,
    pub holder_kind: String,
    pub checked_name: Option<String>,
    pub checked_at: Option<OffsetDateTime>,
    pub updated_at: OffsetDateTime,
    pub updated_by_name: String,
}

/// All accounts, or those of one payee.
pub async fn accounts(
    c: &mut PgConnection,
    facility_id: Uuid,
    supplier_id: Option<Uuid>,
    creditor_id: Option<Uuid>,
) -> sqlx::Result<Vec<PayeeAccountRow>> {
    sqlx::query_as!(
        PayeeAccountRow,
        r#"SELECT a.id, a.supplier_id, a.creditor_id, coalesce(s.name, c.name, '') AS "payee_name!",
                  a.bank_code, a.bank_name, a.account_no, a.same_bank, a.holder_name,
                  a.holder_kind, a.checked_name, a.checked_at, a.updated_at, u.display_name AS updated_by_name
           FROM finance.payee_account a
           LEFT JOIN pharmacy.supplier s ON s.id = a.supplier_id
           LEFT JOIN finance.creditor c ON c.id = a.creditor_id
           JOIN iam.user_account u ON u.id = a.updated_by
           WHERE a.facility_id = $1
             AND ($2::uuid IS NULL OR a.supplier_id = $2)
             AND ($3::uuid IS NULL OR a.creditor_id = $3)
           ORDER BY 4"#,
        facility_id,
        supplier_id,
        creditor_id
    )
    .fetch_all(c)
    .await
}

pub struct NewPayeeAccount<'a> {
    pub facility_id: Uuid,
    pub supplier_id: Option<Uuid>,
    pub creditor_id: Option<Uuid>,
    pub bank_code: &'a str,
    pub bank_name: &'a str,
    pub account_no: &'a str,
    pub same_bank: bool,
    pub holder_name: &'a str,
    pub holder_kind: &'a str,
    pub by: Uuid,
}

/// Sets the account of a payee. What the bank said of another number is
/// forgotten.
pub async fn save_account(c: &mut PgConnection, a: &NewPayeeAccount<'_>) -> sqlx::Result<()> {
    let changed = sqlx::query!(
        "UPDATE finance.payee_account SET
             checked_name = CASE WHEN (bank_code, account_no) = ($4, $6) THEN checked_name END,
             checked_at = CASE WHEN (bank_code, account_no) = ($4, $6) THEN checked_at END,
             bank_code = $4, bank_name = $5, account_no = $6, holder_name = $7, holder_kind = $8,
             updated_at = now(), updated_by = $9, same_bank = $10
         WHERE facility_id = $1 AND supplier_id IS NOT DISTINCT FROM $2
           AND creditor_id IS NOT DISTINCT FROM $3",
        a.facility_id,
        a.supplier_id,
        a.creditor_id,
        a.bank_code,
        a.bank_name,
        a.account_no,
        a.holder_name,
        a.holder_kind,
        a.by,
        a.same_bank
    )
    .execute(&mut *c)
    .await?
    .rows_affected();
    if changed == 0 {
        sqlx::query!(
            "INSERT INTO finance.payee_account (id, facility_id, supplier_id, creditor_id,
                    bank_code, bank_name, account_no, holder_name, holder_kind, updated_by, same_bank)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)",
            Uuid::now_v7(),
            a.facility_id,
            a.supplier_id,
            a.creditor_id,
            a.bank_code,
            a.bank_name,
            a.account_no,
            a.holder_name,
            a.holder_kind,
            a.by,
            a.same_bank
        )
        .execute(c)
        .await?;
    }
    Ok(())
}

pub async fn account_checked(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Uuid,
    account_no: &str,
    name: &str,
) -> sqlx::Result<()> {
    sqlx::query!(
        "UPDATE finance.payee_account SET checked_name = $4, checked_at = now()
         WHERE facility_id = $1 AND id = $2 AND account_no = $3",
        facility_id,
        id,
        account_no,
        name
    )
    .execute(c)
    .await?;
    Ok(())
}

pub async fn payee_exists(
    c: &mut PgConnection,
    facility_id: Uuid,
    supplier_id: Option<Uuid>,
    creditor_id: Option<Uuid>,
) -> sqlx::Result<bool> {
    sqlx::query_scalar!(
        r#"SELECT (EXISTS (SELECT 1 FROM pharmacy.supplier WHERE facility_id = $1 AND id = $2)
                OR EXISTS (SELECT 1 FROM finance.creditor WHERE facility_id = $1 AND id = $3)) AS "yes!""#,
        facility_id,
        supplier_id,
        creditor_id
    )
    .fetch_one(c)
    .await
}

// ----- transfers ------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct BankTransferRow {
    pub id: Uuid,
    pub number: String,
    pub supplier_id: Option<Uuid>,
    pub creditor_id: Option<Uuid>,
    pub payee_name: String,
    pub bank_code: String,
    pub bank_name: String,
    pub account_no: String,
    pub holder_name: String,
    pub holder_kind: String,
    pub service: String,
    pub purpose: Option<String>,
    pub amount: Decimal,
    pub remark: String,
    pub account_id: Option<Uuid>,
    pub status: String,
    pub reference: String,
    pub bank_reference: Option<String>,
    pub error: Option<String>,
    pub requested_by: Uuid,
    pub requested_by_name: String,
    pub requested_at: OffsetDateTime,
    pub decided_by: Option<Uuid>,
    pub decided_by_name: Option<String>,
    pub decided_at: Option<OffsetDateTime>,
    pub decision_note: Option<String>,
    pub finished_at: Option<OffsetDateTime>,
    /// The name the bank gave for this account, if it was asked.
    pub checked_name: Option<String>,
    /// When the account of the payee was last changed, and by whom.
    pub account_changed_at: Option<OffsetDateTime>,
    pub account_changed_by_name: Option<String>,
}

pub async fn transfers(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Option<Uuid>,
    status: Option<&str>,
) -> sqlx::Result<Vec<BankTransferRow>> {
    sqlx::query_as!(
        BankTransferRow,
        r#"SELECT t.id, t.number, t.supplier_id, t.creditor_id,
                  coalesce(s.name, c.name, '') AS "payee_name!", t.bank_code, t.bank_name,
                  t.account_no, t.holder_name, t.holder_kind, t.service, t.purpose, t.amount,
                  t.remark, t.account_id, t.status, t.reference, t.bank_reference, t.error,
                  t.requested_by, r.display_name AS requested_by_name, t.requested_at,
                  t.decided_by, d.display_name AS "decided_by_name?", t.decided_at, t.decision_note,
                  t.finished_at, a.checked_name AS "checked_name?",
                  a.updated_at AS "account_changed_at?", w.display_name AS "account_changed_by_name?"
           FROM finance.bank_transfer t
           LEFT JOIN pharmacy.supplier s ON s.id = t.supplier_id
           LEFT JOIN finance.creditor c ON c.id = t.creditor_id
           JOIN iam.user_account r ON r.id = t.requested_by
           LEFT JOIN iam.user_account d ON d.id = t.decided_by
           LEFT JOIN finance.payee_account a ON a.facility_id = t.facility_id
               AND (a.supplier_id = t.supplier_id OR a.creditor_id = t.creditor_id)
               AND a.bank_code = t.bank_code AND a.account_no = t.account_no
           LEFT JOIN iam.user_account w ON w.id = a.updated_by
           WHERE t.facility_id = $1
             AND ($2::uuid IS NULL OR t.id = $2)
             AND ($3::text IS NULL OR t.status = $3)
           ORDER BY t.requested_at DESC
           LIMIT 300"#,
        facility_id,
        id,
        status
    )
    .fetch_all(c)
    .await
}

#[derive(Debug, Clone)]
pub struct BankTransferLineRow {
    pub transfer_id: Uuid,
    pub payable_id: Uuid,
    pub number: String,
    pub invoice_no: Option<String>,
    pub amount: Decimal,
}

pub async fn lines(
    c: &mut PgConnection,
    facility_id: Uuid,
    transfers: &[Uuid],
) -> sqlx::Result<Vec<BankTransferLineRow>> {
    sqlx::query_as!(
        BankTransferLineRow,
        "SELECT l.transfer_id, l.payable_id, p.number, p.invoice_no, l.amount
         FROM finance.bank_transfer_line l
         JOIN finance.payable p ON p.id = l.payable_id
         WHERE l.facility_id = $1 AND l.transfer_id = ANY($2)
         ORDER BY p.number",
        facility_id,
        transfers
    )
    .fetch_all(c)
    .await
}

pub struct NewBankTransfer<'a> {
    pub id: Uuid,
    pub facility_id: Uuid,
    pub number: &'a str,
    pub account: &'a PayeeAccountRow,
    pub service: &'a str,
    pub purpose: Option<&'a str>,
    pub amount: Decimal,
    pub remark: &'a str,
    pub account_id: Option<Uuid>,
    pub reference: &'a str,
    pub by: Uuid,
}

pub async fn insert(
    c: &mut PgConnection,
    t: &NewBankTransfer<'_>,
    lines: &[(Uuid, Decimal)],
) -> sqlx::Result<()> {
    let a = t.account;
    sqlx::query!(
        "INSERT INTO finance.bank_transfer (id, facility_id, number, supplier_id, creditor_id,
                bank_code, bank_name, account_no, holder_name, holder_kind, service, purpose,
                amount, remark, account_id, reference, requested_by)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16, $17)",
        t.id,
        t.facility_id,
        t.number,
        a.supplier_id,
        a.creditor_id,
        a.bank_code,
        a.bank_name,
        a.account_no,
        a.holder_name,
        a.holder_kind,
        t.service,
        t.purpose,
        t.amount,
        t.remark,
        t.account_id,
        t.reference,
        t.by
    )
    .execute(&mut *c)
    .await?;
    for (payable, amount) in lines {
        sqlx::query!(
            "INSERT INTO finance.bank_transfer_line (transfer_id, payable_id, facility_id, amount)
             VALUES ($1, $2, $3, $4)",
            t.id,
            payable,
            t.facility_id,
            amount
        )
        .execute(&mut *c)
        .await?;
    }
    Ok(())
}

/// What transfers under way take of these debts.
pub async fn on_the_way(
    c: &mut PgConnection,
    facility_id: Uuid,
    payables: &[Uuid],
) -> sqlx::Result<Decimal> {
    sqlx::query_scalar!(
        r#"SELECT coalesce(sum(l.amount), 0) AS "sum!"
           FROM finance.bank_transfer_line l
           JOIN finance.bank_transfer t ON t.id = l.transfer_id
           WHERE l.facility_id = $1 AND l.payable_id = ANY($2)
             AND t.status IN ('requested', 'sending')"#,
        facility_id,
        payables
    )
    .fetch_one(c)
    .await
}

/// Locks a transfer and gives its status.
pub async fn lock(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Uuid,
) -> sqlx::Result<Option<String>> {
    sqlx::query_scalar!(
        "SELECT status FROM finance.bank_transfer WHERE facility_id = $1 AND id = $2 FOR UPDATE",
        facility_id,
        id
    )
    .fetch_optional(c)
    .await
}

/// Someone said yes (`sending`) or no (`rejected`) to it.
pub async fn decide(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Uuid,
    status: &str,
    note: Option<&str>,
    by: Uuid,
) -> sqlx::Result<()> {
    sqlx::query!(
        "UPDATE finance.bank_transfer
         SET status = $3, decision_note = $4, decided_by = $5, decided_at = now()
         WHERE facility_id = $1 AND id = $2 AND status = 'requested'",
        facility_id,
        id,
        status,
        note,
        by
    )
    .execute(c)
    .await?;
    Ok(())
}

/// The bank said what became of it.
pub async fn finish(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Uuid,
    status: &str,
    bank_reference: Option<&str>,
    error: Option<&str>,
) -> sqlx::Result<()> {
    sqlx::query!(
        "UPDATE finance.bank_transfer
         SET status = $3, bank_reference = coalesce($4, bank_reference), error = $5,
             finished_at = now()
         WHERE facility_id = $1 AND id = $2 AND status = 'sending'",
        facility_id,
        id,
        status,
        bank_reference,
        error
    )
    .execute(c)
    .await?;
    Ok(())
}

/// Still under way; notes what is known.
pub async fn note(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Uuid,
    bank_reference: Option<&str>,
    error: Option<&str>,
) -> sqlx::Result<()> {
    sqlx::query!(
        "UPDATE finance.bank_transfer
         SET bank_reference = coalesce($3, bank_reference), error = $4
         WHERE facility_id = $1 AND id = $2 AND status = 'sending'",
        facility_id,
        id,
        bank_reference,
        error
    )
    .execute(c)
    .await?;
    Ok(())
}

/// Transfers of every facility that wait for the bank's word.
pub async fn unsettled(c: &mut PgConnection, limit: i64) -> sqlx::Result<Vec<(Uuid, Uuid)>> {
    let rows = sqlx::query!(
        "SELECT facility_id, id FROM finance.bank_transfer
         WHERE status = 'sending' AND decided_at < now() - interval '5 minutes'
         ORDER BY decided_at LIMIT $1",
        limit
    )
    .fetch_all(c)
    .await?;
    Ok(rows.into_iter().map(|r| (r.facility_id, r.id)).collect())
}
