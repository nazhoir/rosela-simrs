// SPDX-License-Identifier: AGPL-3.0-or-later
//! Bank payments: the facility's SNAP settings, payment requests (virtual
//! accounts and dynamic QRIS) and the bank statement for reconciliation.

use rust_decimal::Decimal;
use sqlx::PgConnection;
use time::{Date, OffsetDateTime};
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct GatewayRow {
    pub facility_id: Uuid,
    pub enabled: bool,
    pub bank_name: String,
    pub base_url: String,
    pub client_key: String,
    pub client_secret: Vec<u8>,
    pub private_key: Vec<u8>,
    pub notify_secret: Vec<u8>,
    pub channel_id: String,
    pub partner_service_id: String,
    pub merchant_id: String,
    pub account_no: String,
    pub va_enabled: bool,
    pub qris_enabled: bool,
    pub valid_minutes: i32,
    pub transfer_enabled: bool,
    pub updated_at: OffsetDateTime,
}

pub async fn get_gateway(
    c: &mut PgConnection,
    facility_id: Uuid,
) -> sqlx::Result<Option<GatewayRow>> {
    sqlx::query_as!(
        GatewayRow,
        "SELECT facility_id, enabled, bank_name, base_url, client_key, client_secret, private_key,
                notify_secret, channel_id, partner_service_id, merchant_id, account_no,
                va_enabled, qris_enabled, valid_minutes, transfer_enabled, updated_at
         FROM billing.payment_gateway WHERE facility_id = $1",
        facility_id
    )
    .fetch_optional(c)
    .await
}

pub async fn save_gateway(c: &mut PgConnection, g: &GatewayRow, by: Uuid) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO billing.payment_gateway (facility_id, enabled, bank_name, base_url,
                client_key, client_secret, private_key, notify_secret, channel_id,
                partner_service_id, merchant_id, account_no, va_enabled, qris_enabled,
                valid_minutes, updated_at, updated_by, transfer_enabled)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, now(), $16, $17)
         ON CONFLICT (facility_id) DO UPDATE SET
             enabled = EXCLUDED.enabled, bank_name = EXCLUDED.bank_name,
             base_url = EXCLUDED.base_url, client_key = EXCLUDED.client_key,
             client_secret = EXCLUDED.client_secret, private_key = EXCLUDED.private_key,
             notify_secret = EXCLUDED.notify_secret, channel_id = EXCLUDED.channel_id,
             partner_service_id = EXCLUDED.partner_service_id,
             merchant_id = EXCLUDED.merchant_id, account_no = EXCLUDED.account_no,
             va_enabled = EXCLUDED.va_enabled, qris_enabled = EXCLUDED.qris_enabled,
             valid_minutes = EXCLUDED.valid_minutes, updated_at = now(),
             updated_by = EXCLUDED.updated_by,
             transfer_enabled = EXCLUDED.transfer_enabled",
        g.facility_id,
        g.enabled,
        g.bank_name,
        g.base_url,
        g.client_key,
        g.client_secret,
        g.private_key,
        g.notify_secret,
        g.channel_id,
        g.partner_service_id,
        g.merchant_id,
        g.account_no,
        g.va_enabled,
        g.qris_enabled,
        g.valid_minutes,
        by,
        g.transfer_enabled
    )
    .execute(c)
    .await?;
    Ok(())
}

pub async fn next_reference(c: &mut PgConnection, facility_id: Uuid) -> sqlx::Result<i64> {
    sqlx::query_scalar!(
        "INSERT INTO billing.payment_reference_counter (facility_id, last_value) VALUES ($1, 1)
         ON CONFLICT (facility_id)
         DO UPDATE SET last_value = billing.payment_reference_counter.last_value + 1
         RETURNING last_value",
        facility_id
    )
    .fetch_one(c)
    .await
}

