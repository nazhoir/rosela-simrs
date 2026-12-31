// SPDX-License-Identifier: AGPL-3.0-or-later
//! Drugs sold without a visit, and what buyers bring back.

use rust_decimal::Decimal;
use sqlx::PgConnection;
use time::{Date, OffsetDateTime};
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct NewSale<'a> {
    pub id: Uuid,
    pub facility_id: Uuid,
    pub number: &'a str,
    pub kind: &'a str,
    pub store_id: Uuid,
    pub buyer_name: &'a str,
    pub buyer_phone: Option<&'a str>,
    pub prescriber: Option<&'a str>,
    pub prescription_no: Option<&'a str>,
    pub prescribed_on: Option<Date>,
    pub pharmacist_reason: Option<&'a str>,
    pub note: Option<&'a str>,
    pub items_total: Decimal,
    pub service_fee: Decimal,
    pub compounding_fee: Decimal,
    pub discount: Decimal,
    pub total: Decimal,
    pub method: Option<&'a str>,
    pub reference: Option<&'a str>,
    pub receivable_id: Option<Uuid>,
    pub sold_by: Uuid,
}

pub async fn insert_sale(c: &mut PgConnection, s: &NewSale<'_>) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO pharmacy.sale (id, facility_id, number, kind, store_id, buyer_name,
                buyer_phone, prescriber, prescription_no, prescribed_on, pharmacist_reason, note,
                items_total, service_fee, compounding_fee, discount, total, method, reference,
                receivable_id, sold_by)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16, $17, $18,
                 $19, $20, $21)",
        s.id,
        s.facility_id,
        s.number,
        s.kind,
        s.store_id,
        s.buyer_name,
        s.buyer_phone,
        s.prescriber,
        s.prescription_no,
        s.prescribed_on,
        s.pharmacist_reason,
        s.note,
        s.items_total,
        s.service_fee,
        s.compounding_fee,
        s.discount,
        s.total,
        s.method,
        s.reference,
        s.receivable_id,
        s.sold_by
    )
    .execute(c)
    .await?;
    Ok(())
}

#[derive(Debug, Clone)]
pub struct SaleItemRow {
    pub id: Uuid,
    pub drug_id: Uuid,
    pub drug_name: String,
    pub unit: String,
    pub quantity: Decimal,
    pub returned: Decimal,
    pub unit_price: Decimal,
    pub compound: Option<String>,
    pub instructions: Option<String>,
}

pub async fn insert_item(
    c: &mut PgConnection,
    facility_id: Uuid,
    sale_id: Uuid,
    position: i16,
    i: &SaleItemRow,
) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO pharmacy.sale_item (id, facility_id, sale_id, position, drug_id, drug_name,
                unit, quantity, unit_price, compound, instructions)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)",
        i.id,
        facility_id,
        sale_id,
        position,
        i.drug_id,
        i.drug_name,
        i.unit,
        i.quantity,
        i.unit_price,
        i.compound,
        i.instructions
    )
    .execute(c)
    .await?;
    Ok(())
}

pub async fn insert_batch(
    c: &mut PgConnection,
    facility_id: Uuid,
    item_id: Uuid,
    batch_id: Uuid,
    quantity: Decimal,
    unit_cost: Decimal,
) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO pharmacy.sale_batch (id, facility_id, sale_item_id, batch_id, quantity,
                unit_cost)
         VALUES ($1, $2, $3, $4, $5, $6)",
        Uuid::now_v7(),
        facility_id,
        item_id,
        batch_id,
        quantity,
        unit_cost
    )
    .execute(c)
    .await?;
    Ok(())
}

/// What a store can sell of a drug today, without what expired.
pub async fn available(
    c: &mut PgConnection,
    store_id: Uuid,
    drug_id: Uuid,
    today: Date,
) -> sqlx::Result<Decimal> {
    sqlx::query_scalar!(
        r#"SELECT coalesce(sum(s.quantity), 0) AS "available!"
           FROM pharmacy.stock s JOIN pharmacy.batch b ON b.id = s.batch_id
           WHERE s.store_id = $1 AND b.drug_id = $2 AND b.expiry_date >= $3"#,
        store_id,
        drug_id,
        today
    )
    .fetch_one(c)
    .await
}

