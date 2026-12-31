// SPDX-License-Identifier: AGPL-3.0-or-later
//! Supplies other than drugs, and the documents that ask for, order and
//! move them.

use rust_decimal::Decimal;
use sqlx::PgConnection;
use time::{Date, OffsetDateTime};
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct ItemRow {
    pub id: Uuid,
    pub facility_id: Uuid,
    pub domain: String,
    pub code: String,
    pub name: String,
    pub kind: Option<String>,
    pub unit: String,
    pub min_stock: Decimal,
    pub is_active: bool,
    pub quantity: Decimal,
    pub unit_cost: Decimal,
}

pub async fn insert_item(c: &mut PgConnection, r: &ItemRow) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO supply.item (id, facility_id, domain, code, name, kind, unit, min_stock, is_active)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)",
        r.id,
        r.facility_id,
        r.domain,
        r.code,
        r.name,
        r.kind,
        r.unit,
        r.min_stock,
        r.is_active
    )
    .execute(c)
    .await?;
    Ok(())
}

/// Changes the master data; stock only changes through documents.
pub async fn update_item(c: &mut PgConnection, r: &ItemRow) -> sqlx::Result<()> {
    sqlx::query!(
        "UPDATE supply.item SET code = $3, name = $4, kind = $5, unit = $6, min_stock = $7,
                is_active = $8
         WHERE facility_id = $1 AND id = $2",
        r.facility_id,
        r.id,
        r.code,
        r.name,
        r.kind,
        r.unit,
        r.min_stock,
        r.is_active
    )
    .execute(c)
    .await?;
    Ok(())
}

pub async fn items(
    c: &mut PgConnection,
    facility_id: Uuid,
    domain: &str,
) -> sqlx::Result<Vec<ItemRow>> {
    sqlx::query_as!(
        ItemRow,
        "SELECT id, facility_id, domain, code, name, kind, unit, min_stock, is_active, quantity,
                unit_cost
         FROM supply.item WHERE facility_id = $1 AND domain = $2 ORDER BY name, code",
        facility_id,
        domain
    )
    .fetch_all(c)
    .await
}

/// An item, locked until the end of the transaction, so that two changes to
/// its stock follow each other.
pub async fn lock_item(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Uuid,
) -> sqlx::Result<Option<ItemRow>> {
    sqlx::query_as!(
        ItemRow,
        "SELECT id, facility_id, domain, code, name, kind, unit, min_stock, is_active, quantity,
                unit_cost
         FROM supply.item WHERE facility_id = $1 AND id = $2 FOR UPDATE",
        facility_id,
        id
    )
    .fetch_optional(c)
    .await
}

/// Books a change to the stock: the new balance and its movement.
pub async fn book(
    c: &mut PgConnection,
    item: &ItemRow,
    document_id: Uuid,
    change: Decimal,
    unit_cost: Decimal,
) -> sqlx::Result<()> {
    let balance = item.quantity + change;
    sqlx::query!(
        "UPDATE supply.item SET quantity = $2, unit_cost = $3 WHERE id = $1",
        item.id,
        balance,
        item.unit_cost
    )
    .execute(&mut *c)
    .await?;
    sqlx::query!(
        "INSERT INTO supply.movement (id, facility_id, item_id, document_id, quantity,
                balance_after, unit_cost)
         VALUES ($1, $2, $3, $4, $5, $6, $7)",
        Uuid::now_v7(),
        item.facility_id,
        item.id,
        document_id,
        change,
        balance,
        unit_cost
    )
    .execute(c)
    .await?;
    Ok(())
}

#[derive(Debug, Clone)]
pub struct MovementRow {
    pub document_id: Uuid,
    pub document_kind: String,
    pub number: String,
    pub unit_name: Option<String>,
    pub supplier_name: Option<String>,
    pub quantity: Decimal,
    pub balance_after: Decimal,
    pub unit_cost: Decimal,
    pub created_at: OffsetDateTime,
}