#[derive(Debug, Clone)]
pub struct RequestRow {
    pub id: Uuid,
    pub facility_id: Uuid,
    pub invoice_id: Uuid,
    pub invoice_number: String,
    pub visit_id: Uuid,
    pub patient_name: String,
    pub reference: String,
    pub method: String,
    pub amount: Decimal,
    pub status: String,
    pub provider_reference: String,
    pub virtual_account_no: Option<String>,
    pub qr_content: Option<String>,
    pub expires_at: OffsetDateTime,
    pub created_by: Uuid,
    pub created_at: OffsetDateTime,
    pub checked_at: Option<OffsetDateTime>,
    pub paid_at: Option<OffsetDateTime>,
    pub mismatch: bool,
}

pub struct NewRequest<'a> {
    pub id: Uuid,
    pub facility_id: Uuid,
    pub invoice_id: Uuid,
    pub reference: &'a str,
    pub method: &'a str,
    pub amount: Decimal,
    pub provider_reference: &'a str,
    pub virtual_account_no: Option<&'a str>,
    pub qr_content: Option<&'a str>,
    pub expires_at: OffsetDateTime,
    pub created_by: Uuid,
}

pub async fn insert_request(c: &mut PgConnection, r: &NewRequest<'_>) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO billing.payment_request (id, facility_id, invoice_id, reference, method,
                amount, provider_reference, virtual_account_no, qr_content, expires_at, created_by)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)",
        r.id,
        r.facility_id,
        r.invoice_id,
        r.reference,
        r.method,
        r.amount,
        r.provider_reference,
        r.virtual_account_no,
        r.qr_content,
        r.expires_at,
        r.created_by
    )
    .execute(c)
    .await?;
    Ok(())
}

/// Reads `RequestRow`: the columns and tables every query of it shares, then the
/// rest of the query.
macro_rules! select_request {
    ($rest:literal, $($arg:expr),+ $(,)?) => {
        sqlx::query_as!(
            RequestRow,
            "SELECT r.id, r.facility_id, r.invoice_id, i.number AS invoice_number, i.visit_id,
                p.full_name AS patient_name, r.reference, r.method, r.amount, r.status,
                r.provider_reference, r.virtual_account_no, r.qr_content, r.expires_at,
                r.created_by, r.created_at, r.checked_at, r.paid_at, r.mismatch
         FROM billing.payment_request r
         JOIN billing.invoice i ON i.id = r.invoice_id
         JOIN patient.patient p ON p.id = i.patient_id" + $rest,
            $($arg),+
        )
    };
}

pub async fn get_request(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Uuid,
) -> sqlx::Result<Option<RequestRow>> {
    select_request!(
        "
         WHERE r.facility_id = $1 AND r.id = $2",
        facility_id,
        id
    )
    .fetch_optional(c)
    .await
}

/// Locks the request row so that two confirmations settle it once.
pub async fn lock_request(c: &mut PgConnection, facility_id: Uuid, id: Uuid) -> sqlx::Result<()> {
    sqlx::query!(
        "SELECT id FROM billing.payment_request WHERE facility_id = $1 AND id = $2 FOR UPDATE",
        facility_id,
        id
    )
    .fetch_optional(c)
    .await?;
    Ok(())
}

pub async fn request_by_reference(
    c: &mut PgConnection,
    facility_id: Uuid,
    reference: &str,
) -> sqlx::Result<Option<Uuid>> {
    sqlx::query_scalar!(
        "SELECT id FROM billing.payment_request
         WHERE facility_id = $1 AND (reference = $2 OR provider_reference = $2
                                     OR btrim(virtual_account_no) = $2)
         ORDER BY created_at DESC LIMIT 1",
        facility_id,
        reference
    )
    .fetch_optional(c)
    .await
}

/// The requests of an invoice, newest first; or of a day in the facility's
/// time zone.
pub async fn list_requests(
    c: &mut PgConnection,
    facility_id: Uuid,
    invoice_id: Option<Uuid>,
    day: Option<Date>,
) -> sqlx::Result<Vec<RequestRow>> {
    select_request!(
        "
         JOIN core.facility f ON f.id = r.facility_id
         WHERE r.facility_id = $1
           AND ($2::uuid IS NULL OR r.invoice_id = $2)
           AND ($3::date IS NULL OR (r.created_at AT TIME ZONE f.time_zone)::date = $3)
         ORDER BY r.created_at DESC",
        facility_id,
        invoice_id,
        day
    )
    .fetch_all(c)
    .await
}

