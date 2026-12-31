// SPDX-License-Identifier: AGPL-3.0-or-later
//! Pharmacy stores, suppliers, batches, stock and the stock ledger.

use rust_decimal::Decimal;
use sqlx::PgConnection;
use time::{Date, OffsetDateTime};
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct StoreRow {
    pub id: Uuid,
    pub facility_id: Uuid,
    pub code: String,
    pub name: String,
    pub kind: String,
    pub serves_outpatient: bool,
    pub is_active: bool,
}

pub async fn insert_store(c: &mut PgConnection, s: &StoreRow) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO pharmacy.store (id, facility_id, code, name, kind, serves_outpatient, is_active)
         VALUES ($1, $2, $3, $4, $5, $6, $7)",
        s.id,
        s.facility_id,
        s.code,
        s.name,
        s.kind,
        s.serves_outpatient,
        s.is_active
    )
    .execute(c)
    .await?;
    Ok(())
}

pub async fn update_store(c: &mut PgConnection, s: &StoreRow) -> sqlx::Result<bool> {
    let done = sqlx::query!(
        "UPDATE pharmacy.store SET name = $3, kind = $4, serves_outpatient = $5, is_active = $6
         WHERE facility_id = $1 AND id = $2",
        s.facility_id,
        s.id,
        s.name,
        s.kind,
        s.serves_outpatient,
        s.is_active
    )
    .execute(c)
    .await?;
    Ok(done.rows_affected() == 1)
}

/// Takes the outpatient role from every other store of the facility.
pub async fn clear_outpatient(
    c: &mut PgConnection,
    facility_id: Uuid,
    except: Uuid,
) -> sqlx::Result<()> {
    sqlx::query!(
        "UPDATE pharmacy.store SET serves_outpatient = false
         WHERE facility_id = $1 AND id <> $2 AND serves_outpatient",
        facility_id,
        except
    )
    .execute(c)
    .await?;
    Ok(())
}

pub async fn get_store(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Uuid,
) -> sqlx::Result<Option<StoreRow>> {
    sqlx::query_as!(
        StoreRow,
        "SELECT id, facility_id, code, name, kind, serves_outpatient, is_active
         FROM pharmacy.store WHERE facility_id = $1 AND id = $2",
        facility_id,
        id
    )
    .fetch_optional(c)
    .await
}

pub async fn list_stores(c: &mut PgConnection, facility_id: Uuid) -> sqlx::Result<Vec<StoreRow>> {
    sqlx::query_as!(
        StoreRow,
        "SELECT id, facility_id, code, name, kind, serves_outpatient, is_active
         FROM pharmacy.store WHERE facility_id = $1 ORDER BY kind DESC, name",
        facility_id
    )
    .fetch_all(c)
    .await
}

#[derive(Debug, Clone)]
pub struct SupplierRow {
    pub id: Uuid,
    pub facility_id: Uuid,
    pub code: String,
    pub name: String,
    pub phone: Option<String>,
    pub address: Option<String>,
    pub is_active: bool,
    /// Days to pay an invoice.
    pub payment_days: i16,
}

pub async fn insert_supplier(c: &mut PgConnection, s: &SupplierRow) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO pharmacy.supplier (id, facility_id, code, name, phone, address, is_active,
                payment_days)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
        s.id,
        s.facility_id,
        s.code,
        s.name,
        s.phone,
        s.address,
        s.is_active,
        s.payment_days
    )
    .execute(c)
    .await?;
    Ok(())
}

pub async fn update_supplier(c: &mut PgConnection, s: &SupplierRow) -> sqlx::Result<bool> {
    let done = sqlx::query!(
        "UPDATE pharmacy.supplier SET name = $3, phone = $4, address = $5, is_active = $6,
                payment_days = $7
         WHERE facility_id = $1 AND id = $2",
        s.facility_id,
        s.id,
        s.name,
        s.phone,
        s.address,
        s.is_active,
        s.payment_days
    )
    .execute(c)
    .await?;
    Ok(done.rows_affected() == 1)
}

