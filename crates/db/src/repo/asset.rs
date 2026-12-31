// SPDX-License-Identifier: AGPL-3.0-or-later
//! Equipment and buildings, where they are, and the work done on them.

use rust_decimal::Decimal;
use sqlx::PgConnection;
use time::{Date, OffsetDateTime};
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct AssetRow {
    pub id: Uuid,
    pub facility_id: Uuid,
    pub number: String,
    pub name: String,
    pub kind: String,
    pub category: Option<String>,
    pub brand: Option<String>,
    pub maker: Option<String>,
    pub model: Option<String>,
    pub serial_no: Option<String>,
    pub source: String,
    pub supplier_id: Option<Uuid>,
    pub supplier_name: Option<String>,
    pub acquired_on: Option<Date>,
    pub price: Option<Decimal>,
    pub warranty_until: Option<Date>,
    pub maintenance_months: Option<i16>,
    pub maintenance_due: Option<Date>,
    pub calibration_months: Option<i16>,
    pub calibration_due: Option<Date>,
    pub sterile_days: Option<i16>,
    pub sterile_until: Option<Date>,
    pub condition: String,
    pub status: String,
    pub unit_id: Option<Uuid>,
    pub unit_name: Option<String>,
    pub place: Option<String>,
    pub note: Option<String>,
}

pub async fn insert(c: &mut PgConnection, r: &AssetRow, by: Uuid) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO asset.asset (id, facility_id, number, name, kind, category, brand, maker, model, serial_no, source, supplier_id, acquired_on,
                price, warranty_until, maintenance_months, maintenance_due, calibration_months, calibration_due, sterile_days,
                sterile_until, condition, status, unit_id, place, note, created_by)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16, $17, $18, $19, $20, $21, $22, $23, $24, $25, $26, $27)",
        r.id,
        r.facility_id,
        r.number,
        r.name,
        r.kind,
        r.category,
        r.brand,
        r.maker,
        r.model,
        r.serial_no,
        r.source,
        r.supplier_id,
        r.acquired_on,
        r.price,
        r.warranty_until,
        r.maintenance_months,
        r.maintenance_due,
        r.calibration_months,
        r.calibration_due,
        r.sterile_days,
        r.sterile_until,
        r.condition,
        r.status,
        r.unit_id,
        r.place,
        r.note,
        by
    )
    .execute(c)
    .await?;
    Ok(())
}

/// Saves everything about a piece.
pub async fn update(c: &mut PgConnection, r: &AssetRow) -> sqlx::Result<()> {
    sqlx::query!(
        "UPDATE asset.asset SET number = $3, name = $4, kind = $5, category = $6,
                brand = $7, maker = $8, model = $9, serial_no = $10,
                source = $11, supplier_id = $12, acquired_on = $13, price = $14,
                warranty_until = $15, maintenance_months = $16, maintenance_due = $17, calibration_months = $18,
                calibration_due = $19, sterile_days = $20, sterile_until = $21, condition = $22,
                status = $23, unit_id = $24, place = $25, note = $26
         WHERE id = $1 AND facility_id = $2",
        r.id,
        r.facility_id,
        r.number,
        r.name,
        r.kind,
        r.category,
        r.brand,
        r.maker,
        r.model,
        r.serial_no,
        r.source,
        r.supplier_id,
        r.acquired_on,
        r.price,
        r.warranty_until,
        r.maintenance_months,
        r.maintenance_due,
        r.calibration_months,
        r.calibration_due,
        r.sterile_days,
        r.sterile_until,
        r.condition,
        r.status,
        r.unit_id,
        r.place,
        r.note
    )
    .execute(c)
    .await?;
    Ok(())
}

/// Every piece, or one.
pub async fn assets(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Option<Uuid>,
) -> sqlx::Result<Vec<AssetRow>> {
    sqlx::query_as!(
        AssetRow,
        r#"SELECT a.id, a.facility_id, a.number, a.name, a.kind, a.category, a.brand, a.maker, a.model, a.serial_no, a.source, a.supplier_id,
                  s.name AS "supplier_name?", a.acquired_on, a.price, a.warranty_until, a.maintenance_months,
                  a.maintenance_due, a.calibration_months, a.calibration_due, a.sterile_days, a.sterile_until,
                  a.condition, a.status, a.unit_id, u.name AS "unit_name?", a.place, a.note
           FROM asset.asset a
           LEFT JOIN pharmacy.supplier s ON s.id = a.supplier_id
           LEFT JOIN core.unit u ON u.id = a.unit_id
           WHERE a.facility_id = $1 AND ($2::uuid IS NULL OR a.id = $2)
           ORDER BY a.name, a.number"#,
        facility_id,
        id
    )
    .fetch_all(c)
    .await
}

/// Locks a piece until the end of the transaction. False when unknown.
pub async fn lock(c: &mut PgConnection, facility_id: Uuid, id: Uuid) -> sqlx::Result<bool> {
    let found = sqlx::query_scalar!(
        "SELECT id FROM asset.asset WHERE facility_id = $1 AND id = $2 FOR UPDATE",
        facility_id,
        id
    )
    .fetch_optional(c)
    .await?;
    Ok(found.is_some())
}

#[derive(Debug, Clone)]
pub struct MovementRow {
    pub kind: String,
    pub unit_id: Option<Uuid>,
    pub unit_name: Option<String>,
    pub place: Option<String>,
    pub borrower: Option<String>,
    pub due_back: Option<Date>,
    pub note: Option<String>,
    pub recorded_by: String,
    pub created_at: OffsetDateTime,
}