pub async fn movements(
    c: &mut PgConnection,
    facility_id: Uuid,
    item_id: Uuid,
    limit: i64,
) -> sqlx::Result<Vec<MovementRow>> {
    sqlx::query_as!(
        MovementRow,
        r#"SELECT m.document_id, d.kind AS document_kind, d.number, u.name AS "unit_name?",
                  s.name AS "supplier_name?", m.quantity, m.balance_after, m.unit_cost,
                  m.created_at
           FROM supply.movement m
           JOIN supply.document d ON d.id = m.document_id
           LEFT JOIN core.unit u ON u.id = d.unit_id
           LEFT JOIN pharmacy.supplier s ON s.id = d.supplier_id
           WHERE m.facility_id = $1 AND m.item_id = $2
           ORDER BY m.created_at DESC, m.id DESC LIMIT $3"#,
        facility_id,
        item_id,
        limit
    )
    .fetch_all(c)
    .await
}

pub async fn next_number(
    c: &mut PgConnection,
    facility_id: Uuid,
    kind: &str,
    year: i32,
) -> sqlx::Result<i32> {
    sqlx::query_scalar!(
        "INSERT INTO supply.document_counter (facility_id, kind, year, last_value)
         VALUES ($1, $2, $3, 1)
         ON CONFLICT (facility_id, kind, year)
         DO UPDATE SET last_value = supply.document_counter.last_value + 1
         RETURNING last_value",
        facility_id,
        kind,
        year
    )
    .fetch_one(c)
    .await
}

#[derive(Debug, Clone)]
pub struct DocumentRow {
    pub id: Uuid,
    pub facility_id: Uuid,
    pub domain: String,
    pub kind: String,
    pub number: String,
    pub status: String,
    pub document_date: Date,
    pub unit_id: Option<Uuid>,
    pub unit_name: Option<String>,
    pub supplier_id: Option<Uuid>,
    pub supplier_name: Option<String>,
    pub source_id: Option<Uuid>,
    pub source_number: Option<String>,
    pub reference_no: Option<String>,
    pub urgent: bool,
    pub note: Option<String>,
    pub created_by: Uuid,
    pub created_by_name: String,
    pub created_at: OffsetDateTime,
    pub decided_by_name: Option<String>,
    pub decided_at: Option<OffsetDateTime>,
    pub decision_note: Option<String>,
    /// Of the granted quantities where there was a decision.
    pub total: Decimal,
}

pub async fn insert_document(c: &mut PgConnection, r: &DocumentRow) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO supply.document (id, facility_id, domain, kind, number, status, document_date,
                unit_id, supplier_id, source_id, reference_no, urgent, note, created_by,
                created_by_name)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15)",
        r.id,
        r.facility_id,
        r.domain,
        r.kind,
        r.number,
        r.status,
        r.document_date,
        r.unit_id,
        r.supplier_id,
        r.source_id,
        r.reference_no,
        r.urgent,
        r.note,
        r.created_by,
        r.created_by_name
    )
    .execute(c)
    .await?;
    Ok(())
}

#[derive(Debug, Clone, Copy, Default)]
pub struct DocumentFilter<'a> {
    pub id: Option<Uuid>,
    pub domain: Option<&'a str>,
    pub kind: Option<&'a str>,
    pub status: Option<&'a str>,
    pub from: Option<Date>,
    pub to: Option<Date>,
    pub created_by: Option<Uuid>,
}

pub async fn documents(
    c: &mut PgConnection,
    facility_id: Uuid,
    f: DocumentFilter<'_>,
    limit: i64,
) -> sqlx::Result<Vec<DocumentRow>> {
    sqlx::query_as!(
        DocumentRow,
        r#"SELECT d.id, d.facility_id, d.domain, d.kind, d.number, d.status, d.document_date,
                  d.unit_id, u.name AS "unit_name?", d.supplier_id, s.name AS "supplier_name?",
                  d.source_id, o.number AS "source_number?", d.reference_no, d.urgent, d.note,
                  d.created_by, d.created_by_name, d.created_at, d.decided_by_name, d.decided_at,
                  d.decision_note,
                  (SELECT round(coalesce(sum(coalesce(l.approved, l.quantity) * l.unit_cost), 0), 2)
                   FROM supply.line l WHERE l.document_id = d.id) AS "total!"
           FROM supply.document d
           LEFT JOIN core.unit u ON u.id = d.unit_id
           LEFT JOIN pharmacy.supplier s ON s.id = d.supplier_id
           LEFT JOIN supply.document o ON o.id = d.source_id
           WHERE d.facility_id = $1
             AND ($2::uuid IS NULL OR d.id = $2)
             AND ($3::text IS NULL OR d.domain = $3)
             AND ($4::text IS NULL OR d.kind = $4)
             AND ($5::text IS NULL OR d.status = $5)
             AND ($6::date IS NULL OR d.document_date >= $6)
             AND ($7::date IS NULL OR d.document_date <= $7)
             AND ($8::uuid IS NULL OR d.created_by = $8)
           ORDER BY d.document_date DESC, d.id DESC LIMIT $9"#,
        facility_id,
        f.id,
        f.domain,
        f.kind,
        f.status,
        f.from,
        f.to,
        f.created_by,
        limit
    )
    .fetch_all(c)
    .await
}

