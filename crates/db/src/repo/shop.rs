// SPDX-License-Identifier: AGPL-3.0-or-later
//! The shop: prices, members, and the money of sales. Goods and documents
//! are in `supply`.

use rust_decimal::Decimal;
use sqlx::PgConnection;
use time::{Date, OffsetDateTime};
use uuid::Uuid;

pub async fn markup(c: &mut PgConnection, facility_id: Uuid) -> sqlx::Result<Option<Decimal>> {
    sqlx::query_scalar!(
        "SELECT markup_percent FROM supply.shop_setting WHERE facility_id = $1",
        facility_id
    )
    .fetch_optional(c)
    .await
}

pub async fn set_markup(
    c: &mut PgConnection,
    facility_id: Uuid,
    percent: Decimal,
    by: Uuid,
) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO supply.shop_setting (facility_id, markup_percent, updated_by)
         VALUES ($1, $2, $3)
         ON CONFLICT (facility_id) DO UPDATE
         SET markup_percent = EXCLUDED.markup_percent, updated_at = now(),
             updated_by = EXCLUDED.updated_by",
        facility_id,
        percent,
        by
    )
    .execute(c)
    .await?;
    Ok(())
}

#[derive(Debug, Clone)]
pub struct ShopItemRow {
    pub id: Uuid,
    pub code: String,
    pub name: String,
    pub kind: Option<String>,
    pub unit: String,
    pub quantity: Decimal,
    pub unit_cost: Decimal,
    pub sell_price: Option<Decimal>,
    pub is_active: bool,
}

pub async fn items(c: &mut PgConnection, facility_id: Uuid) -> sqlx::Result<Vec<ShopItemRow>> {
    sqlx::query_as!(
        ShopItemRow,
        "SELECT id, code, name, kind, unit, quantity, unit_cost, sell_price, is_active
         FROM supply.item WHERE facility_id = $1 AND domain = 'shop' ORDER BY name, code",
        facility_id
    )
    .fetch_all(c)
    .await
}

pub async fn set_price(
    c: &mut PgConnection,
    facility_id: Uuid,
    item_id: Uuid,
    price: Option<Decimal>,
) -> sqlx::Result<bool> {
    let done = sqlx::query!(
        "UPDATE supply.item SET sell_price = $3
         WHERE facility_id = $1 AND id = $2 AND domain = 'shop'",
        facility_id,
        item_id,
        price
    )
    .execute(c)
    .await?;
    Ok(done.rows_affected() == 1)
}

// ----- members ------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct MemberRow {
    pub id: Uuid,
    pub code: String,
    pub name: String,
    pub phone: Option<String>,
    pub address: Option<String>,
    pub discount_percent: Decimal,
    pub is_active: bool,
}

pub async fn members(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Option<Uuid>,
) -> sqlx::Result<Vec<MemberRow>> {
    sqlx::query_as!(
        MemberRow,
        "SELECT id, code, name, phone, address, discount_percent, is_active
         FROM supply.shop_member
         WHERE facility_id = $1 AND ($2::uuid IS NULL OR id = $2) ORDER BY name, code",
        facility_id,
        id
    )
    .fetch_all(c)
    .await
}

/// Adds a member, or changes the one with this id.
pub async fn save_member(
    c: &mut PgConnection,
    facility_id: Uuid,
    m: &MemberRow,
) -> sqlx::Result<bool> {
    let done = sqlx::query!(
        "INSERT INTO supply.shop_member (id, facility_id, code, name, phone, address,
                                         discount_percent, is_active)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
         ON CONFLICT (id) DO UPDATE
         SET code = EXCLUDED.code, name = EXCLUDED.name, phone = EXCLUDED.phone,
             address = EXCLUDED.address, discount_percent = EXCLUDED.discount_percent,
             is_active = EXCLUDED.is_active
         WHERE supply.shop_member.facility_id = $2",
        m.id,
        facility_id,
        m.code,
        m.name,
        m.phone,
        m.address,
        m.discount_percent,
        m.is_active
    )
    .execute(c)
    .await?;
    Ok(done.rows_affected() == 1)
}

// ----- sales ----------------------------------------------------------------------------

/// A line of a sale or of goods taken back.
#[derive(Debug, Clone)]
pub struct NewSoldLine {
    pub item_id: Uuid,
    pub quantity: Decimal,
    pub unit_cost: Decimal,
    pub unit_price: Decimal,
}

pub async fn insert_line(
    c: &mut PgConnection,
    facility_id: Uuid,
    document_id: Uuid,
    position: i16,
    l: &NewSoldLine,
) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO supply.line (id, facility_id, document_id, position, item_id, quantity,
                                  unit_cost, unit_price)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
        Uuid::now_v7(),
        facility_id,
        document_id,
        position,
        l.item_id,
        l.quantity,
        l.unit_cost,
        l.unit_price
    )
    .execute(c)
    .await?;
    Ok(())
}

#[derive(Debug, Clone)]
pub struct NewShopSale<'a> {
    pub document_id: Uuid,
    pub member_id: Option<Uuid>,
    pub buyer_name: &'a str,
    pub items_total: Decimal,
    pub discount: Decimal,
    pub total: Decimal,
    pub method: Option<&'a str>,
    pub reference: Option<&'a str>,
    pub receivable_id: Option<Uuid>,
}

