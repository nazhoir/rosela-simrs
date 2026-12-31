// SPDX-License-Identifier: AGPL-3.0-or-later
//! What the facility owes: creditors, debts, payments and the invoices
//! suppliers handed in.

use rust_decimal::Decimal;
use sqlx::PgConnection;
use time::{Date, OffsetDateTime};
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct CreditorRow {
    pub id: Uuid,
    pub facility_id: Uuid,
    pub code: String,
    pub name: String,
    pub phone: Option<String>,
    pub address: Option<String>,
    pub is_active: bool,
}

pub async fn creditors(c: &mut PgConnection, facility_id: Uuid) -> sqlx::Result<Vec<CreditorRow>> {
    sqlx::query_as!(
        CreditorRow,
        "SELECT id, facility_id, code, name, phone, address, is_active
         FROM finance.creditor WHERE facility_id = $1 ORDER BY name",
        facility_id
    )
    .fetch_all(c)
    .await
}

/// Adds a creditor, or changes the one with this id.
pub async fn save_creditor(c: &mut PgConnection, r: &CreditorRow) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO finance.creditor (id, facility_id, code, name, phone, address, is_active)
         VALUES ($1, $2, $3, $4, $5, $6, $7)
         ON CONFLICT (id) DO UPDATE SET code = EXCLUDED.code, name = EXCLUDED.name,
             phone = EXCLUDED.phone, address = EXCLUDED.address, is_active = EXCLUDED.is_active",
        r.id,
        r.facility_id,
        r.code,
        r.name,
        r.phone,
        r.address,
        r.is_active
    )
    .execute(c)
    .await?;
    Ok(())
}

// ----- debts ----------------------------------------------------------------------------

pub struct NewPayable<'a> {
    pub id: Uuid,
    pub facility_id: Uuid,
    pub number: &'a str,
    pub kind: &'a str,
    pub domain: Option<&'a str>,
    pub supplier_id: Option<Uuid>,
    pub creditor_id: Option<Uuid>,
    pub account_id: Option<Uuid>,
    pub receipt_id: Option<Uuid>,
    pub document_id: Option<Uuid>,
    pub invoice_no: Option<&'a str>,
    pub description: &'a str,
    pub amount: Decimal,
    pub issued_on: Date,
    pub due_on: Date,
    pub created_by: Uuid,
}

pub async fn insert_payable(c: &mut PgConnection, r: &NewPayable<'_>) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO finance.payable (id, facility_id, number, kind, domain, supplier_id, creditor_id,
                account_id, receipt_id, document_id, invoice_no, description, amount, issued_on, due_on,
                created_by)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16)",
        r.id,
        r.facility_id,
        r.number,
        r.kind,
        r.domain,
        r.supplier_id,
        r.creditor_id,
        r.account_id,
        r.receipt_id,
        r.document_id,
        r.invoice_no,
        r.description,
        r.amount,
        r.issued_on,
        r.due_on,
        r.created_by
    )
    .execute(c)
    .await?;
    Ok(())
}

#[derive(Debug, Clone)]
pub struct PayableRow {
    pub id: Uuid,
    pub number: String,
    pub kind: String,
    pub domain: Option<String>,
    pub supplier_id: Option<Uuid>,
    pub creditor_id: Option<Uuid>,
    pub account_id: Option<Uuid>,
    pub owed_to: String,
    pub receipt_number: Option<String>,
    pub lodging_id: Option<Uuid>,
    pub lodging_number: Option<String>,
    pub lodging_status: Option<String>,
    pub invoice_no: Option<String>,
    pub description: String,
    pub amount: Decimal,
    pub settled: Decimal,
    pub status: String,
    pub issued_on: Date,
    pub due_on: Date,
}

