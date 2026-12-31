// SPDX-License-Identifier: AGPL-3.0-or-later
//! Extra charges, deposits, guarantors, receivables and cashier shifts.

use rust_decimal::Decimal;
use sqlx::PgConnection;
use time::{Date, OffsetDateTime};
use uuid::Uuid;

/// The next number of a kind of document in a year; numbers are never reused.
pub async fn next_number(
    c: &mut PgConnection,
    facility_id: Uuid,
    kind: &str,
    year: i32,
) -> sqlx::Result<i32> {
    sqlx::query_scalar!(
        "INSERT INTO billing.document_counter (facility_id, kind, year, last_value)
         VALUES ($1, $2, $3, 1)
         ON CONFLICT (facility_id, kind, year) DO UPDATE
             SET last_value = billing.document_counter.last_value + 1
         RETURNING last_value",
        facility_id,
        kind,
        year
    )
    .fetch_one(c)
    .await
}

// ----- extra charges and discounts -------------------------------------------------

#[derive(Debug, Clone)]
pub struct AdjustmentRow {
    pub id: Uuid,
    pub kind: String,
    pub description: String,
    pub amount: Decimal,
    pub created_by_name: String,
    pub created_at: OffsetDateTime,
}

/// The charges and discounts in force for a visit, charges first.
pub async fn adjustments(
    c: &mut PgConnection,
    facility_id: Uuid,
    visit_id: Uuid,
) -> sqlx::Result<Vec<AdjustmentRow>> {
    sqlx::query_as!(
        AdjustmentRow,
        "SELECT a.id, a.kind, a.description, a.amount, u.display_name AS created_by_name,
                a.created_at
         FROM billing.adjustment a JOIN iam.user_account u ON u.id = a.created_by
         WHERE a.facility_id = $1 AND a.visit_id = $2 AND a.removed_at IS NULL
         ORDER BY a.kind DESC, a.created_at, a.id",
        facility_id,
        visit_id
    )
    .fetch_all(c)
    .await
}

pub struct NewAdjustment<'a> {
    pub id: Uuid,
    pub facility_id: Uuid,
    pub visit_id: Uuid,
    pub kind: &'a str,
    pub description: &'a str,
    pub amount: Decimal,
    pub created_by: Uuid,
}

pub async fn insert_adjustment(c: &mut PgConnection, a: &NewAdjustment<'_>) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO billing.adjustment (id, facility_id, visit_id, kind, description, amount,
                created_by)
         VALUES ($1, $2, $3, $4, $5, $6, $7)",
        a.id,
        a.facility_id,
        a.visit_id,
        a.kind,
        a.description,
        a.amount,
        a.created_by
    )
    .execute(c)
    .await?;
    Ok(())
}

pub async fn remove_adjustment(
    c: &mut PgConnection,
    facility_id: Uuid,
    visit_id: Uuid,
    id: Uuid,
    by: Uuid,
) -> sqlx::Result<bool> {
    let done = sqlx::query!(
        "UPDATE billing.adjustment SET removed_at = now(), removed_by = $4
         WHERE facility_id = $1 AND visit_id = $2 AND id = $3 AND removed_at IS NULL",
        facility_id,
        visit_id,
        id,
        by
    )
    .execute(c)
    .await?;
    Ok(done.rows_affected() == 1)
}

// ----- settings ---------------------------------------------------------------------

pub async fn invoice_note(c: &mut PgConnection, facility_id: Uuid) -> sqlx::Result<Option<String>> {
    Ok(sqlx::query_scalar!(
        "SELECT invoice_note FROM billing.setting WHERE facility_id = $1",
        facility_id
    )
    .fetch_optional(c)
    .await?
    .flatten())
}

pub async fn set_invoice_note(
    c: &mut PgConnection,
    facility_id: Uuid,
    note: Option<&str>,
) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO billing.setting (facility_id, invoice_note) VALUES ($1, $2)
         ON CONFLICT (facility_id) DO UPDATE SET invoice_note = EXCLUDED.invoice_note",
        facility_id,
        note
    )
    .execute(c)
    .await?;
    Ok(())
}