/// Closes a pending request without a payment: `expired` or `cancelled`.
pub async fn close_request(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Uuid,
    status: &str,
) -> sqlx::Result<bool> {
    let done = sqlx::query!(
        "UPDATE billing.payment_request SET status = $3, checked_at = now()
         WHERE facility_id = $1 AND id = $2 AND status = 'pending'",
        facility_id,
        id,
        status
    )
    .execute(c)
    .await?;
    Ok(done.rows_affected() == 1)
}

/// Gives up on a pending request the bank no longer answers for.
pub async fn give_up_on_request(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Uuid,
) -> sqlx::Result<bool> {
    let done = sqlx::query!(
        "UPDATE billing.payment_request SET status = 'expired', checked_at = now()
         WHERE facility_id = $1 AND id = $2 AND status = 'pending'
           AND expires_at < now() - interval '1 day'",
        facility_id,
        id
    )
    .execute(c)
    .await?;
    Ok(done.rows_affected() == 1)
}

/// Marks a request paid, also one that was closed before: the bank has the
/// money whatever was decided here in the meantime.
pub async fn mark_request_paid(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Uuid,
    mismatch: bool,
) -> sqlx::Result<bool> {
    let done = sqlx::query!(
        "UPDATE billing.payment_request
         SET status = 'paid', mismatch = $3, checked_at = now(), paid_at = now()
         WHERE facility_id = $1 AND id = $2 AND status <> 'paid'",
        facility_id,
        id,
        mismatch
    )
    .execute(c)
    .await?;
    Ok(done.rows_affected() == 1)
}

pub async fn touch(c: &mut PgConnection, facility_id: Uuid, id: Uuid) -> sqlx::Result<()> {
    sqlx::query!(
        "UPDATE billing.payment_request SET checked_at = now() WHERE facility_id = $1 AND id = $2",
        facility_id,
        id
    )
    .execute(c)
    .await?;
    Ok(())
}

/// Requests of every facility whose time ran out and that the bank must be
/// asked about once more: the pending ones, and those cancelled here, which
/// could still be paid at the bank until they expired.
pub async fn overdue_requests(c: &mut PgConnection, limit: i64) -> sqlx::Result<Vec<(Uuid, Uuid)>> {
    let rows = sqlx::query!(
        "SELECT facility_id, id FROM billing.payment_request
         WHERE status IN ('pending', 'cancelled')
           AND expires_at < now() - interval '15 minutes'
           AND (status = 'pending'
                OR checked_at < expires_at AND expires_at > now() - interval '7 days')
         ORDER BY facility_id, expires_at LIMIT $1",
        limit
    )
    .fetch_all(c)
    .await?;
    Ok(rows.into_iter().map(|r| (r.facility_id, r.id)).collect())
}

// ----- the bank statement -----------------------------------------------------------

pub struct NewLine<'a> {
    pub facility_id: Uuid,
    pub account_no: &'a str,
    pub bank_reference: &'a str,
    pub booked_at: OffsetDateTime,
    pub amount: Decimal,
    pub description: &'a str,
}

/// Stores a statement line once; true when it is new.
pub async fn insert_line(c: &mut PgConnection, l: &NewLine<'_>) -> sqlx::Result<bool> {
    let done = sqlx::query!(
        "INSERT INTO billing.statement_line (id, facility_id, account_no, bank_reference,
                booked_at, amount, description)
         VALUES ($1, $2, $3, $4, $5, $6, $7)
         ON CONFLICT (facility_id, account_no, bank_reference) DO NOTHING",
        Uuid::now_v7(),
        l.facility_id,
        l.account_no,
        l.bank_reference,
        l.booked_at,
        l.amount,
        l.description
    )
    .execute(c)
    .await?;
    Ok(done.rows_affected() == 1)
}