/// What to list; everything unset lists all.
#[derive(Debug, Clone, Default)]
pub struct PayableFilter<'a> {
    pub ids: Option<&'a [Uuid]>,
    pub lodging_id: Option<Uuid>,
    pub supplier_id: Option<Uuid>,
    pub creditor_id: Option<Uuid>,
    pub kind: Option<&'a str>,
    pub domain: Option<&'a str>,
    pub status: Option<&'a str>,
    /// Days of issue.
    pub from: Option<Date>,
    pub to: Option<Date>,
}

pub async fn payables(
    c: &mut PgConnection,
    facility_id: Uuid,
    f: &PayableFilter<'_>,
) -> sqlx::Result<Vec<PayableRow>> {
    sqlx::query_as!(
        PayableRow,
        r#"SELECT y.id, y.number, y.kind, y.domain, y.supplier_id, y.creditor_id,
                  y.account_id, coalesce(s.name, k.name) AS "owed_to!",
                  coalesce(r.number, d.number) AS receipt_number, y.lodging_id,
                  l.number AS "lodging_number?", l.status AS "lodging_status?", y.invoice_no,
                  y.description, y.amount, y.settled, y.status, y.issued_on, y.due_on
           FROM finance.payable y
           LEFT JOIN pharmacy.supplier s ON s.id = y.supplier_id
           LEFT JOIN finance.creditor k ON k.id = y.creditor_id
           LEFT JOIN pharmacy.receipt r ON r.id = y.receipt_id
           LEFT JOIN supply.document d ON d.id = y.document_id
           LEFT JOIN finance.lodging l ON l.id = y.lodging_id
           WHERE y.facility_id = $1 AND ($2::uuid[] IS NULL OR y.id = ANY($2))
             AND ($3::uuid IS NULL OR y.lodging_id = $3)
             AND ($4::uuid IS NULL OR y.supplier_id = $4)
             AND ($5::uuid IS NULL OR y.creditor_id = $5)
             AND ($6::text IS NULL OR y.kind = $6)
             AND ($7::text IS NULL OR y.domain = $7)
             AND ($8::text IS NULL OR y.status = $8)
             AND ($9::date IS NULL OR y.issued_on >= $9)
             AND ($10::date IS NULL OR y.issued_on <= $10)
           ORDER BY y.due_on, y.number
           LIMIT 2000"#,
        facility_id,
        f.ids,
        f.lodging_id,
        f.supplier_id,
        f.creditor_id,
        f.kind,
        f.domain,
        f.status,
        f.from,
        f.to
    )
    .fetch_all(c)
    .await
}

/// The debt that follows a receipt of the pharmacy store.
pub async fn payable_of_receipt(
    c: &mut PgConnection,
    facility_id: Uuid,
    receipt_id: Uuid,
) -> sqlx::Result<Option<Uuid>> {
    sqlx::query_scalar!(
        "SELECT id FROM finance.payable WHERE facility_id = $1 AND receipt_id = $2",
        facility_id,
        receipt_id
    )
    .fetch_optional(c)
    .await
}

/// Locks debts until the end of the transaction, in one order.
pub async fn lock_payables(
    c: &mut PgConnection,
    facility_id: Uuid,
    ids: &[Uuid],
) -> sqlx::Result<()> {
    sqlx::query!(
        "SELECT id FROM finance.payable WHERE facility_id = $1 AND id = ANY($2)
         ORDER BY id FOR UPDATE",
        facility_id,
        ids
    )
    .fetch_all(c)
    .await?;
    Ok(())
}

pub struct PayableChange<'a> {
    pub id: Uuid,
    pub facility_id: Uuid,
    pub invoice_no: Option<&'a str>,
    pub amount: Decimal,
    pub due_on: Date,
    pub status: &'a str,
}

pub async fn update_payable(c: &mut PgConnection, r: &PayableChange<'_>) -> sqlx::Result<bool> {
    let done = sqlx::query!(
        "UPDATE finance.payable SET invoice_no = $3, amount = $4, due_on = $5, status = $6
         WHERE facility_id = $1 AND id = $2 AND status = 'open'",
        r.facility_id,
        r.id,
        r.invoice_no,
        r.amount,
        r.due_on,
        r.status
    )
    .execute(c)
    .await?;
    Ok(done.rows_affected() == 1)
}