// ----- guarantors -------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct GuarantorRow {
    pub id: Uuid,
    pub facility_id: Uuid,
    pub kind: String,
    pub code: String,
    pub name: String,
    pub contact: Option<String>,
    pub phone: Option<String>,
    pub email: Option<String>,
    pub address: Option<String>,
    pub payment_days: i16,
    pub is_active: bool,
}

pub async fn guarantors(
    c: &mut PgConnection,
    facility_id: Uuid,
) -> sqlx::Result<Vec<GuarantorRow>> {
    sqlx::query_as!(
        GuarantorRow,
        "SELECT id, facility_id, kind, code, name, contact, phone, email, address, payment_days,
                is_active
         FROM billing.guarantor WHERE facility_id = $1 ORDER BY name, code",
        facility_id
    )
    .fetch_all(c)
    .await
}

pub async fn get_guarantor(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Uuid,
) -> sqlx::Result<Option<GuarantorRow>> {
    sqlx::query_as!(
        GuarantorRow,
        "SELECT id, facility_id, kind, code, name, contact, phone, email, address, payment_days,
                is_active
         FROM billing.guarantor WHERE facility_id = $1 AND id = $2",
        facility_id,
        id
    )
    .fetch_optional(c)
    .await
}

/// Adds a guarantor, or changes the one with this id.
pub async fn save_guarantor(c: &mut PgConnection, g: &GuarantorRow) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO billing.guarantor (id, facility_id, kind, code, name, contact, phone, email,
                address, payment_days, is_active)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)
         ON CONFLICT (id) DO UPDATE SET kind = EXCLUDED.kind, code = EXCLUDED.code,
                name = EXCLUDED.name, contact = EXCLUDED.contact, phone = EXCLUDED.phone,
                email = EXCLUDED.email, address = EXCLUDED.address,
                payment_days = EXCLUDED.payment_days, is_active = EXCLUDED.is_active",
        g.id,
        g.facility_id,
        g.kind,
        g.code,
        g.name,
        g.contact,
        g.phone,
        g.email,
        g.address,
        g.payment_days,
        g.is_active
    )
    .execute(c)
    .await?;
    Ok(())
}

// ----- deposits ---------------------------------------------------------------------

/// Keeps two counters from using one deposit at the same time, until the
/// end of the transaction.
pub async fn lock_deposit(c: &mut PgConnection, patient_id: Uuid) -> sqlx::Result<()> {
    sqlx::query!(
        "SELECT pg_advisory_xact_lock(hashtextextended('billing.deposit:' || $1::text, 0))",
        patient_id.to_string()
    )
    .execute(c)
    .await?;
    Ok(())
}

pub async fn deposit_balance(
    c: &mut PgConnection,
    facility_id: Uuid,
    patient_id: Uuid,
) -> sqlx::Result<Decimal> {
    sqlx::query_scalar!(
        r#"SELECT coalesce(sum(amount), 0) AS "balance!" FROM billing.deposit
           WHERE facility_id = $1 AND patient_id = $2"#,
        facility_id,
        patient_id
    )
    .fetch_one(c)
    .await
}

pub struct NewDeposit<'a> {
    pub id: Uuid,
    pub facility_id: Uuid,
    pub patient_id: Uuid,
    pub number: &'a str,
    pub kind: &'a str,
    /// Below zero when the deposit shrinks.
    pub amount: Decimal,
    pub method: Option<&'a str>,
    pub reference: Option<&'a str>,
    pub invoice_id: Option<Uuid>,
    pub note: Option<&'a str>,
    pub created_by: Uuid,
}

pub async fn insert_deposit(c: &mut PgConnection, d: &NewDeposit<'_>) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO billing.deposit (id, facility_id, patient_id, number, kind, amount, method,
                reference, invoice_id, note, created_by)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)",
        d.id,
        d.facility_id,
        d.patient_id,
        d.number,
        d.kind,
        d.amount,
        d.method,
        d.reference,
        d.invoice_id,
        d.note,
        d.created_by
    )
    .execute(c)
    .await?;
    Ok(())
}