#[derive(Debug, Clone)]
pub struct SaleRow {
    pub id: Uuid,
    pub number: String,
    pub kind: String,
    pub store_id: Uuid,
    pub store_name: String,
    pub buyer_name: String,
    pub buyer_phone: Option<String>,
    pub prescriber: Option<String>,
    pub prescription_no: Option<String>,
    pub prescribed_on: Option<Date>,
    pub pharmacist_reason: Option<String>,
    pub note: Option<String>,
    pub items_total: Decimal,
    pub service_fee: Decimal,
    pub compounding_fee: Decimal,
    pub discount: Decimal,
    pub total: Decimal,
    /// What the goods given back were worth.
    pub returned: Decimal,
    pub method: Option<String>,
    pub reference: Option<String>,
    pub receivable_id: Option<Uuid>,
    pub receivable_number: Option<String>,
    /// Still owed.
    pub owed: Decimal,
    pub sold_by_name: String,
    pub sold_at: OffsetDateTime,
}

/// Which sales to list; everything unset lists all.
#[derive(Debug, Clone, Default)]
pub struct SaleFilter<'a> {
    pub id: Option<Uuid>,
    pub kind: Option<&'a str>,
    pub from: Option<Date>,
    pub to: Option<Date>,
    /// Part of the number, buyer or prescriber.
    pub q: Option<&'a str>,
}

pub async fn sales(
    c: &mut PgConnection,
    facility_id: Uuid,
    f: &SaleFilter<'_>,
) -> sqlx::Result<Vec<SaleRow>> {
    sqlx::query_as!(
        SaleRow,
        r#"SELECT s.id, s.number, s.kind, s.store_id, st.name AS store_name, s.buyer_name,
                  s.buyer_phone, s.prescriber, s.prescription_no, s.prescribed_on,
                  s.pharmacist_reason, s.note, s.items_total, s.service_fee, s.compounding_fee,
                  s.discount, s.total,
                  (SELECT coalesce(sum(t.amount), 0) FROM pharmacy.sale_return t
                   WHERE t.sale_id = s.id) AS "returned!",
                  s.method, s.reference, s.receivable_id, r.number AS "receivable_number?",
                  CASE WHEN r.status = 'open' THEN r.amount - r.settled ELSE 0 END AS "owed!",
                  a.display_name AS sold_by_name, s.sold_at
           FROM pharmacy.sale s
           JOIN pharmacy.store st ON st.id = s.store_id
           JOIN core.facility f ON f.id = s.facility_id
           JOIN iam.user_account a ON a.id = s.sold_by
           LEFT JOIN billing.receivable r ON r.id = s.receivable_id
           WHERE s.facility_id = $1
             AND ($2::uuid IS NULL OR s.id = $2)
             AND ($3::text IS NULL OR s.kind = $3)
             AND ($4::date IS NULL OR (s.sold_at AT TIME ZONE f.time_zone)::date >= $4)
             AND ($5::date IS NULL OR (s.sold_at AT TIME ZONE f.time_zone)::date <= $5)
             AND ($6::text IS NULL OR concat_ws(' ', s.number, s.buyer_name, s.prescriber)
                  ILIKE '%' || $6 || '%')
           ORDER BY s.sold_at DESC
           LIMIT 500"#,
        facility_id,
        f.id,
        f.kind,
        f.from,
        f.to,
        f.q
    )
    .fetch_all(c)
    .await
}

/// Holds a sale until the transaction ends, so two returns of the same
/// goods wait for each other.
pub async fn lock_sale(c: &mut PgConnection, facility_id: Uuid, id: Uuid) -> sqlx::Result<bool> {
    // The rows of a sale are never updated, so an advisory lock does it.
    sqlx::query!(
        "SELECT pg_advisory_xact_lock(hashtextextended('pharmacy.sale:' || $1::uuid::text, 0))",
        id
    )
    .execute(&mut *c)
    .await?;
    sqlx::query_scalar!(
        r#"SELECT EXISTS (SELECT FROM pharmacy.sale WHERE facility_id = $1 AND id = $2) AS "is!""#,
        facility_id,
        id
    )
    .fetch_one(c)
    .await
}