/// Adds to what has been settled and closes the debt once all is.
pub async fn settle_payable(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Uuid,
    amount: Decimal,
) -> sqlx::Result<bool> {
    let done = sqlx::query!(
        "UPDATE finance.payable SET settled = settled + $3,
                status = CASE WHEN settled + $3 = amount THEN 'settled' ELSE 'open' END
         WHERE facility_id = $1 AND id = $2 AND status = 'open' AND settled + $3 <= amount",
        facility_id,
        id,
        amount
    )
    .execute(c)
    .await?;
    Ok(done.rows_affected() == 1)
}

// ----- payments -------------------------------------------------------------------------

pub struct NewPayablePayment<'a> {
    pub id: Uuid,
    pub facility_id: Uuid,
    pub payable_id: Uuid,
    pub number: &'a str,
    pub paid_on: Date,
    pub method: &'a str,
    pub account_id: Option<Uuid>,
    pub amount: Decimal,
    pub deduction: Decimal,
    pub reference: Option<&'a str>,
    pub note: Option<&'a str>,
    pub paid_by: Uuid,
}

pub async fn insert_payment(c: &mut PgConnection, r: &NewPayablePayment<'_>) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO finance.payable_payment (id, facility_id, payable_id, number, paid_on, method,
                account_id, amount, deduction, reference, note, paid_by)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12)",
        r.id,
        r.facility_id,
        r.payable_id,
        r.number,
        r.paid_on,
        r.method,
        r.account_id,
        r.amount,
        r.deduction,
        r.reference,
        r.note,
        r.paid_by
    )
    .execute(c)
    .await?;
    Ok(())
}

#[derive(Debug, Clone)]
pub struct PayablePaymentRow {
    pub id: Uuid,
    pub payable_id: Uuid,
    pub payable_number: String,
    pub invoice_no: Option<String>,
    pub owed_to: String,
    pub number: String,
    pub paid_on: Date,
    pub method: String,
    pub account_name: Option<String>,
    pub amount: Decimal,
    pub deduction: Decimal,
    pub reference: Option<String>,
    pub note: Option<String>,
    pub paid_by_name: String,
    pub created_at: OffsetDateTime,
}

/// Payments of one debt, or those of a period, newest first.
pub async fn payments(
    c: &mut PgConnection,
    facility_id: Uuid,
    payable_id: Option<Uuid>,
    days: Option<(Date, Date)>,
) -> sqlx::Result<Vec<PayablePaymentRow>> {
    sqlx::query_as!(
        PayablePaymentRow,
        r#"SELECT m.id, m.payable_id, y.number AS payable_number, y.invoice_no,
                  coalesce(s.name, k.name) AS "owed_to!", m.number, m.paid_on, m.method,
                  a.name AS "account_name?", m.amount, m.deduction, m.reference, m.note,
                  u.display_name AS paid_by_name, m.created_at
           FROM finance.payable_payment m
           JOIN finance.payable y ON y.id = m.payable_id
           JOIN iam.user_account u ON u.id = m.paid_by
           LEFT JOIN pharmacy.supplier s ON s.id = y.supplier_id
           LEFT JOIN finance.creditor k ON k.id = y.creditor_id
           LEFT JOIN finance.account a ON a.id = m.account_id
           WHERE m.facility_id = $1 AND ($2::uuid IS NULL OR m.payable_id = $2)
             AND ($3::date IS NULL OR m.paid_on >= $3) AND ($4::date IS NULL OR m.paid_on <= $4)
           ORDER BY m.paid_on DESC, m.number DESC, y.number
           LIMIT 2000"#,
        facility_id,
        payable_id,
        days.map(|d| d.0),
        days.map(|d| d.1)
    )
    .fetch_all(c)
    .await
}

// ----- invoices handed in ---------------------------------------------------------------