pub async fn get_supplier(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Uuid,
) -> sqlx::Result<Option<SupplierRow>> {
    sqlx::query_as!(
        SupplierRow,
        "SELECT id, facility_id, code, name, phone, address, is_active, payment_days
         FROM pharmacy.supplier WHERE facility_id = $1 AND id = $2",
        facility_id,
        id
    )
    .fetch_optional(c)
    .await
}

pub async fn list_suppliers(
    c: &mut PgConnection,
    facility_id: Uuid,
) -> sqlx::Result<Vec<SupplierRow>> {
    sqlx::query_as!(
        SupplierRow,
        "SELECT id, facility_id, code, name, phone, address, is_active, payment_days
         FROM pharmacy.supplier WHERE facility_id = $1 ORDER BY name",
        facility_id
    )
    .fetch_all(c)
    .await
}

/// The next number of a document kind in a year, counted per facility.
pub async fn next_number(
    c: &mut PgConnection,
    facility_id: Uuid,
    kind: &str,
    year: i32,
) -> sqlx::Result<i32> {
    sqlx::query_scalar!(
        "INSERT INTO pharmacy.document_counter (facility_id, kind, year, last_value)
         VALUES ($1, $2, $3, 1)
         ON CONFLICT (facility_id, kind, year)
         DO UPDATE SET last_value = pharmacy.document_counter.last_value + 1
         RETURNING last_value",
        facility_id,
        kind,
        year
    )
    .fetch_one(c)
    .await
}

/// The batch of a drug with this number and expiry date, made on first use.
pub async fn batch_id(
    c: &mut PgConnection,
    facility_id: Uuid,
    drug_id: Uuid,
    batch_no: &str,
    expiry: Date,
) -> sqlx::Result<Uuid> {
    sqlx::query_scalar!(
        "INSERT INTO pharmacy.batch (id, facility_id, drug_id, batch_no, expiry_date)
         VALUES ($1, $2, $3, $4, $5)
         ON CONFLICT (facility_id, drug_id, batch_no, expiry_date)
         DO UPDATE SET batch_no = EXCLUDED.batch_no
         RETURNING id",
        Uuid::now_v7(),
        facility_id,
        drug_id,
        batch_no,
        expiry
    )
    .fetch_one(c)
    .await
}

/// Stock of one batch in one store.
#[derive(Debug, Clone)]
pub struct LotRow {
    pub store_id: Uuid,
    pub batch_id: Uuid,
    pub drug_id: Uuid,
    pub batch_no: String,
    pub expiry_date: Date,
    pub quantity: Decimal,
}

/// The batches of a drug in a store, locked until the transaction ends so
/// two handovers cannot take the same units.
pub async fn lock_lots(
    c: &mut PgConnection,
    facility_id: Uuid,
    store_id: Uuid,
    drug_id: Uuid,
) -> sqlx::Result<Vec<LotRow>> {
    sqlx::query_as!(
        LotRow,
        "SELECT s.store_id, s.batch_id, s.drug_id, b.batch_no, b.expiry_date, s.quantity
         FROM pharmacy.stock s JOIN pharmacy.batch b ON b.id = s.batch_id
         WHERE s.facility_id = $1 AND s.store_id = $2 AND s.drug_id = $3
         ORDER BY b.expiry_date, s.batch_id
         FOR UPDATE OF s",
        facility_id,
        store_id,
        drug_id
    )
    .fetch_all(c)
    .await
}

/// One batch in one store, locked.
pub async fn lock_lot(
    c: &mut PgConnection,
    facility_id: Uuid,
    store_id: Uuid,
    batch_id: Uuid,
) -> sqlx::Result<Option<LotRow>> {
    sqlx::query_as!(
        LotRow,
        "SELECT s.store_id, s.batch_id, s.drug_id, b.batch_no, b.expiry_date, s.quantity
         FROM pharmacy.stock s JOIN pharmacy.batch b ON b.id = s.batch_id
         WHERE s.facility_id = $1 AND s.store_id = $2 AND s.batch_id = $3
         FOR UPDATE OF s",
        facility_id,
        store_id,
        batch_id
    )
    .fetch_optional(c)
    .await
}