#[derive(Debug, Clone)]
pub struct DepositRow {
    pub id: Uuid,
    pub number: String,
    pub patient_id: Uuid,
    pub mrn: String,
    pub patient_name: String,
    pub kind: String,
    pub amount: Decimal,
    pub method: Option<String>,
    pub reference: Option<String>,
    pub invoice_number: Option<String>,
    pub note: Option<String>,
    pub created_by_name: String,
    pub created_at: OffsetDateTime,
}

/// Deposits of one patient, or of a period, newest first.
pub async fn deposits(
    c: &mut PgConnection,
    facility_id: Uuid,
    patient_id: Option<Uuid>,
    from: Option<Date>,
    to: Option<Date>,
) -> sqlx::Result<Vec<DepositRow>> {
    sqlx::query_as!(
        DepositRow,
        r#"SELECT d.id, d.number, d.patient_id, p.mrn, p.full_name AS patient_name, d.kind,
                  d.amount, d.method, d.reference, i.number AS "invoice_number?", d.note,
                  u.display_name AS created_by_name, d.created_at
           FROM billing.deposit d
           JOIN patient.patient p ON p.id = d.patient_id
           JOIN iam.user_account u ON u.id = d.created_by
           LEFT JOIN billing.invoice i ON i.id = d.invoice_id
           WHERE d.facility_id = $1 AND ($2::uuid IS NULL OR d.patient_id = $2)
             AND ($3::date IS NULL OR d.created_at >= core.day_start($1, $3))
             AND ($4::date IS NULL OR d.created_at < core.day_start($1, $4::date + 1))
           ORDER BY d.created_at DESC, d.id DESC
           LIMIT 1000"#,
        facility_id,
        patient_id,
        from,
        to
    )
    .fetch_all(c)
    .await
}

#[derive(Debug, Clone)]
pub struct BalanceRow {
    pub patient_id: Uuid,
    pub mrn: String,
    pub patient_name: String,
    pub balance: Decimal,
}

/// Patients who have money on deposit.
pub async fn deposit_balances(
    c: &mut PgConnection,
    facility_id: Uuid,
) -> sqlx::Result<Vec<BalanceRow>> {
    sqlx::query_as!(
        BalanceRow,
        r#"SELECT p.id AS patient_id, p.mrn, p.full_name AS patient_name,
                  sum(d.amount) AS "balance!"
           FROM billing.deposit d JOIN patient.patient p ON p.id = d.patient_id
           WHERE d.facility_id = $1
           GROUP BY p.id, p.mrn, p.full_name
           HAVING sum(d.amount) <> 0
           ORDER BY p.full_name"#,
        facility_id
    )
    .fetch_all(c)
    .await
}

// ----- receivables --------------------------------------------------------------------

pub struct NewReceivable<'a> {
    pub id: Uuid,
    pub facility_id: Uuid,
    pub number: &'a str,
    pub kind: &'a str,
    pub debtor: &'a str,
    pub patient_id: Option<Uuid>,
    pub guarantor_id: Option<Uuid>,
    pub person_name: Option<&'a str>,
    pub invoice_id: Option<Uuid>,
    pub category: Option<&'a str>,
    pub description: &'a str,
    pub amount: Decimal,
    pub issued_on: Date,
    pub due_on: Date,
    pub created_by: Uuid,
}