pub struct NewLodging<'a> {
    pub id: Uuid,
    pub facility_id: Uuid,
    pub number: &'a str,
    pub supplier_id: Uuid,
    pub lodged_on: Date,
    pub handed_by: &'a str,
    pub note: Option<&'a str>,
    pub created_by: Uuid,
}

pub async fn insert_lodging(c: &mut PgConnection, r: &NewLodging<'_>) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO finance.lodging (id, facility_id, number, supplier_id, lodged_on, handed_by,
                note, created_by)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
        r.id,
        r.facility_id,
        r.number,
        r.supplier_id,
        r.lodged_on,
        r.handed_by,
        r.note,
        r.created_by
    )
    .execute(c)
    .await?;
    Ok(())
}

/// Puts open debts to one supplier that were not handed in yet on a hand-in;
/// returns how many.
pub async fn take_into_lodging(
    c: &mut PgConnection,
    facility_id: Uuid,
    lodging_id: Uuid,
    supplier_id: Uuid,
    ids: &[Uuid],
) -> sqlx::Result<u64> {
    let done = sqlx::query!(
        "UPDATE finance.payable SET lodging_id = $2
         WHERE facility_id = $1 AND supplier_id = $3 AND id = ANY($4) AND status = 'open'
           AND lodging_id IS NULL",
        facility_id,
        lodging_id,
        supplier_id,
        ids
    )
    .execute(c)
    .await?;
    Ok(done.rows_affected())
}

pub async fn release_lodging(c: &mut PgConnection, lodging_id: Uuid) -> sqlx::Result<()> {
    sqlx::query!(
        "UPDATE finance.payable SET lodging_id = NULL WHERE lodging_id = $1",
        lodging_id
    )
    .execute(c)
    .await?;
    Ok(())
}

#[derive(Debug, Clone)]
pub struct LodgingRow {
    pub id: Uuid,
    pub number: String,
    pub supplier_id: Uuid,
    pub supplier_name: String,
    pub lodged_on: Date,
    pub handed_by: String,
    pub note: Option<String>,
    pub status: String,
    pub items: i64,
    pub amount: Decimal,
    pub created_by_name: String,
    pub decided_by_name: Option<String>,
    pub decided_at: Option<OffsetDateTime>,
    pub decision_note: Option<String>,
}

/// One hand-in, or the newest ones.
pub async fn lodgings(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Option<Uuid>,
) -> sqlx::Result<Vec<LodgingRow>> {
    sqlx::query_as!(
        LodgingRow,
        r#"SELECT l.id, l.number, l.supplier_id, s.name AS supplier_name, l.lodged_on, l.handed_by,
                  l.note, l.status,
                  (SELECT count(*) FROM finance.payable y WHERE y.lodging_id = l.id) AS "items!",
                  (SELECT coalesce(sum(y.amount), 0) FROM finance.payable y
                   WHERE y.lodging_id = l.id) AS "amount!",
                  u.display_name AS created_by_name, d.display_name AS "decided_by_name?",
                  l.decided_at, l.decision_note
           FROM finance.lodging l
           JOIN pharmacy.supplier s ON s.id = l.supplier_id
           JOIN iam.user_account u ON u.id = l.created_by
           LEFT JOIN iam.user_account d ON d.id = l.decided_by
           WHERE l.facility_id = $1 AND ($2::uuid IS NULL OR l.id = $2)
           ORDER BY l.lodged_on DESC, l.number DESC
           LIMIT 500"#,
        facility_id,
        id
    )
    .fetch_all(c)
    .await
}

pub async fn decide_lodging(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Uuid,
    status: &str,
    note: Option<&str>,
    by: Uuid,
) -> sqlx::Result<bool> {
    let done = sqlx::query!(
        "UPDATE finance.lodging SET status = $3, decision_note = $4, decided_by = $5,
                decided_at = now()
         WHERE facility_id = $1 AND id = $2 AND status = 'lodged'",
        facility_id,
        id,
        status,
        note,
        by
    )
    .execute(c)
    .await?;
    Ok(done.rows_affected() == 1)
}