/// Matches money in that is not matched yet with a paid request of the same
/// amount whose reference or virtual account number the line names.
pub async fn auto_match(c: &mut PgConnection, facility_id: Uuid) -> sqlx::Result<u64> {
    let done = sqlx::query!(
        "UPDATE billing.statement_line l SET request_id = m.request_id, matched_at = now()
         FROM (
             SELECT DISTINCT ON (l2.id) l2.id AS line_id, r.id AS request_id
             FROM billing.statement_line l2
             JOIN billing.payment_request r
               ON r.facility_id = l2.facility_id AND r.status = 'paid' AND r.amount = l2.amount
              AND (position(r.reference IN l2.description) > 0
                   OR (r.virtual_account_no IS NOT NULL
                       AND position(btrim(r.virtual_account_no) IN l2.description) > 0)
                   OR position(r.provider_reference IN l2.description) > 0)
             WHERE l2.facility_id = $1 AND l2.request_id IS NULL AND l2.amount > 0
               AND NOT EXISTS (SELECT FROM billing.statement_line x WHERE x.request_id = r.id)
             ORDER BY l2.id, r.paid_at
         ) m
         WHERE l.id = m.line_id",
        facility_id
    )
    .execute(c)
    .await?;
    Ok(done.rows_affected())
}

#[derive(Debug, Clone)]
pub struct LineRow {
    pub id: Uuid,
    pub account_no: String,
    pub bank_reference: String,
    pub booked_at: OffsetDateTime,
    pub amount: Decimal,
    pub description: String,
    pub request_id: Option<Uuid>,
    pub request_reference: Option<String>,
    pub invoice_number: Option<String>,
}

/// Statement lines booked on a day in the facility's time zone.
pub async fn lines_of_day(
    c: &mut PgConnection,
    facility_id: Uuid,
    day: Date,
) -> sqlx::Result<Vec<LineRow>> {
    sqlx::query_as!(
        LineRow,
        r#"SELECT l.id, l.account_no, l.bank_reference, l.booked_at, l.amount, l.description,
                  l.request_id, r.reference AS "request_reference?",
                  i.number AS "invoice_number?"
           FROM billing.statement_line l
           JOIN core.facility f ON f.id = l.facility_id
           LEFT JOIN billing.payment_request r ON r.id = l.request_id
           LEFT JOIN billing.invoice i ON i.id = r.invoice_id
           WHERE l.facility_id = $1 AND (l.booked_at AT TIME ZONE f.time_zone)::date = $2
           ORDER BY l.booked_at"#,
        facility_id,
        day
    )
    .fetch_all(c)
    .await
}

/// Paid requests of a day that no statement line was matched with yet.
pub async fn unmatched_paid(
    c: &mut PgConnection,
    facility_id: Uuid,
    day: Date,
) -> sqlx::Result<Vec<Uuid>> {
    sqlx::query_scalar!(
        "SELECT r.id FROM billing.payment_request r
         JOIN core.facility f ON f.id = r.facility_id
         WHERE r.facility_id = $1 AND r.status = 'paid'
           AND (r.paid_at AT TIME ZONE f.time_zone)::date = $2
           AND NOT EXISTS (SELECT FROM billing.statement_line l WHERE l.request_id = r.id)
         ORDER BY r.paid_at",
        facility_id,
        day
    )
    .fetch_all(c)
    .await
}

/// Matches or unmatches a line by hand.
pub async fn set_line_match(
    c: &mut PgConnection,
    facility_id: Uuid,
    line_id: Uuid,
    request_id: Option<Uuid>,
) -> sqlx::Result<bool> {
    let done = sqlx::query!(
        "UPDATE billing.statement_line
         SET request_id = $3, matched_at = CASE WHEN $3::uuid IS NULL THEN NULL ELSE now() END
         WHERE facility_id = $1 AND id = $2",
        facility_id,
        line_id,
        request_id
    )
    .execute(c)
    .await?;
    Ok(done.rows_affected() == 1)
}

/// The day a line was booked, in the facility's time zone.
pub async fn line_day(
    c: &mut PgConnection,
    facility_id: Uuid,
    line_id: Uuid,
) -> sqlx::Result<Option<Date>> {
    sqlx::query_scalar!(
        r#"SELECT (l.booked_at AT TIME ZONE f.time_zone)::date AS "day!"
           FROM billing.statement_line l JOIN core.facility f ON f.id = l.facility_id
           WHERE l.facility_id = $1 AND l.id = $2"#,
        facility_id,
        line_id
    )
    .fetch_optional(c)
    .await
}
