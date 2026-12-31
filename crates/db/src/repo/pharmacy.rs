// SPDX-License-Identifier: AGPL-3.0-or-later
//! The drug list of a facility.

use rust_decimal::Decimal;
use sqlx::PgConnection;
use time::{Date, OffsetDateTime};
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
    pub min_stock: Decimal,
    pub kind: String,
    pub drug_class: Option<String>,
    pub category: Option<String>,
    pub manufacturer: Option<String>,
    pub purchase_unit: Option<String>,
    pub per_purchase: Decimal,
    pub high_alert: bool,
    /// Who it may be prescribed to; empty for everyone.
    pub payers: Vec<String>,
}

pub async fn insert_drug(c: &mut PgConnection, d: &DrugRow) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO pharmacy.drug (id, facility_id, code, name, generic_name, form, strength,
                unit, price, kfa_code, is_active, min_stock, kind, drug_class, category,
                manufacturer, purchase_unit, per_purchase, high_alert, payers)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16, $17, $18,
                 $19, $20)",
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
        d.is_active,
        d.min_stock,
        d.kind,
        d.drug_class,
        d.category,
        d.manufacturer,
        d.purchase_unit,
        d.per_purchase,
        d.high_alert,
        &d.payers
    )
    .execute(c)
    .await?;
    Ok(())
}

pub async fn update_drug(c: &mut PgConnection, d: &DrugRow) -> sqlx::Result<bool> {
    let done = sqlx::query!(
        "UPDATE pharmacy.drug SET name = $3, generic_name = $4, form = $5, strength = $6,
                unit = $7, price = $8, kfa_code = $9, is_active = $10, min_stock = $11,
                kind = $12, drug_class = $13, category = $14, manufacturer = $15,
                purchase_unit = $16, per_purchase = $17, high_alert = $18, payers = $19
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
        d.is_active,
        d.min_stock,
        d.kind,
        d.drug_class,
        d.category,
        d.manufacturer,
        d.purchase_unit,
        d.per_purchase,
        d.high_alert,
        &d.payers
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
                is_active, min_stock, kind, drug_class, category, manufacturer, purchase_unit,
                per_purchase, high_alert, payers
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
    payer: Option<&str>,
    limit: i64,
) -> sqlx::Result<Vec<DrugRow>> {
    sqlx::query_as!(
        DrugRow,
        "SELECT id, facility_id, code, name, generic_name, form, strength, unit, price, kfa_code,
                is_active, min_stock, kind, drug_class, category, manufacturer, purchase_unit,
                per_purchase, high_alert, payers
         FROM pharmacy.drug
         WHERE facility_id = $1
           AND ($2::text IS NULL OR name ILIKE '%' || $2 || '%' OR generic_name ILIKE '%' || $2 || '%'
                OR code = upper($2))
           AND (NOT $3 OR is_active)
           AND ($5::text IS NULL OR payers = '{}' OR $5 = ANY(payers))
         ORDER BY name
         LIMIT $4",
        facility_id,
        query,
        active_only,
        limit,
        payer
    )
    .fetch_all(c)
    .await
}

// ----- the outpatient pharmacy ---------------------------------------------------

/// A prescription in the pharmacy's work list.
#[derive(Debug, Clone)]
pub struct WorkRow {
    pub prescription_id: Uuid,
    pub visit_id: Uuid,
    pub patient_id: Uuid,
    pub status: String,
    pub submitted_at: Option<OffsetDateTime>,
    pub mrn: String,
    pub patient_name: String,
    pub sex: String,
    pub birth_date: Date,
    pub visit_date: Date,
    pub queue_code: String,
    pub unit_id: Uuid,
    pub unit_name: String,
    pub purpose: String,
    pub prescriber_name: String,
    pub item_count: i64,
    pub reviewed_at: Option<OffsetDateTime>,
    pub dispensed_at: Option<OffsetDateTime>,
}

/// Reads `WorkRow`: the columns and tables every query of it shares, then the
/// rest of the query.
macro_rules! select_work {
    ($rest:literal, $($arg:expr),+ $(,)?) => {
        sqlx::query_as!(
            WorkRow,
            "SELECT rx.id AS prescription_id, rx.visit_id, rx.patient_id, rx.status, rx.submitted_at,
                p.mrn, p.full_name AS patient_name, p.sex, p.birth_date, v.visit_date, v.queue_code,
                v.unit_id, u.name AS unit_name, rx.purpose, a.display_name AS prescriber_name,
                (SELECT count(*) FROM emr.prescription_item i
                 WHERE i.prescription_id = rx.id AND i.removed_at IS NULL) AS \"item_count!\",
                r.reviewed_at AS \"reviewed_at?\", d.dispensed_at AS \"dispensed_at?\"
         FROM emr.prescription rx
         JOIN visit.visit v ON v.id = rx.visit_id
         JOIN patient.patient p ON p.id = rx.patient_id
         JOIN core.unit u ON u.id = v.unit_id
         JOIN iam.user_account a ON a.id = rx.prescriber_id
         LEFT JOIN pharmacy.review r ON r.prescription_id = rx.id
         LEFT JOIN pharmacy.dispense d ON d.prescription_id = rx.id" + $rest,
            $($arg),+
        )
    };
}

/// Prescriptions sent to the pharmacy on a day, oldest first, with those of
/// the day before that still wait.
pub async fn work_list(
    c: &mut PgConnection,
    facility_id: Uuid,
    day: Date,
    status: Option<&str>,
) -> sqlx::Result<Vec<WorkRow>> {
    select_work!(
        "
         JOIN core.facility f ON f.id = rx.facility_id
         WHERE rx.facility_id = $1
           AND ((rx.submitted_at AT TIME ZONE f.time_zone)::date = $2
                OR (rx.status <> 'dispensed'
                    AND (rx.submitted_at AT TIME ZONE f.time_zone)::date = $2::date - 1))
           AND rx.status IN ('submitted', 'reviewed', 'dispensed')
           AND ($3::text IS NULL OR rx.status = $3)
         ORDER BY rx.submitted_at, v.queue_code",
        facility_id,
        day,
        status
    )
    .fetch_all(c)
    .await
}

pub async fn work_row(
    c: &mut PgConnection,
    facility_id: Uuid,
    prescription_id: Uuid,
) -> sqlx::Result<Option<WorkRow>> {
    select_work!(
        "
         WHERE rx.facility_id = $1 AND rx.id = $2",
        facility_id,
        prescription_id
    )
    .fetch_optional(c)
    .await
}

#[derive(Debug, Clone)]
pub struct ReviewRow {
    pub id: Uuid,
    pub facility_id: Uuid,
    pub prescription_id: Uuid,
    pub note: Option<String>,
    pub reviewed_by: Uuid,
    pub reviewer_name: String,
    pub reviewed_at: OffsetDateTime,
}

pub async fn insert_review(c: &mut PgConnection, r: &ReviewRow) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO pharmacy.review (id, facility_id, prescription_id, administrative,
                pharmaceutical, clinical, note, reviewed_by)
         VALUES ($1, $2, $3, true, true, true, $4, $5)",
        r.id,
        r.facility_id,
        r.prescription_id,
        r.note,
        r.reviewed_by
    )
    .execute(c)
    .await?;
    Ok(())
}