pub async fn insert_movement(
    c: &mut PgConnection,
    facility_id: Uuid,
    asset_id: Uuid,
    r: &MovementRow,
) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO asset.movement (id, facility_id, asset_id, kind, unit_id, place, borrower,
                due_back, note, recorded_by)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)",
        Uuid::now_v7(),
        facility_id,
        asset_id,
        r.kind,
        r.unit_id,
        r.place,
        r.borrower,
        r.due_back,
        r.note,
        r.recorded_by
    )
    .execute(c)
    .await?;
    Ok(())
}

pub async fn movements(
    c: &mut PgConnection,
    facility_id: Uuid,
    asset_id: Uuid,
) -> sqlx::Result<Vec<MovementRow>> {
    sqlx::query_as!(
        MovementRow,
        r#"SELECT m.kind, m.unit_id, u.name AS "unit_name?", m.place, m.borrower, m.due_back,
                  m.note, m.recorded_by, m.created_at
           FROM asset.movement m LEFT JOIN core.unit u ON u.id = m.unit_id
           WHERE m.facility_id = $1 AND m.asset_id = $2 ORDER BY m.created_at DESC, m.id DESC"#,
        facility_id,
        asset_id
    )
    .fetch_all(c)
    .await
}

#[derive(Debug, Clone)]
pub struct WorkRow {
    pub id: Uuid,
    pub number: String,
    pub kind: String,
    pub asset_id: Option<Uuid>,
    pub asset_number: Option<String>,
    pub asset_name: Option<String>,
    pub subject: Option<String>,
    pub unit_id: Option<Uuid>,
    pub unit_name: Option<String>,
    pub urgent: bool,
    pub description: String,
    pub status: String,
    pub requested_by: Uuid,
    pub requested_by_name: String,
    pub requested_at: OffsetDateTime,
    pub started_at: Option<OffsetDateTime>,
    pub finished_at: Option<OffsetDateTime>,
    pub outside: Option<bool>,
    pub done_by: Option<String>,
    pub cost: Option<Decimal>,
    pub result: Option<String>,
}

pub async fn next_work(c: &mut PgConnection, facility_id: Uuid, year: i32) -> sqlx::Result<i32> {
    sqlx::query_scalar!(
        "INSERT INTO asset.work_counter (facility_id, year, last_value) VALUES ($1, $2, 1)
         ON CONFLICT (facility_id, year)
         DO UPDATE SET last_value = asset.work_counter.last_value + 1
         RETURNING last_value",
        facility_id,
        year
    )
    .fetch_one(c)
    .await
}

pub async fn insert_work(c: &mut PgConnection, facility_id: Uuid, r: &WorkRow) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO asset.work (id, facility_id, number, kind, asset_id, subject, unit_id, urgent,
                description, status, requested_by, requested_by_name)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12)",
        r.id,
        facility_id,
        r.number,
        r.kind,
        r.asset_id,
        r.subject,
        r.unit_id,
        r.urgent,
        r.description,
        r.status,
        r.requested_by,
        r.requested_by_name
    )
    .execute(c)
    .await?;
    Ok(())
}

pub async fn update_work(c: &mut PgConnection, facility_id: Uuid, r: &WorkRow) -> sqlx::Result<()> {
    sqlx::query!(
        "UPDATE asset.work SET status = $3, started_at = $4, finished_at = $5, outside = $6,
                done_by = $7, cost = $8, result = $9
         WHERE facility_id = $1 AND id = $2",
        facility_id,
        r.id,
        r.status,
        r.started_at,
        r.finished_at,
        r.outside,
        r.done_by,
        r.cost,
        r.result
    )
    .execute(c)
    .await?;
    Ok(())
}

#[derive(Debug, Clone, Copy, Default)]
pub struct WorkFilter<'a> {
    pub id: Option<Uuid>,
    pub asset_id: Option<Uuid>,
    pub kind: Option<&'a str>,
    pub status: Option<&'a str>,
    /// Only what this account asked for.
    pub requested_by: Option<Uuid>,
}

/// Work, what still waits first and the newest first in both.
pub async fn work(
    c: &mut PgConnection,
    facility_id: Uuid,
    f: WorkFilter<'_>,
    limit: i64,
) -> sqlx::Result<Vec<WorkRow>> {
    sqlx::query_as!(
        WorkRow,
        r#"SELECT w.id, w.number, w.kind, w.asset_id, a.number AS "asset_number?",
                  a.name AS "asset_name?", w.subject, w.unit_id, u.name AS "unit_name?", w.urgent,
                  w.description, w.status, w.requested_by, w.requested_by_name, w.requested_at,
                  w.started_at, w.finished_at, w.outside, w.done_by, w.cost, w.result
           FROM asset.work w
           LEFT JOIN asset.asset a ON a.id = w.asset_id
           LEFT JOIN core.unit u ON u.id = w.unit_id
           WHERE w.facility_id = $1
             AND ($2::uuid IS NULL OR w.id = $2)
             AND ($3::uuid IS NULL OR w.asset_id = $3)
             AND ($4::text IS NULL OR w.kind = $4)
             AND ($5::text IS NULL OR w.status = $5)
             AND ($6::uuid IS NULL OR w.requested_by = $6)
           ORDER BY w.status NOT IN ('requested', 'in_progress'), w.requested_at DESC, w.id DESC
           LIMIT $7"#,
        facility_id,
        f.id,
        f.asset_id,
        f.kind,
        f.status,
        f.requested_by,
        limit
    )
    .fetch_all(c)
    .await
}