/// The status of a document, locked until the end of the transaction.
pub async fn lock_document(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Uuid,
) -> sqlx::Result<Option<String>> {
    sqlx::query_scalar!(
        "SELECT status FROM supply.document WHERE facility_id = $1 AND id = $2 FOR UPDATE",
        facility_id,
        id
    )
    .fetch_optional(c)
    .await
}

pub async fn set_status(c: &mut PgConnection, id: Uuid, status: &str) -> sqlx::Result<()> {
    sqlx::query!(
        "UPDATE supply.document SET status = $2 WHERE id = $1",
        id,
        status
    )
    .execute(c)
    .await?;
    Ok(())
}

pub async fn decide(
    c: &mut PgConnection,
    id: Uuid,
    status: &str,
    by_name: &str,
    note: Option<&str>,
) -> sqlx::Result<()> {
    sqlx::query!(
        "UPDATE supply.document SET status = $2, decided_by_name = $3, decided_at = now(),
                decision_note = $4
         WHERE id = $1",
        id,
        status,
        by_name,
        note
    )
    .execute(c)
    .await?;
    Ok(())
}

#[derive(Debug, Clone)]
pub struct LineRow {
    pub id: Uuid,
    pub item_id: Option<Uuid>,
    pub drug_id: Option<Uuid>,
    pub code: String,
    pub name: String,
    pub unit: String,
    pub quantity: Decimal,
    pub approved: Option<Decimal>,
    pub before: Option<Decimal>,
    pub unit_cost: Decimal,
    /// What later documents took of it: issued of a request, ordered of a
    /// proposal, received of an order.
    pub fulfilled: Decimal,
}

pub async fn insert_line(
    c: &mut PgConnection,
    facility_id: Uuid,
    document_id: Uuid,
    position: i16,
    l: &LineRow,
) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO supply.line (id, facility_id, document_id, position, item_id, drug_id,
                quantity, before, unit_cost)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)",
        l.id,
        facility_id,
        document_id,
        position,
        l.item_id,
        l.drug_id,
        l.quantity,
        l.before,
        l.unit_cost
    )
    .execute(c)
    .await?;
    Ok(())
}

pub async fn approve_line(
    c: &mut PgConnection,
    document_id: Uuid,
    line_id: Uuid,
    approved: Decimal,
) -> sqlx::Result<bool> {
    let done = sqlx::query!(
        "UPDATE supply.line SET approved = $3 WHERE document_id = $1 AND id = $2",
        document_id,
        line_id,
        approved
    )
    .execute(c)
    .await?;
    Ok(done.rows_affected() == 1)
}

pub async fn lines(
    c: &mut PgConnection,
    facility_id: Uuid,
    document_id: Uuid,
) -> sqlx::Result<Vec<LineRow>> {
    sqlx::query_as!(
        LineRow,
        r#"SELECT l.id, l.item_id, l.drug_id, coalesce(i.code, g.code) AS "code!",
                  coalesce(i.name, g.name) AS "name!", coalesce(i.unit, g.unit) AS "unit!",
                  l.quantity, l.approved, l.before, l.unit_cost,
                  (SELECT coalesce(sum(n.quantity), 0) FROM supply.line n
                   JOIN supply.document d ON d.id = n.document_id
                   WHERE d.source_id = l.document_id AND d.status <> 'cancelled'
                     AND (n.item_id = l.item_id OR n.drug_id = l.drug_id)) AS "fulfilled!"
           FROM supply.line l
           LEFT JOIN supply.item i ON i.id = l.item_id
           LEFT JOIN pharmacy.drug g ON g.id = l.drug_id
           WHERE l.facility_id = $1 AND l.document_id = $2 ORDER BY l.position"#,
        facility_id,
        document_id
    )
    .fetch_all(c)
    .await
}