/// Batches with stock, per store, for the stock page.
pub async fn lots(
    c: &mut PgConnection,
    facility_id: Uuid,
    store_id: Option<Uuid>,
    drug_id: Option<Uuid>,
) -> sqlx::Result<Vec<LotRow>> {
    sqlx::query_as!(
        LotRow,
        "SELECT s.store_id, s.batch_id, s.drug_id, b.batch_no, b.expiry_date, s.quantity
         FROM pharmacy.stock s JOIN pharmacy.batch b ON b.id = s.batch_id
         WHERE s.facility_id = $1 AND ($2::uuid IS NULL OR s.store_id = $2)
           AND ($3::uuid IS NULL OR s.drug_id = $3) AND s.quantity > 0
         ORDER BY b.expiry_date, b.batch_no",
        facility_id,
        store_id,
        drug_id
    )
    .fetch_all(c)
    .await
}

/// Adds `delta` (negative to take out) and returns the new balance, or
/// `None` when there is no stock of the batch to take from. The table's
/// check refuses a balance below zero.
pub async fn change_stock(
    c: &mut PgConnection,
    facility_id: Uuid,
    store_id: Uuid,
    batch_id: Uuid,
    drug_id: Uuid,
    delta: Decimal,
) -> sqlx::Result<Option<Decimal>> {
    if delta.is_sign_negative() {
        // An insert would be checked before the conflict is found, so a
        // negative change only ever updates an existing balance.
        return sqlx::query_scalar!(
            "UPDATE pharmacy.stock SET quantity = quantity + $4, updated_at = now()
             WHERE facility_id = $1 AND store_id = $2 AND batch_id = $3
             RETURNING quantity",
            facility_id,
            store_id,
            batch_id,
            delta
        )
        .fetch_optional(c)
        .await;
    }
    sqlx::query_scalar!(
        "INSERT INTO pharmacy.stock (facility_id, store_id, batch_id, drug_id, quantity)
         VALUES ($1, $2, $3, $4, $5)
         ON CONFLICT (store_id, batch_id)
         DO UPDATE SET quantity = pharmacy.stock.quantity + EXCLUDED.quantity, updated_at = now()
         RETURNING quantity",
        facility_id,
        store_id,
        batch_id,
        drug_id,
        delta
    )
    .fetch_one(c)
    .await
    .map(Some)
}

#[derive(Debug, Clone)]
pub struct MovementRow {
    pub id: Uuid,
    pub facility_id: Uuid,
    pub store_id: Uuid,
    pub batch_id: Uuid,
    pub drug_id: Uuid,
    pub kind: String,
    pub quantity: Decimal,
    pub balance_after: Decimal,
    pub reference_id: Uuid,
    pub reference_no: String,
    pub created_by: Uuid,
}

pub async fn insert_movement(c: &mut PgConnection, m: &MovementRow) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO pharmacy.stock_movement (id, facility_id, store_id, batch_id, drug_id, kind,
                quantity, balance_after, reference_id, reference_no, created_by)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)",
        m.id,
        m.facility_id,
        m.store_id,
        m.batch_id,
        m.drug_id,
        m.kind,
        m.quantity,
        m.balance_after,
        m.reference_id,
        m.reference_no,
        m.created_by
    )
    .execute(c)
    .await?;
    Ok(())
}

/// A ledger line as the stock card shows it.
#[derive(Debug, Clone)]
pub struct LedgerRow {
    pub id: Uuid,
    pub store_id: Uuid,
    pub batch_no: String,
    pub expiry_date: Date,
    pub kind: String,
    pub quantity: Decimal,
    pub balance_after: Decimal,
    pub reference_no: String,
    pub user_name: String,
    pub created_at: OffsetDateTime,
}

/// The stock card of a drug in a store, newest first.
pub async fn ledger(
    c: &mut PgConnection,
    facility_id: Uuid,
    store_id: Uuid,
    drug_id: Uuid,
    limit: i64,
) -> sqlx::Result<Vec<LedgerRow>> {
    sqlx::query_as!(
        LedgerRow,
        "SELECT m.id, m.store_id, b.batch_no, b.expiry_date, m.kind, m.quantity, m.balance_after,
                m.reference_no, a.display_name AS user_name, m.created_at
         FROM pharmacy.stock_movement m
         JOIN pharmacy.batch b ON b.id = m.batch_id
         JOIN iam.user_account a ON a.id = m.created_by
         WHERE m.facility_id = $1 AND m.store_id = $2 AND m.drug_id = $3
         ORDER BY m.created_at DESC, m.id DESC
         LIMIT $4",
        facility_id,
        store_id,
        drug_id,
        limit
    )
    .fetch_all(c)
    .await
}