pub async fn items(
    c: &mut PgConnection,
    facility_id: Uuid,
    sale_id: Uuid,
) -> sqlx::Result<Vec<SaleItemRow>> {
    sqlx::query_as!(
        SaleItemRow,
        r#"SELECT i.id, i.drug_id, i.drug_name, i.unit, i.quantity,
                  (SELECT coalesce(sum(ri.quantity), 0) FROM pharmacy.sale_return_item ri
                   JOIN pharmacy.sale_batch b ON b.id = ri.sale_batch_id
                   WHERE b.sale_item_id = i.id) AS "returned!",
                  i.unit_price, i.compound, i.instructions
           FROM pharmacy.sale_item i
           WHERE i.facility_id = $1 AND i.sale_id = $2 ORDER BY i.position"#,
        facility_id,
        sale_id
    )
    .fetch_all(c)
    .await
}

#[derive(Debug, Clone)]
pub struct SoldBatchRow {
    pub id: Uuid,
    pub batch_id: Uuid,
    pub batch_no: String,
    pub quantity: Decimal,
    /// Not given back yet.
    pub left: Decimal,
}

pub async fn batches(
    c: &mut PgConnection,
    facility_id: Uuid,
    item_id: Uuid,
) -> sqlx::Result<Vec<SoldBatchRow>> {
    sqlx::query_as!(
        SoldBatchRow,
        r#"SELECT x.id, x.batch_id, b.batch_no, x.quantity,
                  x.quantity - (SELECT coalesce(sum(ri.quantity), 0)
                                FROM pharmacy.sale_return_item ri
                                WHERE ri.sale_batch_id = x.id) AS "left!"
           FROM pharmacy.sale_batch x JOIN pharmacy.batch b ON b.id = x.batch_id
           WHERE x.facility_id = $1 AND x.sale_item_id = $2
           ORDER BY b.expiry_date DESC, x.id"#,
        facility_id,
        item_id
    )
    .fetch_all(c)
    .await
}

#[derive(Debug, Clone)]
pub struct NewSaleReturn<'a> {
    pub id: Uuid,
    pub facility_id: Uuid,
    pub number: &'a str,
    pub sale_id: Uuid,
    pub reason: &'a str,
    pub amount: Decimal,
    pub refund: Decimal,
    pub method: Option<&'a str>,
    pub reference: Option<&'a str>,
    pub created_by: Uuid,
}

pub async fn insert_return(c: &mut PgConnection, r: &NewSaleReturn<'_>) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO pharmacy.sale_return (id, facility_id, number, sale_id, reason, amount,
                refund, method, reference, created_by)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)",
        r.id,
        r.facility_id,
        r.number,
        r.sale_id,
        r.reason,
        r.amount,
        r.refund,
        r.method,
        r.reference,
        r.created_by
    )
    .execute(c)
    .await?;
    Ok(())
}

pub async fn insert_return_item(
    c: &mut PgConnection,
    facility_id: Uuid,
    return_id: Uuid,
    sale_batch_id: Uuid,
    quantity: Decimal,
    amount: Decimal,
) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO pharmacy.sale_return_item (id, facility_id, return_id, sale_batch_id,
                quantity, amount)
         VALUES ($1, $2, $3, $4, $5, $6)",
        Uuid::now_v7(),
        facility_id,
        return_id,
        sale_batch_id,
        quantity,
        amount
    )
    .execute(c)
    .await?;
    Ok(())
}

#[derive(Debug, Clone)]
pub struct SaleReturnRow {
    pub id: Uuid,
    pub number: String,
    pub reason: String,
    pub amount: Decimal,
    pub refund: Decimal,
    pub method: Option<String>,
    pub created_by_name: String,
    pub created_at: OffsetDateTime,
}

pub async fn returns(
    c: &mut PgConnection,
    facility_id: Uuid,
    sale_id: Uuid,
) -> sqlx::Result<Vec<SaleReturnRow>> {
    sqlx::query_as!(
        SaleReturnRow,
        "SELECT r.id, r.number, r.reason, r.amount, r.refund, r.method,
                a.display_name AS created_by_name, r.created_at
         FROM pharmacy.sale_return r JOIN iam.user_account a ON a.id = r.created_by
         WHERE r.facility_id = $1 AND r.sale_id = $2 ORDER BY r.created_at",
        facility_id,
        sale_id
    )
    .fetch_all(c)
    .await
}