pub async fn insert_receivable(c: &mut PgConnection, r: &NewReceivable<'_>) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO billing.receivable (id, facility_id, number, kind, debtor, patient_id,
                guarantor_id, person_name, invoice_id, category, description, amount, issued_on,
                due_on, created_by)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15)",
        r.id,
        r.facility_id,
        r.number,
        r.kind,
        r.debtor,
        r.patient_id,
        r.guarantor_id,
        r.person_name,
        r.invoice_id,
        r.category,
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
pub struct ReceivableRow {
    pub id: Uuid,
    pub number: String,
    pub kind: String,
    pub debtor: String,
    pub patient_id: Option<Uuid>,
    pub mrn: Option<String>,
    pub patient_name: Option<String>,
    pub guarantor_id: Option<Uuid>,
    pub guarantor_name: Option<String>,
    pub person_name: Option<String>,
    pub invoice_id: Option<Uuid>,
    pub invoice_number: Option<String>,
    pub collection_id: Option<Uuid>,
    pub collection_number: Option<String>,
    pub category: Option<String>,
    pub description: String,
    pub amount: Decimal,
    pub settled: Decimal,
    pub status: String,
    pub issued_on: Date,
    pub due_on: Date,
}

/// What to list; everything unset lists all.
#[derive(Debug, Clone, Default)]
pub struct ReceivableFilter<'a> {
    pub id: Option<Uuid>,
    pub collection_id: Option<Uuid>,
    pub invoice_id: Option<Uuid>,
    pub patient_id: Option<Uuid>,
    pub guarantor_id: Option<Uuid>,
    pub kind: Option<&'a str>,
    pub debtor: Option<&'a str>,
    pub status: Option<&'a str>,
    /// Days of issue.
    pub from: Option<Date>,
    pub to: Option<Date>,
}

pub async fn receivables(
    c: &mut PgConnection,
    facility_id: Uuid,
    f: &ReceivableFilter<'_>,
) -> sqlx::Result<Vec<ReceivableRow>> {
    sqlx::query_as!(
        ReceivableRow,
        r#"SELECT r.id, r.number, r.kind, r.debtor, r.patient_id, p.mrn AS "mrn?",
                  p.full_name AS "patient_name?", r.guarantor_id, g.name AS "guarantor_name?",
                  r.person_name, r.invoice_id, i.number AS "invoice_number?", r.collection_id,
                  k.number AS "collection_number?", r.category, r.description, r.amount, r.settled,
                  r.status, r.issued_on, r.due_on
           FROM billing.receivable r
           LEFT JOIN patient.patient p ON p.id = r.patient_id
           LEFT JOIN billing.guarantor g ON g.id = r.guarantor_id
           LEFT JOIN billing.invoice i ON i.id = r.invoice_id
           LEFT JOIN billing.collection k ON k.id = r.collection_id
           WHERE r.facility_id = $1 AND ($2::uuid IS NULL OR r.id = $2)
             AND ($3::uuid IS NULL OR r.collection_id = $3)
             AND ($4::uuid IS NULL OR r.invoice_id = $4)
             AND ($5::uuid IS NULL OR r.patient_id = $5)
             AND ($6::uuid IS NULL OR r.guarantor_id = $6)
             AND ($7::text IS NULL OR r.kind = $7)
             AND ($8::text IS NULL OR r.debtor = $8)
             AND ($9::text IS NULL OR r.status = $9)
             AND ($10::date IS NULL OR r.issued_on >= $10)
             AND ($11::date IS NULL OR r.issued_on <= $11)
           ORDER BY r.due_on, r.number
           LIMIT 2000"#,
        facility_id,
        f.id,
        f.collection_id,
        f.invoice_id,
        f.patient_id,
        f.guarantor_id,
        f.kind,
        f.debtor,
        f.status,
        f.from,
        f.to
    )
    .fetch_all(c)
    .await
}

/// Locks receivables until the end of the transaction, in one order.
pub async fn lock_receivables(
    c: &mut PgConnection,
    facility_id: Uuid,
    ids: &[Uuid],
) -> sqlx::Result<()> {
    sqlx::query!(
        "SELECT id FROM billing.receivable WHERE facility_id = $1 AND id = ANY($2)
         ORDER BY id FOR UPDATE",
        facility_id,
        ids
    )
    .fetch_all(c)
    .await?;
    Ok(())
}

