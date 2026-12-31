// SPDX-License-Identifier: AGPL-3.0-or-later
//! The work of the pharmacy store: requests for stock, goods given,
//! handed out, destroyed or returned, the check of receipts, and what to
//! buy.

use rust_decimal::Decimal;
use sqlx::PgConnection;
use time::{Date, OffsetDateTime};
use uuid::Uuid;

use super::stock::StoreRow;

// ----- which store serves which unit ------------------------------------------------------

pub async fn store_units(
    c: &mut PgConnection,
    facility_id: Uuid,
) -> sqlx::Result<Vec<(Uuid, Uuid)>> {
    Ok(sqlx::query!(
        "SELECT store_id, unit_id FROM pharmacy.store_unit WHERE facility_id = $1",
        facility_id
    )
    .fetch_all(c)
    .await?
    .into_iter()
    .map(|r| (r.store_id, r.unit_id))
    .collect())
}

/// Makes a store serve exactly these units, taking them from other stores.
pub async fn set_store_units(
    c: &mut PgConnection,
    facility_id: Uuid,
    store_id: Uuid,
    units: &[Uuid],
) -> sqlx::Result<()> {
    sqlx::query!(
        "DELETE FROM pharmacy.store_unit
         WHERE facility_id = $1 AND (store_id = $2 OR unit_id = ANY($3))",
        facility_id,
        store_id,
        units
    )
    .execute(&mut *c)
    .await?;
    sqlx::query!(
        "INSERT INTO pharmacy.store_unit (unit_id, facility_id, store_id)
         SELECT u.id, $1, $2 FROM core.unit u WHERE u.facility_id = $1 AND u.id = ANY($3)",
        facility_id,
        store_id,
        units
    )
    .execute(c)
    .await?;
    Ok(())
}

/// The store that dispenses for a unit: its own, or the one that serves
/// outpatients.
pub async fn store_for(
    c: &mut PgConnection,
    facility_id: Uuid,
    unit_id: Uuid,
) -> sqlx::Result<Option<StoreRow>> {
    sqlx::query_as!(
        StoreRow,
        "SELECT s.id, s.facility_id, s.code, s.name, s.kind, s.serves_outpatient, s.is_active
         FROM pharmacy.store s
         LEFT JOIN pharmacy.store_unit m ON m.store_id = s.id AND m.unit_id = $2
         WHERE s.facility_id = $1 AND s.is_active AND (m.unit_id IS NOT NULL OR s.serves_outpatient)
         ORDER BY m.unit_id IS NULL LIMIT 1",
        facility_id,
        unit_id
    )
    .fetch_optional(c)
    .await
}

// ----- requests ---------------------------------------------------------------------------

pub struct NewRequest<'a> {
    pub id: Uuid,
    pub facility_id: Uuid,
    pub number: &'a str,
    pub store_id: Uuid,
    pub to_store_id: Option<Uuid>,
    pub unit_id: Option<Uuid>,
    pub urgent: bool,
    pub note: Option<&'a str>,
    pub requested_by: Uuid,
}

pub async fn insert_request(
    c: &mut PgConnection,
    r: &NewRequest<'_>,
    items: &[(Uuid, Decimal)],
) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO pharmacy.stock_request (id, facility_id, number, store_id, to_store_id,
                unit_id, urgent, note, requested_by)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)",
        r.id,
        r.facility_id,
        r.number,
        r.store_id,
        r.to_store_id,
        r.unit_id,
        r.urgent,
        r.note,
        r.requested_by
    )
    .execute(&mut *c)
    .await?;
    for (n, (drug, quantity)) in items.iter().enumerate() {
        sqlx::query!(
            "INSERT INTO pharmacy.stock_request_item (id, facility_id, request_id, position,
                    drug_id, quantity)
             VALUES ($1, $2, $3, $4, $5, $6)",
            Uuid::now_v7(),
            r.facility_id,
            r.id,
            i16::try_from(n + 1).unwrap_or(i16::MAX),
            drug,
            quantity
        )
        .execute(&mut *c)
        .await?;
    }
    Ok(())
}