/// Stock of each drug, summed over the chosen store or all stores.
#[derive(Debug, Clone)]
pub struct SummaryRow {
    pub drug_id: Uuid,
    pub code: String,
    pub name: String,
    pub strength: Option<String>,
    pub unit: String,
    pub min_stock: Decimal,
    pub quantity: Decimal,
    pub expired: Decimal,
    pub nearest_expiry: Option<Date>,
}

pub async fn summary(
    c: &mut PgConnection,
    facility_id: Uuid,
    store_id: Option<Uuid>,
    query: Option<&str>,
    today: Date,
) -> sqlx::Result<Vec<SummaryRow>> {
    sqlx::query_as!(
        SummaryRow,
        "SELECT d.id AS drug_id, d.code, d.name, d.strength, d.unit, d.min_stock,
                coalesce(sum(s.quantity) FILTER (WHERE b.expiry_date >= $4), 0) AS \"quantity!\",
                coalesce(sum(s.quantity) FILTER (WHERE b.expiry_date < $4), 0) AS \"expired!\",
                min(b.expiry_date) FILTER (WHERE b.expiry_date >= $4 AND s.quantity > 0) AS nearest_expiry
         FROM pharmacy.drug d
         LEFT JOIN pharmacy.stock s ON s.drug_id = d.id AND s.quantity > 0
              AND ($2::uuid IS NULL OR s.store_id = $2)
         LEFT JOIN pharmacy.batch b ON b.id = s.batch_id
         WHERE d.facility_id = $1 AND d.is_active
           AND ($3::text IS NULL OR d.name ILIKE '%' || $3 || '%'
                OR d.generic_name ILIKE '%' || $3 || '%' OR d.code = upper($3))
         GROUP BY d.id
         ORDER BY d.name
         LIMIT 500",
        facility_id,
        store_id,
        query,
        today
    )
    .fetch_all(c)
    .await
}

/// The same at the end of an earlier day, added up from the stock ledger.
pub async fn summary_on(
    c: &mut PgConnection,
    facility_id: Uuid,
    store_id: Option<Uuid>,
    query: Option<&str>,
    day: Date,
) -> sqlx::Result<Vec<SummaryRow>> {
    sqlx::query_as!(
        SummaryRow,
        r#"SELECT d.id AS drug_id, d.code, d.name, d.strength, d.unit, d.min_stock,
                  coalesce(sum(s.quantity) FILTER (WHERE b.expiry_date >= $4), 0) AS "quantity!",
                  coalesce(sum(s.quantity) FILTER (WHERE b.expiry_date < $4), 0) AS "expired!",
                  min(b.expiry_date) FILTER (WHERE b.expiry_date >= $4) AS nearest_expiry
           FROM pharmacy.drug d
           LEFT JOIN (
               SELECT m.drug_id, m.batch_id, sum(m.quantity) AS quantity
               FROM pharmacy.stock_movement m JOIN core.facility f ON f.id = m.facility_id
               WHERE m.facility_id = $1 AND ($2::uuid IS NULL OR m.store_id = $2)
                 AND (m.created_at AT TIME ZONE f.time_zone)::date <= $4
               GROUP BY m.drug_id, m.batch_id HAVING sum(m.quantity) > 0) s ON s.drug_id = d.id
           LEFT JOIN pharmacy.batch b ON b.id = s.batch_id
           WHERE d.facility_id = $1 AND d.is_active
             AND ($3::text IS NULL OR d.name ILIKE '%' || $3 || '%'
                  OR d.generic_name ILIKE '%' || $3 || '%' OR d.code = upper($3))
           GROUP BY d.id
           ORDER BY d.name
           LIMIT 500"#,
        facility_id,
        store_id,
        query,
        day
    )
    .fetch_all(c)
    .await
}