/// Adds to what has been settled and closes the receivable once all is.
pub async fn settle_receivable(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Uuid,
    amount: Decimal,
) -> sqlx::Result<bool> {
    let done = sqlx::query!(
        "UPDATE billing.receivable SET settled = settled + $3,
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

/// Takes something off an open receivable that was not billed yet: it is
/// settled when nothing else is owed, and void when nothing is left of it.
pub async fn reduce_receivable(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Uuid,
    by: Decimal,
) -> sqlx::Result<bool> {
    let done = sqlx::query!(
        "UPDATE billing.receivable
         SET amount = CASE WHEN amount = $3 THEN amount ELSE amount - $3 END,
             status = CASE WHEN amount = $3 THEN 'void'
                           WHEN settled = amount - $3 THEN 'settled' ELSE 'open' END
         WHERE facility_id = $1 AND id = $2 AND status = 'open' AND collection_id IS NULL
           AND amount - settled >= $3",
        facility_id,
        id,
        by
    )
    .execute(c)
    .await?;
    Ok(done.rows_affected() == 1)
}

/// Cancels a receivable nothing was paid on yet.
pub async fn void_receivable(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Uuid,
) -> sqlx::Result<bool> {
    let done = sqlx::query!(
        "UPDATE billing.receivable SET status = 'void', collection_id = NULL
         WHERE facility_id = $1 AND id = $2 AND status = 'open' AND settled = 0",
        facility_id,
        id
    )
    .execute(c)
    .await?;
    Ok(done.rows_affected() == 1)
}

pub struct NewReceivablePayment<'a> {
    pub id: Uuid,
    pub facility_id: Uuid,
    pub receivable_id: Uuid,
    pub number: &'a str,
    pub paid_on: Date,
    pub method: Option<&'a str>,
    pub amount: Decimal,
    pub difference: Decimal,
    pub reference: Option<&'a str>,
    pub note: Option<&'a str>,
    pub received_by: Uuid,
}

pub async fn insert_receivable_payment(
    c: &mut PgConnection,
    p: &NewReceivablePayment<'_>,
) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO billing.receivable_payment (id, facility_id, receivable_id, number, paid_on,
                method, amount, difference, reference, note, received_by)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)",
        p.id,
        p.facility_id,
        p.receivable_id,
        p.number,
        p.paid_on,
        p.method,
        p.amount,
        p.difference,
        p.reference,
        p.note,
        p.received_by
    )
    .execute(c)
    .await?;
    Ok(())
}

#[derive(Debug, Clone)]
pub struct ReceivablePaymentRow {
    pub id: Uuid,
    pub number: String,
    pub paid_on: Date,
    pub method: Option<String>,
    pub amount: Decimal,
    pub difference: Decimal,
    pub reference: Option<String>,
    pub note: Option<String>,
    pub received_by_name: String,
}

pub async fn receivable_payments(
    c: &mut PgConnection,
    facility_id: Uuid,
    receivable_id: Uuid,
) -> sqlx::Result<Vec<ReceivablePaymentRow>> {
    sqlx::query_as!(
        ReceivablePaymentRow,
        "SELECT p.id, p.number, p.paid_on, p.method, p.amount, p.difference, p.reference, p.note,
                u.display_name AS received_by_name
         FROM billing.receivable_payment p JOIN iam.user_account u ON u.id = p.received_by
         WHERE p.facility_id = $1 AND p.receivable_id = $2
         ORDER BY p.created_at, p.id",
        facility_id,
        receivable_id
    )
    .fetch_all(c)
    .await
}

// ----- bills to guarantors --------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct CollectionRow {
    pub id: Uuid,
    pub number: String,
    pub debtor: String,
    pub guarantor_id: Option<Uuid>,
    pub guarantor_name: Option<String>,
    pub guarantor_address: Option<String>,
    pub status: String,
    pub issued_on: Date,
    pub due_on: Date,
    pub note: Option<String>,
    pub items: i64,
    pub amount: Decimal,
    pub settled: Decimal,
    pub created_by_name: String,
    pub approved_by_name: Option<String>,
    pub approved_at: Option<OffsetDateTime>,
}