#[derive(Debug, Clone)]
pub struct RequestRow {
    pub id: Uuid,
    pub number: String,
    pub store_id: Uuid,
    pub store_name: String,
    pub to_store_id: Option<Uuid>,
    pub unit_id: Option<Uuid>,
    pub for_name: String,
    pub urgent: bool,
    pub note: Option<String>,
    pub status: String,
    pub requested_by: Uuid,
    pub requested_by_name: String,
    pub requested_at: OffsetDateTime,
    pub decided_by_name: Option<String>,
    pub decided_at: Option<OffsetDateTime>,
    pub decision_note: Option<String>,
    pub item_count: i64,
    pub document_number: Option<String>,
}

#[derive(Debug, Default, Clone, Copy)]
pub struct RequestFilter<'a> {
    pub id: Option<Uuid>,
    pub status: Option<&'a str>,
    pub requested_by: Option<Uuid>,
    pub from: Option<Date>,
    pub to: Option<Date>,
}

/// Requests, those that still wait first.
pub async fn requests(
    c: &mut PgConnection,
    facility_id: Uuid,
    f: &RequestFilter<'_>,
) -> sqlx::Result<Vec<RequestRow>> {
    sqlx::query_as!(
        RequestRow,
        r#"SELECT q.id, q.number, q.store_id, s.name AS store_name, q.to_store_id, q.unit_id,
                  coalesce(s2.name, u.name) AS "for_name!", q.urgent, q.note, q.status,
                  q.requested_by, a.display_name AS requested_by_name, q.requested_at,
                  b.display_name AS "decided_by_name?", q.decided_at, q.decision_note,
                  (SELECT count(*) FROM pharmacy.stock_request_item i WHERE i.request_id = q.id)
                      AS "item_count!",
                  coalesce((SELECT t.number FROM pharmacy.transfer t WHERE t.request_id = q.id),
                           (SELECT d.number FROM pharmacy.stock_document d
                            WHERE d.request_id = q.id)) AS document_number
           FROM pharmacy.stock_request q
           JOIN pharmacy.store s ON s.id = q.store_id
           JOIN core.facility f ON f.id = q.facility_id
           JOIN iam.user_account a ON a.id = q.requested_by
           LEFT JOIN pharmacy.store s2 ON s2.id = q.to_store_id
           LEFT JOIN core.unit u ON u.id = q.unit_id
           LEFT JOIN iam.user_account b ON b.id = q.decided_by
           WHERE q.facility_id = $1 AND ($2::uuid IS NULL OR q.id = $2)
             AND ($3::text IS NULL OR q.status = $3)
             AND ($4::uuid IS NULL OR q.requested_by = $4)
             AND ($5::date IS NULL OR (q.requested_at AT TIME ZONE f.time_zone)::date >= $5)
             AND ($6::date IS NULL OR (q.requested_at AT TIME ZONE f.time_zone)::date <= $6)
           ORDER BY q.status <> 'submitted', q.urgent DESC, q.requested_at DESC
           LIMIT 500"#,
        facility_id,
        f.id,
        f.status,
        f.requested_by,
        f.from,
        f.to
    )
    .fetch_all(c)
    .await
}

#[derive(Debug, Clone)]
pub struct RequestItemRow {
    pub id: Uuid,
    pub drug_id: Uuid,
    pub drug_name: String,
    pub strength: Option<String>,
    pub unit: String,
    pub quantity: Decimal,
    pub granted: Option<Decimal>,
    /// Usable stock at the store asked.
    pub available: Decimal,
}