/// Usable (not expired) stock of a drug in a store.
pub async fn available(
    c: &mut PgConnection,
    facility_id: Uuid,
    store_id: Uuid,
    drug_id: Uuid,
    today: Date,
) -> sqlx::Result<Decimal> {
    sqlx::query_scalar!(
        "SELECT coalesce(sum(s.quantity), 0) AS \"q!\"
         FROM pharmacy.stock s JOIN pharmacy.batch b ON b.id = s.batch_id
         WHERE s.facility_id = $1 AND s.store_id = $2 AND s.drug_id = $3 AND b.expiry_date >= $4",
        facility_id,
        store_id,
        drug_id,
        today
    )
    .fetch_one(c)
    .await
}

// ----- documents -------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct DocRow {
    pub id: Uuid,
    pub kind: String,
    pub number: String,
    pub store_name: String,
    pub other_name: Option<String>,
    pub reference: Option<String>,
    pub note: Option<String>,
    pub user_name: String,
    pub created_at: OffsetDateTime,
    pub item_count: i64,
    /// Why goods were destroyed or returned.
    pub reason: Option<String>,
    pub verified_by_name: Option<String>,
    pub verified_at: Option<OffsetDateTime>,
    pub verify_note: Option<String>,
}

#[allow(clippy::too_many_arguments)]
pub async fn insert_receipt(
    c: &mut PgConnection,
    id: Uuid,
    facility_id: Uuid,
    number: &str,
    store_id: Uuid,
    supplier_id: Uuid,
    invoice_no: &str,
    invoice_date: Date,
    note: Option<&str>,
    user: Uuid,
) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO pharmacy.receipt (id, facility_id, number, store_id, supplier_id, invoice_no,
                invoice_date, note, received_by)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)",
        id,
        facility_id,
        number,
        store_id,
        supplier_id,
        invoice_no,
        invoice_date,
        note,
        user
    )
    .execute(c)
    .await?;
    Ok(())
}

#[allow(clippy::too_many_arguments)]
pub async fn insert_receipt_item(
    c: &mut PgConnection,
    facility_id: Uuid,
    receipt_id: Uuid,
    batch_id: Uuid,
    drug_id: Uuid,
    quantity: Decimal,
    unit_cost: Decimal,
) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO pharmacy.receipt_item (id, facility_id, receipt_id, batch_id, drug_id,
                quantity, unit_cost)
         VALUES ($1, $2, $3, $4, $5, $6, $7)",
        Uuid::now_v7(),
        facility_id,
        receipt_id,
        batch_id,
        drug_id,
        quantity,
        unit_cost
    )
    .execute(c)
    .await?;
    Ok(())
}

#[allow(clippy::too_many_arguments)]
pub async fn insert_transfer(
    c: &mut PgConnection,
    id: Uuid,
    facility_id: Uuid,
    number: &str,
    from: Uuid,
    to: Uuid,
    note: Option<&str>,
    request_id: Option<Uuid>,
    user: Uuid,
) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO pharmacy.transfer (id, facility_id, number, from_store_id, to_store_id, note,
                created_by, request_id)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
        id,
        facility_id,
        number,
        from,
        to,
        note,
        user,
        request_id
    )
    .execute(c)
    .await?;
    Ok(())
}

pub async fn insert_transfer_item(
    c: &mut PgConnection,
    facility_id: Uuid,
    transfer_id: Uuid,
    batch_id: Uuid,
    drug_id: Uuid,
    quantity: Decimal,
) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO pharmacy.transfer_item (id, facility_id, transfer_id, batch_id, drug_id, quantity)
         VALUES ($1, $2, $3, $4, $5, $6)",
        Uuid::now_v7(),
        facility_id,
        transfer_id,
        batch_id,
        drug_id,
        quantity
    )
    .execute(c)
    .await?;
    Ok(())
}

pub async fn insert_count(
    c: &mut PgConnection,
    id: Uuid,
    facility_id: Uuid,
    number: &str,
    store_id: Uuid,
    note: Option<&str>,
    user: Uuid,
) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO pharmacy.stock_count (id, facility_id, number, store_id, note, counted_by)
         VALUES ($1, $2, $3, $4, $5, $6)",
        id,
        facility_id,
        number,
        store_id,
        note,
        user
    )
    .execute(c)
    .await?;
    Ok(())
}