pub async fn review_of(
    c: &mut PgConnection,
    facility_id: Uuid,
    prescription_id: Uuid,
) -> sqlx::Result<Option<ReviewRow>> {
    sqlx::query_as!(
        ReviewRow,
        "SELECT r.id, r.facility_id, r.prescription_id, r.note, r.reviewed_by,
                a.display_name AS reviewer_name, r.reviewed_at
         FROM pharmacy.review r JOIN iam.user_account a ON a.id = r.reviewed_by
         WHERE r.facility_id = $1 AND r.prescription_id = $2",
        facility_id,
        prescription_id
    )
    .fetch_optional(c)
    .await
}

#[derive(Debug, Clone)]
pub struct DispenseRow {
    pub id: Uuid,
    pub facility_id: Uuid,
    pub prescription_id: Uuid,
    pub visit_id: Uuid,
    pub dispensed_by: Uuid,
    pub dispenser_name: String,
    pub dispensed_at: OffsetDateTime,
    pub received_by: String,
    pub receiver_relation: String,
    pub counselled: bool,
    pub note: Option<String>,
    /// Embalase, tuslah and the fees of compounding.
    pub service_fee: Decimal,
}

#[derive(Debug, Clone)]
pub struct DispenseItemRow {
    pub id: Uuid,
    pub prescription_item_id: Uuid,
    pub drug_id: Uuid,
    pub drug_name: String,
    pub unit: String,
    pub quantity: Decimal,
    pub unit_price: Decimal,
    pub short_reason: Option<String>,
}

pub async fn insert_dispense(
    c: &mut PgConnection,
    d: &DispenseRow,
    items: &[DispenseItemRow],
) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO pharmacy.dispense (id, facility_id, prescription_id, visit_id, dispensed_by,
                received_by, receiver_relation, counselled, note, service_fee)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)",
        d.id,
        d.facility_id,
        d.prescription_id,
        d.visit_id,
        d.dispensed_by,
        d.received_by,
        d.receiver_relation,
        d.counselled,
        d.note,
        d.service_fee
    )
    .execute(&mut *c)
    .await?;
    for i in items {
        sqlx::query!(
            "INSERT INTO pharmacy.dispense_item (id, facility_id, dispense_id, prescription_item_id,
                    drug_id, drug_name, unit, quantity, unit_price, short_reason)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)",
            i.id,
            d.facility_id,
            d.id,
            i.prescription_item_id,
            i.drug_id,
            i.drug_name,
            i.unit,
            i.quantity,
            i.unit_price,
            i.short_reason
        )
        .execute(&mut *c)
        .await?;
    }
    Ok(())
}

pub async fn dispense_of(
    c: &mut PgConnection,
    facility_id: Uuid,
    prescription_id: Uuid,
) -> sqlx::Result<Option<DispenseRow>> {
    sqlx::query_as!(
        DispenseRow,
        "SELECT d.id, d.facility_id, d.prescription_id, d.visit_id, d.dispensed_by,
                a.display_name AS dispenser_name, d.dispensed_at, d.received_by,
                d.receiver_relation, d.counselled, d.note, d.service_fee
         FROM pharmacy.dispense d JOIN iam.user_account a ON a.id = d.dispensed_by
         WHERE d.facility_id = $1 AND d.prescription_id = $2",
        facility_id,
        prescription_id
    )
    .fetch_optional(c)
    .await
}

pub async fn dispense_items_of(
    c: &mut PgConnection,
    facility_id: Uuid,
    dispense_id: Uuid,
) -> sqlx::Result<Vec<DispenseItemRow>> {
    sqlx::query_as!(
        DispenseItemRow,
        "SELECT di.id, di.prescription_item_id, di.drug_id, di.drug_name, di.unit, di.quantity,
                di.unit_price, di.short_reason
         FROM pharmacy.dispense_item di
         JOIN emr.prescription_item pi ON pi.id = di.prescription_item_id
         WHERE di.facility_id = $1 AND di.dispense_id = $2
         ORDER BY pi.position",
        facility_id,
        dispense_id
    )
    .fetch_all(c)
    .await
}
