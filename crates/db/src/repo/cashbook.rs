// SPDX-License-Identifier: AGPL-3.0-or-later
//! The daily cash book with its categories, and requests for a budget.

use rust_decimal::Decimal;
use sqlx::PgConnection;
use time::{Date, OffsetDateTime};
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct CategoryRow {
    pub id: Uuid,
    pub facility_id: Uuid,
    pub kind: String,
    pub code: String,
    pub name: String,
    pub account_id: Uuid,
    pub is_active: bool,
}

pub async fn categories(c: &mut PgConnection, facility_id: Uuid) -> sqlx::Result<Vec<CategoryRow>> {
    sqlx::query_as!(
        CategoryRow,
        "SELECT id, facility_id, kind, code, name, account_id, is_active
         FROM finance.cash_category WHERE facility_id = $1 ORDER BY kind, name",
        facility_id
    )
    .fetch_all(c)
    .await
}

/// Adds a category, or changes the one with this id; its kind stays.
pub async fn save_category(c: &mut PgConnection, r: &CategoryRow) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO finance.cash_category (id, facility_id, kind, code, name, account_id, is_active)
         VALUES ($1, $2, $3, $4, $5, $6, $7)
         ON CONFLICT (id) DO UPDATE SET code = EXCLUDED.code, name = EXCLUDED.name,
             account_id = EXCLUDED.account_id, is_active = EXCLUDED.is_active",
        r.id,
        r.facility_id,
        r.kind,
        r.code,
        r.name,
        r.account_id,
        r.is_active
    )
    .execute(c)
    .await?;
    Ok(())
}

pub struct NewCashEntry<'a> {
    pub id: Uuid,
    pub facility_id: Uuid,
    pub number: &'a str,
    pub kind: &'a str,
    pub category_id: Uuid,
    pub entry_date: Date,
    pub amount: Decimal,
    pub method: &'a str,
    pub account_id: Option<Uuid>,
    pub party: Option<&'a str>,
    pub description: &'a str,
    pub reference: Option<&'a str>,
    pub request_id: Option<Uuid>,
    pub created_by: Uuid,
}

pub async fn insert_entry(c: &mut PgConnection, r: &NewCashEntry<'_>) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO finance.cash_entry (id, facility_id, number, kind, category_id, entry_date,
                amount, method, account_id, party, description, reference, request_id, created_by)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14)",
        r.id,
        r.facility_id,
        r.number,
        r.kind,
        r.category_id,
        r.entry_date,
        r.amount,
        r.method,
        r.account_id,
        r.party,
        r.description,
        r.reference,
        r.request_id,
        r.created_by
    )
    .execute(c)
    .await?;
    Ok(())
}

#[derive(Debug, Clone)]
pub struct CashEntryRow {
    pub id: Uuid,
    pub number: String,
    pub kind: String,
    pub category_id: Uuid,
    pub category_name: String,
    pub entry_date: Date,
    pub amount: Decimal,
    pub method: String,
    pub account_id: Option<Uuid>,
    pub account_name: Option<String>,
    pub party: Option<String>,
    pub description: String,
    pub reference: Option<String>,
    pub request_id: Option<Uuid>,
    pub request_number: Option<String>,
    pub created_by_name: String,
    pub created_at: OffsetDateTime,
    pub voided_at: Option<OffsetDateTime>,
    pub void_reason: Option<String>,
}

/// One entry, or those of a period, newest first.
pub async fn entries(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Option<Uuid>,
    days: Option<(Date, Date)>,
) -> sqlx::Result<Vec<CashEntryRow>> {
    sqlx::query_as!(
        CashEntryRow,
        r#"SELECT e.id, e.number, e.kind, e.category_id, k.name AS category_name, e.entry_date,
                  e.amount, e.method, e.account_id, a.name AS "account_name?", e.party,
                  e.description, e.reference, e.request_id, q.number AS "request_number?",
                  u.display_name AS created_by_name, e.created_at, e.voided_at, e.void_reason
           FROM finance.cash_entry e
           JOIN finance.cash_category k ON k.id = e.category_id
           JOIN iam.user_account u ON u.id = e.created_by
           LEFT JOIN finance.account a ON a.id = e.account_id
           LEFT JOIN finance.cost_request q ON q.id = e.request_id
           WHERE e.facility_id = $1 AND ($2::uuid IS NULL OR e.id = $2)
             AND ($3::date IS NULL OR e.entry_date >= $3)
             AND ($4::date IS NULL OR e.entry_date <= $4)
           ORDER BY e.entry_date DESC, e.number DESC
           LIMIT 2000"#,
        facility_id,
        id,
        days.map(|d| d.0),
        days.map(|d| d.1)
    )
    .fetch_all(c)
    .await
}

pub async fn void_entry(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Uuid,
    by: Uuid,
    reason: &str,
) -> sqlx::Result<bool> {
    let done = sqlx::query!(
        "UPDATE finance.cash_entry SET voided_by = $3, voided_at = now(), void_reason = $4
         WHERE facility_id = $1 AND id = $2 AND voided_at IS NULL",
        facility_id,
        id,
        by,
        reason
    )
    .execute(c)
    .await?;
    Ok(done.rows_affected() == 1)
}