pub struct NewCollection<'a> {
    pub id: Uuid,
    pub facility_id: Uuid,
    pub number: &'a str,
    pub debtor: &'a str,
    pub guarantor_id: Option<Uuid>,
    pub issued_on: Date,
    pub due_on: Date,
    pub note: Option<&'a str>,
    pub created_by: Uuid,
}

pub async fn insert_collection(c: &mut PgConnection, k: &NewCollection<'_>) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO billing.collection (id, facility_id, number, debtor, guarantor_id, issued_on,
                due_on, note, created_by)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)",
        k.id,
        k.facility_id,
        k.number,
        k.debtor,
        k.guarantor_id,
        k.issued_on,
        k.due_on,
        k.note,
        k.created_by
    )
    .execute(c)
    .await?;
    Ok(())
}

/// Puts open receivables that are on no bill yet on this one. Returns how
/// many it took.
pub async fn take_into_collection(
    c: &mut PgConnection,
    facility_id: Uuid,
    collection_id: Uuid,
    debtor: &str,
    guarantor_id: Option<Uuid>,
    ids: &[Uuid],
) -> sqlx::Result<u64> {
    let done = sqlx::query!(
        "UPDATE billing.receivable SET collection_id = $2
         WHERE facility_id = $1 AND id = ANY($5) AND status = 'open' AND collection_id IS NULL
           AND debtor = $3 AND guarantor_id IS NOT DISTINCT FROM $4",
        facility_id,
        collection_id,
        debtor,
        guarantor_id,
        ids
    )
    .execute(c)
    .await?;
    Ok(done.rows_affected())
}

pub async fn release_collection(
    c: &mut PgConnection,
    facility_id: Uuid,
    collection_id: Uuid,
) -> sqlx::Result<()> {
    sqlx::query!(
        "UPDATE billing.receivable SET collection_id = NULL
         WHERE facility_id = $1 AND collection_id = $2",
        facility_id,
        collection_id
    )
    .execute(c)
    .await?;
    Ok(())
}

pub async fn collections(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Option<Uuid>,
) -> sqlx::Result<Vec<CollectionRow>> {
    sqlx::query_as!(
        CollectionRow,
        r#"SELECT k.id, k.number, k.debtor, k.guarantor_id, g.name AS "guarantor_name?",
                  g.address AS "guarantor_address?", k.status, k.issued_on, k.due_on, k.note,
                  coalesce(r.items, 0) AS "items!", coalesce(r.amount, 0) AS "amount!",
                  coalesce(r.settled, 0) AS "settled!", u.display_name AS created_by_name,
                  a.display_name AS "approved_by_name?", k.approved_at
           FROM billing.collection k
           JOIN iam.user_account u ON u.id = k.created_by
           LEFT JOIN iam.user_account a ON a.id = k.approved_by
           LEFT JOIN billing.guarantor g ON g.id = k.guarantor_id
           LEFT JOIN LATERAL (SELECT count(*) AS items, sum(x.amount) AS amount,
                                     sum(x.settled) AS settled
                              FROM billing.receivable x WHERE x.collection_id = k.id) r ON true
           WHERE k.facility_id = $1 AND ($2::uuid IS NULL OR k.id = $2)
           ORDER BY k.issued_on DESC, k.number DESC
           LIMIT 500"#,
        facility_id,
        id
    )
    .fetch_all(c)
    .await
}

/// Moves a draft on; false when it is no draft any more.
pub async fn decide_collection(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Uuid,
    status: &str,
    by: Uuid,
) -> sqlx::Result<bool> {
    let done = sqlx::query!(
        "UPDATE billing.collection SET status = $3, approved_by = $4, approved_at = now()
         WHERE facility_id = $1 AND id = $2 AND status = 'draft'",
        facility_id,
        id,
        status,
        by
    )
    .execute(c)
    .await?;
    Ok(done.rows_affected() == 1)
}