#[allow(clippy::too_many_arguments)]
pub async fn insert_count_item(
    c: &mut PgConnection,
    facility_id: Uuid,
    count_id: Uuid,
    batch_id: Uuid,
    drug_id: Uuid,
    system_qty: Decimal,
    counted_qty: Decimal,
    reason: Option<&str>,
) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO pharmacy.stock_count_item (id, facility_id, stock_count_id, batch_id, drug_id,
                system_qty, counted_qty, reason)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
        Uuid::now_v7(),
        facility_id,
        count_id,
        batch_id,
        drug_id,
        system_qty,
        counted_qty,
        reason
    )
    .execute(c)
    .await?;
    Ok(())
}

/// Every document of the pharmacy store, newest first.
pub async fn documents(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Option<Uuid>,
    kind: Option<&str>,
    limit: i64,
) -> sqlx::Result<Vec<DocRow>> {
    sqlx::query_as!(
        DocRow,
        "SELECT x.id AS \"id!\", x.kind AS \"kind!\", x.number AS \"number!\",
                x.store_name AS \"store_name!\", x.other_name, x.reference, x.note,
                x.user_name AS \"user_name!\", x.created_at AS \"created_at!\",
                x.item_count AS \"item_count!\", x.reason, x.verified_by_name, x.verified_at,
                x.verify_note
         FROM (
         SELECT r.id, 'receipt' AS kind, r.number,
                s.name AS store_name, sp.name AS other_name,
                r.invoice_no AS reference, r.note, a.display_name AS user_name,
                r.received_at AS created_at,
                (SELECT count(*) FROM pharmacy.receipt_item i WHERE i.receipt_id = r.id) AS item_count,
                NULL::text AS reason, v.display_name AS verified_by_name, r.verified_at,
                r.verify_note
         FROM pharmacy.receipt r
         JOIN pharmacy.store s ON s.id = r.store_id
         JOIN pharmacy.supplier sp ON sp.id = r.supplier_id
         JOIN iam.user_account a ON a.id = r.received_by
         LEFT JOIN iam.user_account v ON v.id = r.verified_by
         WHERE r.facility_id = $1 AND ($3::uuid IS NULL OR r.id = $3)
         UNION ALL
         SELECT t.id, 'transfer', t.number, s.name, s2.name, q.number, t.note, a.display_name,
                t.created_at,
                (SELECT count(*) FROM pharmacy.transfer_item i WHERE i.transfer_id = t.id),
                NULL, NULL, NULL, NULL
         FROM pharmacy.transfer t
         LEFT JOIN pharmacy.stock_request q ON q.id = t.request_id
         JOIN pharmacy.store s ON s.id = t.from_store_id
         JOIN pharmacy.store s2 ON s2.id = t.to_store_id
         JOIN iam.user_account a ON a.id = t.created_by
         WHERE t.facility_id = $1 AND ($3::uuid IS NULL OR t.id = $3)
         UNION ALL
         SELECT k.id, 'stock_count', k.number, s.name, NULL, NULL, k.note, a.display_name,
                k.posted_at,
                (SELECT count(*) FROM pharmacy.stock_count_item i WHERE i.stock_count_id = k.id),
                NULL, NULL, NULL, NULL
         FROM pharmacy.stock_count k
         JOIN pharmacy.store s ON s.id = k.store_id
         JOIN iam.user_account a ON a.id = k.counted_by
         WHERE k.facility_id = $1 AND ($3::uuid IS NULL OR k.id = $3)
         UNION ALL
         SELECT d.id, d.kind, d.number, s.name, coalesce(u.name, d.party, sp.name),
                coalesce(q.number, r.number), d.note, a.display_name, d.created_at,
                (SELECT count(*) FROM pharmacy.stock_document_item i WHERE i.document_id = d.id),
                d.reason, NULL, NULL, NULL
         FROM pharmacy.stock_document d
         JOIN pharmacy.store s ON s.id = d.store_id
         JOIN iam.user_account a ON a.id = d.created_by
         LEFT JOIN core.unit u ON u.id = d.unit_id
         LEFT JOIN pharmacy.receipt r ON r.id = d.receipt_id
         LEFT JOIN pharmacy.supplier sp ON sp.id = r.supplier_id
         LEFT JOIN pharmacy.stock_request q ON q.id = d.request_id
         WHERE d.facility_id = $1 AND ($3::uuid IS NULL OR d.id = $3)
         ) x
         WHERE $4::text IS NULL OR x.kind = $4
         ORDER BY x.created_at DESC
         LIMIT $2",
        facility_id,
        limit,
        id,
        kind
    )
    .fetch_all(c)
    .await
}

