// SPDX-License-Identifier: AGPL-3.0-or-later
//! Medical service fees: the shares of paid invoices and what was paid out
//! of them.

use rust_decimal::Decimal;
use sqlx::PgConnection;
use time::{Date, OffsetDateTime};
use uuid::Uuid;

pub struct NewFee {
    pub id: Uuid,
    pub line_id: Uuid,
    pub part: &'static str,
    pub employee_id: Option<Uuid>,
    pub amount: Decimal,
}

pub async fn insert(
    c: &mut PgConnection,
    facility_id: Uuid,
    invoice_id: Uuid,
    day: Date,
    fees: &[NewFee],
) -> sqlx::Result<()> {
    let ids: Vec<Uuid> = fees.iter().map(|f| f.id).collect();
    let lines: Vec<Uuid> = fees.iter().map(|f| f.line_id).collect();
    let parts: Vec<String> = fees.iter().map(|f| f.part.to_owned()).collect();
    let people: Vec<Option<Uuid>> = fees.iter().map(|f| f.employee_id).collect();
    let amounts: Vec<Decimal> = fees.iter().map(|f| f.amount).collect();
    sqlx::query!(
        "INSERT INTO billing.fee (id, facility_id, invoice_id, line_id, fee_date, part,
                employee_id, amount)
         SELECT f.id, $1, $2, f.line_id, $3, f.part, f.employee_id, f.amount
         FROM unnest($4::uuid[], $5::uuid[], $6::text[], $7::uuid[], $8::numeric[])
              AS f (id, line_id, part, employee_id, amount)",
        facility_id,
        invoice_id,
        day,
        &ids,
        &lines,
        &parts,
        &people as &[Option<Uuid>],
        &amounts
    )
    .execute(c)
    .await?;
    Ok(())
}

/// The fees of a voided invoice: those not paid out are dropped, and what
/// was paid out is taken back from the next payment.
pub async fn void_of_invoice(
    c: &mut PgConnection,
    facility_id: Uuid,
    invoice_id: Uuid,
    day: Date,
) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO billing.fee (id, facility_id, invoice_id, line_id, fee_date, part,
                employee_id, amount)
         SELECT gen_random_uuid(), facility_id, invoice_id, line_id, $3, part, employee_id, -amount
         FROM billing.fee
         WHERE facility_id = $1 AND invoice_id = $2 AND payment_id IS NOT NULL
           AND voided_at IS NULL",
        facility_id,
        invoice_id,
        day
    )
    .execute(&mut *c)
    .await?;
    sqlx::query!(
        "UPDATE billing.fee SET voided_at = now()
         WHERE facility_id = $1 AND invoice_id = $2 AND payment_id IS NULL AND amount > 0
           AND voided_at IS NULL",
        facility_id,
        invoice_id
    )
    .execute(c)
    .await?;
    Ok(())
}

#[derive(Debug, Clone)]
pub struct FeeRow {
    pub id: Uuid,
    pub fee_date: Date,
    pub part: String,
    pub employee_id: Option<Uuid>,
    pub employee_name: Option<String>,
    pub amount: Decimal,
    pub payment_number: Option<String>,
    pub invoice_number: String,
    pub description: String,
    pub quantity: Decimal,
    pub line_amount: Decimal,
    pub unit_name: String,
    pub mrn: String,
    pub patient_name: String,
    pub payer: String,
}

#[derive(Debug, Default, Clone, Copy)]
pub struct FeeFilter<'a> {
    pub from: Option<Date>,
    pub to: Option<Date>,
    pub part: Option<&'a str>,
    pub employee_id: Option<Uuid>,
    pub payment_id: Option<Uuid>,
    /// Personal shares that name nobody.
    pub nameless: bool,
    pub unpaid: bool,
}