pub async fn request_items(
    c: &mut PgConnection,
    facility_id: Uuid,
    request_id: Uuid,
    today: Date,
) -> sqlx::Result<Vec<RequestItemRow>> {
    sqlx::query_as!(
        RequestItemRow,
        r#"SELECT i.id, i.drug_id, d.name AS drug_name, d.strength, d.unit, i.quantity, i.granted,
                  (SELECT coalesce(sum(s.quantity), 0) FROM pharmacy.stock s
                   JOIN pharmacy.batch b ON b.id = s.batch_id
                   WHERE s.store_id = q.store_id AND s.drug_id = i.drug_id
                     AND b.expiry_date >= $3) AS "available!"
           FROM pharmacy.stock_request_item i
           JOIN pharmacy.stock_request q ON q.id = i.request_id
           JOIN pharmacy.drug d ON d.id = i.drug_id
           WHERE i.facility_id = $1 AND i.request_id = $2 ORDER BY i.position"#,
        facility_id,
        request_id,
        today
    )
    .fetch_all(c)
    .await
}

/// Ends a request that still waits; false when it no longer does.
pub async fn decide_request(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Uuid,
    status: &str,
    by: Uuid,
    note: Option<&str>,
) -> sqlx::Result<bool> {
    let done = sqlx::query!(
        "UPDATE pharmacy.stock_request
         SET status = $3, decided_by = $4, decided_at = now(), decision_note = $5
         WHERE facility_id = $1 AND id = $2 AND status = 'submitted'",
        facility_id,
        id,
        status,
        by,
        note
    )
    .execute(c)
    .await?;
    Ok(done.rows_affected() == 1)
}

pub async fn grant_item(c: &mut PgConnection, id: Uuid, granted: Decimal) -> sqlx::Result<()> {
    sqlx::query!(
        "UPDATE pharmacy.stock_request_item SET granted = $2 WHERE id = $1",
        id,
        granted
    )
    .execute(c)
    .await?;
    Ok(())
}

// ----- documents --------------------------------------------------------------------------

pub struct NewStockDocument<'a> {
    pub id: Uuid,
    pub facility_id: Uuid,
    pub number: &'a str,
    pub kind: &'a str,
    pub store_id: Uuid,
    pub unit_id: Option<Uuid>,
    pub party: Option<&'a str>,
    pub receipt_id: Option<Uuid>,
    pub request_id: Option<Uuid>,
    pub reason: Option<&'a str>,
    pub note: Option<&'a str>,
    pub created_by: Uuid,
}

pub async fn insert_document(c: &mut PgConnection, d: &NewStockDocument<'_>) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO pharmacy.stock_document (id, facility_id, number, kind, store_id, unit_id,
                party, receipt_id, request_id, reason, note, created_by)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12)",
        d.id,
        d.facility_id,
        d.number,
        d.kind,
        d.store_id,
        d.unit_id,
        d.party,
        d.receipt_id,
        d.request_id,
        d.reason,
        d.note,
        d.created_by
    )
    .execute(c)
    .await?;
    Ok(())
}

pub async fn insert_document_item(
    c: &mut PgConnection,
    facility_id: Uuid,
    document_id: Uuid,
    batch_id: Uuid,
    drug_id: Uuid,
    quantity: Decimal,
    unit_cost: Decimal,
) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO pharmacy.stock_document_item (id, facility_id, document_id, batch_id, drug_id,
                quantity, unit_cost)
         VALUES ($1, $2, $3, $4, $5, $6, $7)",
        Uuid::now_v7(),
        facility_id,
        document_id,
        batch_id,
        drug_id,
        quantity,
        unit_cost
    )
    .execute(c)
    .await?;
    Ok(())
}