// ----- shifts ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct ShiftRow {
    pub id: Uuid,
    pub user_id: Uuid,
    pub user_name: String,
    pub opened_at: OffsetDateTime,
    pub opening_cash: Decimal,
    pub closed_at: Option<OffsetDateTime>,
    pub expected_cash: Option<Decimal>,
    pub counted_cash: Option<Decimal>,
    pub note: Option<String>,
}

pub async fn open_shift(
    c: &mut PgConnection,
    id: Uuid,
    facility_id: Uuid,
    user_id: Uuid,
    opening_cash: Decimal,
) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO billing.shift (id, facility_id, user_id, opening_cash)
         VALUES ($1, $2, $3, $4)",
        id,
        facility_id,
        user_id,
        opening_cash
    )
    .execute(c)
    .await?;
    Ok(())
}

/// The open shift of a user, locked for change.
pub async fn current_shift(
    c: &mut PgConnection,
    facility_id: Uuid,
    user_id: Uuid,
) -> sqlx::Result<Option<ShiftRow>> {
    sqlx::query_as!(
        ShiftRow,
        "SELECT s.id, s.user_id, u.display_name AS user_name, s.opened_at, s.opening_cash,
                s.closed_at, s.expected_cash, s.counted_cash, s.note
         FROM billing.shift s JOIN iam.user_account u ON u.id = s.user_id
         WHERE s.facility_id = $1 AND s.user_id = $2 AND s.closed_at IS NULL
         FOR UPDATE OF s",
        facility_id,
        user_id
    )
    .fetch_optional(c)
    .await
}

/// Shifts opened in a period, of everyone or of one user, newest first.
pub async fn shifts(
    c: &mut PgConnection,
    facility_id: Uuid,
    user_id: Option<Uuid>,
    from: Date,
    to: Date,
) -> sqlx::Result<Vec<ShiftRow>> {
    sqlx::query_as!(
        ShiftRow,
        "SELECT s.id, s.user_id, u.display_name AS user_name, s.opened_at, s.opening_cash,
                s.closed_at, s.expected_cash, s.counted_cash, s.note
         FROM billing.shift s JOIN iam.user_account u ON u.id = s.user_id
         WHERE s.facility_id = $1 AND ($2::uuid IS NULL OR s.user_id = $2)
           AND s.opened_at >= core.day_start($1, $3)
           AND s.opened_at < core.day_start($1, $4::date + 1)
         ORDER BY s.opened_at DESC
         LIMIT 500",
        facility_id,
        user_id,
        from,
        to
    )
    .fetch_all(c)
    .await
}

pub async fn close_shift(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Uuid,
    closed_at: OffsetDateTime,
    expected: Decimal,
    counted: Decimal,
    note: Option<&str>,
) -> sqlx::Result<()> {
    sqlx::query!(
        "UPDATE billing.shift SET closed_at = $3, expected_cash = $4, counted_cash = $5, note = $6
         WHERE facility_id = $1 AND id = $2",
        facility_id,
        id,
        closed_at,
        expected,
        counted,
        note
    )
    .execute(c)
    .await?;
    Ok(())
}

#[derive(Debug, Clone)]
pub struct CashSumRow {
    pub source: String,
    pub method: String,
    pub count: i64,
    pub amount: Decimal,
}

/// What a user took and gave back between two moments. BPJS visits bring
/// no money to the counter and are left out.
pub async fn cash_between(
    c: &mut PgConnection,
    facility_id: Uuid,
    user_id: Uuid,
    from: OffsetDateTime,
    to: OffsetDateTime,
) -> sqlx::Result<Vec<CashSumRow>> {
    sqlx::query_as!(
        CashSumRow,
        r#"SELECT e.source AS "source!", e.method AS "method!", count(*) AS "count!",
                  sum(e.amount) AS "amount!"
           FROM billing.cash_event e
           WHERE e.facility_id = $1 AND e.user_id = $2 AND e.at >= $3 AND e.at < $4
             AND e.method <> 'bpjs'
           GROUP BY e.source, e.method ORDER BY e.method, e.source"#,
        facility_id,
        user_id,
        from,
        to
    )
    .fetch_all(c)
    .await
}