/// Personal shares, the oldest first.
pub async fn list(
    c: &mut PgConnection,
    facility_id: Uuid,
    f: &FeeFilter<'_>,
    limit: i64,
) -> sqlx::Result<Vec<FeeRow>> {
    sqlx::query_as!(
        FeeRow,
        r#"SELECT x.id, x.fee_date, x.part, x.employee_id, e.full_name AS "employee_name?",
                  x.amount, y.number AS "payment_number?", i.number AS invoice_number,
                  l.description, l.quantity, l.amount AS line_amount, u.name AS unit_name, p.mrn,
                  p.full_name AS patient_name, v.payer
           FROM billing.fee x
           JOIN billing.invoice_line l ON l.id = x.line_id
           JOIN billing.invoice i ON i.id = x.invoice_id
           JOIN visit.visit v ON v.id = i.visit_id
           JOIN core.unit u ON u.id = v.unit_id
           JOIN patient.patient p ON p.id = i.patient_id
           LEFT JOIN core.employee e ON e.id = x.employee_id
           LEFT JOIN finance.fee_payment y ON y.id = x.payment_id
           WHERE x.facility_id = $1 AND x.voided_at IS NULL
             AND x.part IN ('doctor', 'nurse', 'anaesthetist', 'referral')
             AND ($2::date IS NULL OR x.fee_date >= $2) AND ($3::date IS NULL OR x.fee_date <= $3)
             AND ($4::text IS NULL OR x.part = $4)
             AND ($5::uuid IS NULL OR x.employee_id = $5)
             AND ($6::uuid IS NULL OR x.payment_id = $6)
             AND (NOT $7 OR x.employee_id IS NULL) AND (NOT $8 OR x.payment_id IS NULL)
           ORDER BY x.fee_date, i.number, l.position, x.part, x.id
           LIMIT $9"#,
        facility_id,
        f.from,
        f.to,
        f.part,
        f.employee_id,
        f.payment_id,
        f.nameless,
        f.unpaid,
        limit
    )
    .fetch_all(c)
    .await
}

#[derive(Debug, Clone)]
pub struct EarnedRow {
    pub employee_id: Option<Uuid>,
    pub employee_name: Option<String>,
    pub doctor: Decimal,
    pub nurse: Decimal,
    pub anaesthetist: Decimal,
    pub referral: Decimal,
    pub total: Decimal,
    pub unpaid: Decimal,
}

/// What each person earned in a period, and what of it is still unpaid.
pub async fn earned(
    c: &mut PgConnection,
    facility_id: Uuid,
    from: Date,
    to: Date,
) -> sqlx::Result<Vec<EarnedRow>> {
    sqlx::query_as!(
        EarnedRow,
        r#"SELECT x.employee_id, e.full_name AS "employee_name?",
                  coalesce(sum(x.amount) FILTER (WHERE x.part = 'doctor'), 0) AS "doctor!",
                  coalesce(sum(x.amount) FILTER (WHERE x.part = 'nurse'), 0) AS "nurse!",
                  coalesce(sum(x.amount) FILTER (WHERE x.part = 'anaesthetist'), 0)
                      AS "anaesthetist!",
                  coalesce(sum(x.amount) FILTER (WHERE x.part = 'referral'), 0) AS "referral!",
                  sum(x.amount) AS "total!",
                  coalesce(sum(x.amount) FILTER (WHERE x.payment_id IS NULL), 0) AS "unpaid!"
           FROM billing.fee x LEFT JOIN core.employee e ON e.id = x.employee_id
           WHERE x.facility_id = $1 AND x.voided_at IS NULL AND x.fee_date BETWEEN $2 AND $3
             AND x.part IN ('doctor', 'nurse', 'anaesthetist', 'referral')
           GROUP BY x.employee_id, e.full_name
           ORDER BY e.full_name NULLS FIRST"#,
        facility_id,
        from,
        to
    )
    .fetch_all(c)
    .await
}

/// Names who earned an unpaid personal share.
pub async fn assign(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Uuid,
    employee_id: Uuid,
) -> sqlx::Result<bool> {
    let done = sqlx::query!(
        "UPDATE billing.fee SET employee_id = $3
         WHERE facility_id = $1 AND id = $2 AND payment_id IS NULL AND voided_at IS NULL
           AND amount > 0 AND part IN ('doctor', 'nurse', 'anaesthetist', 'referral')",
        facility_id,
        id,
        employee_id
    )
    .execute(c)
    .await?;
    Ok(done.rows_affected() == 1)
}

/// The unpaid shares of a person in a period, locked: ids and their sum.
pub async fn lock_unpaid(
    c: &mut PgConnection,
    facility_id: Uuid,
    employee_id: Uuid,
    from: Date,
    to: Date,
) -> sqlx::Result<(Vec<Uuid>, Decimal)> {
    let rows = sqlx::query!(
        "SELECT id, amount FROM billing.fee
         WHERE facility_id = $1 AND employee_id = $2 AND fee_date BETWEEN $3 AND $4
           AND payment_id IS NULL AND voided_at IS NULL
         ORDER BY id FOR UPDATE",
        facility_id,
        employee_id,
        from,
        to
    )
    .fetch_all(c)
    .await?;
    let sum = rows.iter().map(|r| r.amount).sum();
    Ok((rows.into_iter().map(|r| r.id).collect(), sum))
}