// ----- requests for a budget ---------------------------------------------------------------

pub struct NewCostRequest<'a> {
    pub id: Uuid,
    pub facility_id: Uuid,
    pub number: &'a str,
    pub unit_id: Option<Uuid>,
    pub urgency: &'a str,
    pub purpose: &'a str,
    pub reason: Option<&'a str>,
    pub needed_on: Option<Date>,
    pub amount: Decimal,
    pub created_by: Uuid,
}

pub async fn insert_request(c: &mut PgConnection, r: &NewCostRequest<'_>) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO finance.cost_request (id, facility_id, number, unit_id, urgency, purpose,
                reason, needed_on, amount, created_by)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)",
        r.id,
        r.facility_id,
        r.number,
        r.unit_id,
        r.urgency,
        r.purpose,
        r.reason,
        r.needed_on,
        r.amount,
        r.created_by
    )
    .execute(c)
    .await?;
    Ok(())
}

#[derive(Debug, Clone)]
pub struct CostLineRow {
    pub description: String,
    pub quantity: Decimal,
    pub unit: Option<String>,
    pub unit_price: Decimal,
}

pub async fn insert_request_line(
    c: &mut PgConnection,
    facility_id: Uuid,
    request_id: Uuid,
    position: i16,
    l: &CostLineRow,
) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO finance.cost_request_line (id, facility_id, request_id, position, description,
                quantity, unit, unit_price)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
        Uuid::now_v7(),
        facility_id,
        request_id,
        position,
        l.description,
        l.quantity,
        l.unit,
        l.unit_price
    )
    .execute(c)
    .await?;
    Ok(())
}

pub async fn request_lines(
    c: &mut PgConnection,
    request_id: Uuid,
) -> sqlx::Result<Vec<CostLineRow>> {
    sqlx::query_as!(
        CostLineRow,
        "SELECT description, quantity, unit, unit_price
         FROM finance.cost_request_line WHERE request_id = $1 ORDER BY position",
        request_id
    )
    .fetch_all(c)
    .await
}

#[derive(Debug, Clone)]
pub struct CostRequestRow {
    pub id: Uuid,
    pub number: String,
    pub unit_id: Option<Uuid>,
    pub unit_name: Option<String>,
    pub urgency: String,
    pub purpose: String,
    pub reason: Option<String>,
    pub needed_on: Option<Date>,
    pub status: String,
    pub amount: Decimal,
    pub approved_amount: Option<Decimal>,
    pub created_by: Uuid,
    pub created_by_name: String,
    pub created_at: OffsetDateTime,
    pub decided_by_name: Option<String>,
    pub decided_at: Option<OffsetDateTime>,
    pub decision_note: Option<String>,
    pub paid_number: Option<String>,
}

/// One request, or the newest ones, of one user when `by` is given.
pub async fn requests(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Option<Uuid>,
    by: Option<Uuid>,
    status: Option<&str>,
) -> sqlx::Result<Vec<CostRequestRow>> {
    sqlx::query_as!(
        CostRequestRow,
        r#"SELECT q.id, q.number, q.unit_id, n.name AS "unit_name?", q.urgency, q.purpose, q.reason,
                  q.needed_on, q.status, q.amount, q.approved_amount, q.created_by,
                  u.display_name AS created_by_name, q.created_at,
                  d.display_name AS "decided_by_name?", q.decided_at, q.decision_note,
                  e.number AS "paid_number?"
           FROM finance.cost_request q
           JOIN iam.user_account u ON u.id = q.created_by
           LEFT JOIN core.unit n ON n.id = q.unit_id
           LEFT JOIN iam.user_account d ON d.id = q.decided_by
           LEFT JOIN finance.cash_entry e ON e.request_id = q.id AND e.voided_at IS NULL
           WHERE q.facility_id = $1 AND ($2::uuid IS NULL OR q.id = $2)
             AND ($3::uuid IS NULL OR q.created_by = $3)
             AND ($4::text IS NULL OR q.status = $4)
           ORDER BY q.created_at DESC
           LIMIT 500"#,
        facility_id,
        id,
        by,
        status
    )
    .fetch_all(c)
    .await
}

/// Moves a request on when it is still in the state it was read in.
pub async fn set_request_status(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Uuid,
    from: &str,
    to: &str,
) -> sqlx::Result<bool> {
    let done = sqlx::query!(
        "UPDATE finance.cost_request SET status = $4
         WHERE facility_id = $1 AND id = $2 AND status = $3",
        facility_id,
        id,
        from,
        to
    )
    .execute(c)
    .await?;
    Ok(done.rows_affected() == 1)
}

pub async fn decide_request(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Uuid,
    approved: Option<Decimal>,
    note: Option<&str>,
    by: Uuid,
) -> sqlx::Result<bool> {
    let done = sqlx::query!(
        "UPDATE finance.cost_request
         SET status = CASE WHEN $3::numeric IS NULL THEN 'rejected' ELSE 'approved' END,
             approved_amount = $3, decision_note = $4, decided_by = $5, decided_at = now()
         WHERE facility_id = $1 AND id = $2 AND status = 'submitted'",
        facility_id,
        id,
        approved,
        note,
        by
    )
    .execute(c)
    .await?;
    Ok(done.rows_affected() == 1)
}