/// What a unit of a batch cost when it last came in.
pub async fn batch_cost(c: &mut PgConnection, batch_id: Uuid) -> sqlx::Result<Decimal> {
    sqlx::query_scalar!(r#"SELECT pharmacy.batch_cost($1) AS "cost!""#, batch_id)
        .fetch_one(c)
        .await
}

/// What of a batch came in on a receipt and did not go back yet, and its
/// price; none when the batch was not on it. The receipt is locked, so two
/// returns cannot send the same goods back.
pub async fn returnable(
    c: &mut PgConnection,
    facility_id: Uuid,
    receipt_id: Uuid,
    batch_id: Uuid,
) -> sqlx::Result<Option<(Decimal, Decimal)>> {
    sqlx::query!(
        "SELECT id FROM pharmacy.receipt WHERE facility_id = $1 AND id = $2 FOR UPDATE",
        facility_id,
        receipt_id
    )
    .fetch_optional(&mut *c)
    .await?;
    Ok(sqlx::query!(
        r#"SELECT sum(i.quantity) - coalesce((
                      SELECT sum(o.quantity) FROM pharmacy.stock_document_item o
                      JOIN pharmacy.stock_document d ON d.id = o.document_id
                      WHERE d.receipt_id = $2 AND o.batch_id = $3), 0) AS "left!",
                  max(i.unit_cost) AS "cost!"
           FROM pharmacy.receipt_item i
           WHERE i.facility_id = $1 AND i.receipt_id = $2 AND i.batch_id = $3
           GROUP BY i.batch_id"#,
        facility_id,
        receipt_id,
        batch_id
    )
    .fetch_optional(c)
    .await?
    .map(|r| (r.left, r.cost)))
}

/// Who received a receipt, and whether it was checked.
pub async fn receipt_state(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Uuid,
) -> sqlx::Result<Option<(Uuid, bool)>> {
    Ok(sqlx::query!(
        r#"SELECT received_by, verified_at IS NOT NULL AS "verified!"
           FROM pharmacy.receipt WHERE facility_id = $1 AND id = $2"#,
        facility_id,
        id
    )
    .fetch_optional(c)
    .await?
    .map(|r| (r.received_by, r.verified)))
}

pub async fn verify_receipt(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Uuid,
    by: Uuid,
    note: Option<&str>,
) -> sqlx::Result<bool> {
    let done = sqlx::query!(
        "UPDATE pharmacy.receipt SET verified_by = $3, verified_at = now(), verify_note = $4
         WHERE facility_id = $1 AND id = $2 AND verified_at IS NULL",
        facility_id,
        id,
        by,
        note
    )
    .execute(c)
    .await?;
    Ok(done.rows_affected() == 1)
}

// ----- planning ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct PlanRow {
    pub drug_id: Uuid,
    pub code: String,
    pub name: String,
    pub strength: Option<String>,
    pub unit: String,
    pub purchase_unit: Option<String>,
    pub per_purchase: Decimal,
    pub min_stock: Decimal,
    /// Usable stock in every store.
    pub stock: Decimal,
    /// Handed to patients and units since `from`.
    pub used: Decimal,
    pub last_used: Option<Date>,
    /// The last price paid.
    pub unit_cost: Decimal,
}

/// Stock and use of every active drug since a day.
pub async fn plan(
    c: &mut PgConnection,
    facility_id: Uuid,
    from: Date,
    today: Date,
) -> sqlx::Result<Vec<PlanRow>> {
    sqlx::query_as!(
        PlanRow,
        r#"SELECT d.id AS drug_id, d.code, d.name, d.strength, d.unit, d.purchase_unit,
                  d.per_purchase, d.min_stock, coalesce(s.quantity, 0) AS "stock!",
                  coalesce(m.used, 0) AS "used!", m.last_used, coalesce(p.unit_cost, 0) AS "unit_cost!"
           FROM pharmacy.drug d
           JOIN core.facility f ON f.id = d.facility_id
           LEFT JOIN LATERAL (
               SELECT sum(s.quantity) AS quantity FROM pharmacy.stock s
               JOIN pharmacy.batch b ON b.id = s.batch_id
               WHERE s.drug_id = d.id AND b.expiry_date >= $3) s ON true
           LEFT JOIN LATERAL (
               SELECT -sum(m.quantity) FILTER (
                          WHERE (m.created_at AT TIME ZONE f.time_zone)::date >= $2) AS used,
                      max((m.created_at AT TIME ZONE f.time_zone)::date) AS last_used
               FROM pharmacy.stock_movement m
               WHERE m.drug_id = d.id AND m.kind IN ('dispense', 'issue', 'visit_use', 'patient_return',
                                    'sale', 'sale_return')) m ON true
           LEFT JOIN LATERAL (
               SELECT i.unit_cost FROM pharmacy.receipt_item i
               JOIN pharmacy.receipt r ON r.id = i.receipt_id
               WHERE i.drug_id = d.id ORDER BY r.received_at DESC LIMIT 1) p ON true
           WHERE d.facility_id = $1 AND d.is_active
           ORDER BY d.name"#,
        facility_id,
        from,
        today
    )
    .fetch_all(c)
    .await
}