/// One line of a document: which drug and batch, how much.
#[derive(Debug, Clone)]
pub struct DocLineRow {
    pub batch_id: Uuid,
    pub drug_id: Uuid,
    pub drug_name: String,
    pub unit: String,
    pub batch_no: String,
    pub expiry_date: Date,
    pub quantity: Decimal,
    pub unit_cost: Option<Decimal>,
    pub system_qty: Option<Decimal>,
    pub reason: Option<String>,
}

/// The lines of a document.
pub async fn document_lines(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Uuid,
) -> sqlx::Result<Vec<DocLineRow>> {
    sqlx::query_as!(
        DocLineRow,
        "SELECT x.batch_id AS \"batch_id!\", x.drug_id AS \"drug_id!\", d.name AS \"drug_name!\", d.unit AS \"unit!\", b.batch_no AS \"batch_no!\",
                b.expiry_date AS \"expiry_date!\", x.quantity AS \"quantity!\", x.unit_cost,
                x.system_qty, x.reason
         FROM (
             SELECT batch_id, drug_id, quantity, unit_cost, NULL::numeric AS system_qty,
                    NULL::text AS reason
             FROM pharmacy.receipt_item WHERE facility_id = $1 AND receipt_id = $2
             UNION ALL
             SELECT batch_id, drug_id, quantity, NULL, NULL, NULL
             FROM pharmacy.transfer_item WHERE facility_id = $1 AND transfer_id = $2
             UNION ALL
             SELECT batch_id, drug_id, counted_qty, NULL, system_qty, reason
             FROM pharmacy.stock_count_item WHERE facility_id = $1 AND stock_count_id = $2
             UNION ALL
             SELECT batch_id, drug_id, quantity, unit_cost, NULL, NULL
             FROM pharmacy.stock_document_item WHERE facility_id = $1 AND document_id = $2
         ) x
         JOIN pharmacy.drug d ON d.id = x.drug_id
         JOIN pharmacy.batch b ON b.id = x.batch_id
         ORDER BY d.name, b.expiry_date",
        facility_id,
        id
    )
    .fetch_all(c)
    .await
}

pub async fn insert_dispense_batch(
    c: &mut PgConnection,
    facility_id: Uuid,
    dispense_item_id: Uuid,
    store_id: Uuid,
    batch_id: Uuid,
    quantity: Decimal,
) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO pharmacy.dispense_batch (id, facility_id, dispense_item_id, store_id, batch_id,
                quantity)
         VALUES ($1, $2, $3, $4, $5, $6)",
        Uuid::now_v7(),
        facility_id,
        dispense_item_id,
        store_id,
        batch_id,
        quantity
    )
    .execute(c)
    .await?;
    Ok(())
}

/// Batch numbers given for each dispensed item of a dispense.
#[derive(Debug, Clone)]
pub struct DispenseBatchRow {
    pub dispense_item_id: Uuid,
    pub batch_no: String,
    pub expiry_date: Date,
    pub quantity: Decimal,
}

pub async fn dispense_batches(
    c: &mut PgConnection,
    facility_id: Uuid,
    dispense_id: Uuid,
) -> sqlx::Result<Vec<DispenseBatchRow>> {
    sqlx::query_as!(
        DispenseBatchRow,
        "SELECT db.dispense_item_id, b.batch_no, b.expiry_date, db.quantity
         FROM pharmacy.dispense_batch db
         JOIN pharmacy.dispense_item di ON di.id = db.dispense_item_id
         JOIN pharmacy.batch b ON b.id = db.batch_id
         WHERE db.facility_id = $1 AND di.dispense_id = $2
         ORDER BY b.expiry_date",
        facility_id,
        dispense_id
    )
    .fetch_all(c)
    .await
}