pub async fn mark_paid(
    c: &mut PgConnection,
    facility_id: Uuid,
    ids: &[Uuid],
    payment_id: Uuid,
) -> sqlx::Result<()> {
    sqlx::query!(
        "UPDATE billing.fee SET payment_id = $3 WHERE facility_id = $1 AND id = ANY($2)",
        facility_id,
        ids,
        payment_id
    )
    .execute(c)
    .await?;
    Ok(())
}

// ----- payments -------------------------------------------------------------------------

pub struct NewFeePayment<'a> {
    pub id: Uuid,
    pub facility_id: Uuid,
    pub number: &'a str,
    pub employee_id: Uuid,
    pub period: (Date, Date),
    pub paid_on: Date,
    pub gross: Decimal,
    pub tax: Decimal,
    pub method: &'a str,
    pub account_id: Option<Uuid>,
    pub reference: Option<&'a str>,
    pub note: Option<&'a str>,
    pub paid_by: Uuid,
}

pub async fn insert_payment(c: &mut PgConnection, r: &NewFeePayment<'_>) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO finance.fee_payment (id, facility_id, number, employee_id, period_from,
                period_to, paid_on, gross, tax, method, account_id, reference, note, paid_by)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14)",
        r.id,
        r.facility_id,
        r.number,
        r.employee_id,
        r.period.0,
        r.period.1,
        r.paid_on,
        r.gross,
        r.tax,
        r.method,
        r.account_id,
        r.reference,
        r.note,
        r.paid_by
    )
    .execute(c)
    .await?;
    Ok(())
}

#[derive(Debug, Clone)]
pub struct FeePaymentRow {
    pub id: Uuid,
    pub number: String,
    pub employee_id: Uuid,
    pub employee_name: String,
    pub period_from: Date,
    pub period_to: Date,
    pub paid_on: Date,
    pub gross: Decimal,
    pub tax: Decimal,
    pub method: String,
    pub account_name: Option<String>,
    pub reference: Option<String>,
    pub note: Option<String>,
    pub paid_by_name: String,
    pub created_at: OffsetDateTime,
    pub voided_at: Option<OffsetDateTime>,
    pub void_reason: Option<String>,
}

/// One payment, or those of a period, newest first.
pub async fn payments(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Option<Uuid>,
    days: Option<(Date, Date)>,
) -> sqlx::Result<Vec<FeePaymentRow>> {
    sqlx::query_as!(
        FeePaymentRow,
        r#"SELECT y.id, y.number, y.employee_id, e.full_name AS employee_name, y.period_from,
                  y.period_to, y.paid_on, y.gross, y.tax, y.method, a.name AS "account_name?",
                  y.reference, y.note, u.display_name AS paid_by_name, y.created_at, y.voided_at,
                  y.void_reason
           FROM finance.fee_payment y
           JOIN core.employee e ON e.id = y.employee_id
           JOIN iam.user_account u ON u.id = y.paid_by
           LEFT JOIN finance.account a ON a.id = y.account_id
           WHERE y.facility_id = $1 AND ($2::uuid IS NULL OR y.id = $2)
             AND ($3::date IS NULL OR y.paid_on >= $3) AND ($4::date IS NULL OR y.paid_on <= $4)
           ORDER BY y.paid_on DESC, y.number DESC
           LIMIT 2000"#,
        facility_id,
        id,
        days.map(|d| d.0),
        days.map(|d| d.1)
    )
    .fetch_all(c)
    .await
}

/// Cancels a payment; its shares are unpaid again.
pub async fn void_payment(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Uuid,
    by: Uuid,
    reason: &str,
) -> sqlx::Result<bool> {
    let done = sqlx::query!(
        "UPDATE finance.fee_payment SET voided_at = now(), voided_by = $3, void_reason = $4
         WHERE facility_id = $1 AND id = $2 AND voided_at IS NULL",
        facility_id,
        id,
        by,
        reason
    )
    .execute(&mut *c)
    .await?;
    if done.rows_affected() == 0 {
        return Ok(false);
    }
    sqlx::query!(
        "UPDATE billing.fee SET payment_id = NULL WHERE facility_id = $1 AND payment_id = $2",
        facility_id,
        id
    )
    .execute(c)
    .await?;
    Ok(true)
}
