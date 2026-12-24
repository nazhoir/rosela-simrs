// SPDX-License-Identifier: AGPL-3.0-or-later
//! The drug list of a facility.

use rust_decimal::Decimal;
use sqlx::PgConnection;
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct DrugRow {
    pub id: Uuid,
    pub facility_id: Uuid,
    pub code: String,
    pub name: String,
    pub generic_name: Option<String>,
    pub form: String,
    pub strength: Option<String>,
    pub unit: String,
    pub price: Decimal,
    pub kfa_code: Option<String>,
    pub is_active: bool,
}

pub async fn insert_drug(c: &mut PgConnection, d: &DrugRow) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO pharmacy.drug (id, facility_id, code, name, generic_name, form, strength,
                unit, price, kfa_code, is_active)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)",
        d.id,
        d.facility_id,
        d.code,
        d.name,
        d.generic_name,
        d.form,
        d.strength,
        d.unit,
        d.price,
        d.kfa_code,
        d.is_active
    )
    .execute(c)
    .await?;
    Ok(())
}

pub async fn update_drug(c: &mut PgConnection, d: &DrugRow) -> sqlx::Result<bool> {
    let done = sqlx::query!(
        "UPDATE pharmacy.drug SET name = $3, generic_name = $4, form = $5, strength = $6,
                unit = $7, price = $8, kfa_code = $9, is_active = $10
         WHERE facility_id = $1 AND id = $2",
        d.facility_id,
        d.id,
        d.name,
        d.generic_name,
        d.form,
        d.strength,
        d.unit,
        d.price,
        d.kfa_code,
        d.is_active
    )
    .execute(c)
    .await?;
    Ok(done.rows_affected() == 1)
}

pub async fn get_drug(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Uuid,
) -> sqlx::Result<Option<DrugRow>> {
    sqlx::query_as!(
        DrugRow,
        "SELECT id, facility_id, code, name, generic_name, form, strength, unit, price, kfa_code,
                is_active
         FROM pharmacy.drug WHERE facility_id = $1 AND id = $2",
        facility_id,
        id
    )
    .fetch_optional(c)
    .await
}

/// Drugs by name, generic name or code; all when the query is empty.
pub async fn list_drugs(
    c: &mut PgConnection,
    facility_id: Uuid,
    query: Option<&str>,
    active_only: bool,
    limit: i64,
) -> sqlx::Result<Vec<DrugRow>> {
    sqlx::query_as!(
        DrugRow,
        "SELECT id, facility_id, code, name, generic_name, form, strength, unit, price, kfa_code,
                is_active
         FROM pharmacy.drug
         WHERE facility_id = $1
           AND ($2::text IS NULL OR name ILIKE '%' || $2 || '%' OR generic_name ILIKE '%' || $2 || '%'
                OR code = upper($2))
           AND (NOT $3 OR is_active)
         ORDER BY name
         LIMIT $4",
        facility_id,
        query,
        active_only,
        limit
    )
    .fetch_all(c)
    .await
}