pub async fn insert_sale(
    c: &mut PgConnection,
    facility_id: Uuid,
    s: &NewShopSale<'_>,
) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO supply.shop_sale (document_id, facility_id, member_id, buyer_name,
                items_total, discount, total, method, reference, receivable_id)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)",
        s.document_id,
        facility_id,
        s.member_id,
        s.buyer_name,
        s.items_total,
        s.discount,
        s.total,
        s.method,
        s.reference,
        s.receivable_id
    )
    .execute(c)
    .await?;
    Ok(())
}

#[derive(Debug, Clone)]
pub struct NewShopReturn<'a> {
    pub document_id: Uuid,
    pub sale_id: Uuid,
    pub amount: Decimal,
    pub refund: Decimal,
    pub method: Option<&'a str>,
    pub reference: Option<&'a str>,
}

pub async fn insert_return(
    c: &mut PgConnection,
    facility_id: Uuid,
    r: &NewShopReturn<'_>,
) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO supply.shop_return (document_id, facility_id, sale_id, amount, refund,
                                         method, reference)
         VALUES ($1, $2, $3, $4, $5, $6, $7)",
        r.document_id,
        facility_id,
        r.sale_id,
        r.amount,
        r.refund,
        r.method,
        r.reference
    )
    .execute(c)
    .await?;
    Ok(())
}

#[derive(Debug, Clone)]
pub struct ShopSaleRow {
    pub id: Uuid,
    pub number: String,
    pub buyer_name: String,
    pub member_name: Option<String>,
    pub items_total: Decimal,
    pub discount: Decimal,
    pub total: Decimal,
    /// What the goods taken back were worth.
    pub returned: Decimal,
    /// Still owed.
    pub owed: Decimal,
    pub method: Option<String>,
    pub reference: Option<String>,
    pub receivable_id: Option<Uuid>,
    pub receivable_number: Option<String>,
    pub sold_on: Date,
    pub sold_at: OffsetDateTime,
    pub sold_by_name: String,
    pub note: Option<String>,
}

pub async fn sales(
    c: &mut PgConnection,
    facility_id: Uuid,
    from: Date,
    to: Date,
    id: Option<Uuid>,
) -> sqlx::Result<Vec<ShopSaleRow>> {
    sqlx::query_as!(
        ShopSaleRow,
        r#"SELECT s.document_id AS id, d.number, s.buyer_name, m.name AS "member_name?",
                  s.items_total, s.discount, s.total,
                  (SELECT coalesce(sum(t.amount), 0) FROM supply.shop_return t
                   WHERE t.sale_id = s.document_id) AS "returned!",
                  CASE WHEN r.status = 'open' THEN r.amount - r.settled ELSE 0 END AS "owed!",
                  s.method, s.reference, s.receivable_id, r.number AS "receivable_number?",
                  d.document_date AS sold_on, d.created_at AS sold_at,
                  d.created_by_name AS sold_by_name, d.note
           FROM supply.shop_sale s
           JOIN supply.document d ON d.id = s.document_id
           LEFT JOIN supply.shop_member m ON m.id = s.member_id
           LEFT JOIN billing.receivable r ON r.id = s.receivable_id
           WHERE s.facility_id = $1
             AND CASE WHEN $4::uuid IS NULL THEN d.document_date BETWEEN $2 AND $3
                      ELSE s.document_id = $4 END
           ORDER BY d.created_at DESC LIMIT 500"#,
        facility_id,
        from,
        to,
        id
    )
    .fetch_all(c)
    .await
}

#[derive(Debug, Clone)]
pub struct SoldLineRow {
    pub id: Uuid,
    pub item_id: Uuid,
    pub code: String,
    pub name: String,
    pub unit: String,
    pub quantity: Decimal,
    pub returned: Decimal,
    pub unit_price: Decimal,
    pub unit_cost: Decimal,
}

pub async fn sold(
    c: &mut PgConnection,
    facility_id: Uuid,
    sale_id: Uuid,
) -> sqlx::Result<Vec<SoldLineRow>> {
    sqlx::query_as!(
        SoldLineRow,
        r#"SELECT l.id, i.id AS item_id, i.code, i.name, i.unit, l.quantity,
                  (SELECT coalesce(sum(n.quantity), 0) FROM supply.line n
                   JOIN supply.document d ON d.id = n.document_id
                   WHERE d.source_id = l.document_id AND n.item_id = l.item_id) AS "returned!",
                  coalesce(l.unit_price, 0) AS "unit_price!", l.unit_cost
           FROM supply.line l JOIN supply.item i ON i.id = l.item_id
           WHERE l.facility_id = $1 AND l.document_id = $2 ORDER BY l.position"#,
        facility_id,
        sale_id
    )
    .fetch_all(c)
    .await
}

#[derive(Debug, Clone)]
pub struct ShopReturnRow {
    pub id: Uuid,
    pub number: String,
    pub reason: Option<String>,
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
) -> sqlx::Result<Vec<ShopReturnRow>> {
    sqlx::query_as!(
        ShopReturnRow,
        "SELECT r.document_id AS id, d.number, d.note AS reason, r.amount, r.refund, r.method,
                d.created_by_name, d.created_at
         FROM supply.shop_return r JOIN supply.document d ON d.id = r.document_id
         WHERE r.facility_id = $1 AND r.sale_id = $2 ORDER BY d.created_at",
        facility_id,
        sale_id
    )
    .fetch_all(c)
    .await
}