#[derive(Debug, Clone)]
pub struct IndicatorRow {
    pub drugs: i64,
    pub in_stock: i64,
    pub below_minimum: i64,
    pub idle: i64,
    pub expired_value: Decimal,
    pub opening_value: Decimal,
    pub closing_value: Decimal,
    pub used_value: Decimal,
}

/// Figures of drug management over a period; stock is as of its last day.
/// A drug is idle when it is in stock but was not used for 90 days.
pub async fn indicators(
    c: &mut PgConnection,
    facility_id: Uuid,
    from: Date,
    to: Date,
) -> sqlx::Result<IndicatorRow> {
    sqlx::query_as!(
        IndicatorRow,
        r#"WITH m AS (
               SELECT m.drug_id, m.batch_id, m.kind, m.quantity,
                      (m.created_at AT TIME ZONE f.time_zone)::date AS day
               FROM pharmacy.stock_movement m JOIN core.facility f ON f.id = m.facility_id
               WHERE m.facility_id = $1),
           b AS (
               SELECT m.batch_id, m.drug_id, x.expiry_date, pharmacy.batch_cost(m.batch_id) AS cost,
                      coalesce(sum(m.quantity) FILTER (WHERE m.day < $2), 0) AS opening,
                      coalesce(sum(m.quantity) FILTER (WHERE m.day <= $3), 0) AS closing,
                      coalesce(-sum(m.quantity) FILTER (WHERE m.day BETWEEN $2 AND $3
                          AND m.kind IN ('dispense', 'issue', 'visit_use', 'patient_return',
                                    'sale', 'sale_return')), 0) AS used
               FROM m JOIN pharmacy.batch x ON x.id = m.batch_id
               GROUP BY m.batch_id, m.drug_id, x.expiry_date),
           d AS (
               SELECT d.id, d.min_stock,
                      coalesce((SELECT sum(b.closing) FROM b
                                WHERE b.drug_id = d.id AND b.expiry_date >= $3), 0) AS usable,
                      EXISTS (SELECT FROM m WHERE m.drug_id = d.id
                                AND m.kind IN ('dispense', 'issue', 'visit_use', 'patient_return',
                                    'sale', 'sale_return')
                                AND m.day BETWEEN $3::date - 90 AND $3) AS moved
               FROM pharmacy.drug d WHERE d.facility_id = $1 AND d.is_active)
           SELECT (SELECT count(*) FROM d) AS "drugs!",
                  (SELECT count(*) FROM d WHERE usable > 0) AS "in_stock!",
                  (SELECT count(*) FROM d WHERE usable <= min_stock) AS "below_minimum!",
                  (SELECT count(*) FROM d WHERE usable > 0 AND NOT moved) AS "idle!",
                  (SELECT coalesce(sum(closing * cost) FILTER (WHERE expiry_date < $3), 0) FROM b)
                      AS "expired_value!",
                  (SELECT coalesce(sum(opening * cost), 0) FROM b) AS "opening_value!",
                  (SELECT coalesce(sum(closing * cost), 0) FROM b) AS "closing_value!",
                  (SELECT coalesce(sum(used * cost), 0) FROM b) AS "used_value!""#,
        facility_id,
        from,
        to
    )
    .fetch_one(c)
    .await
}
