// SPDX-License-Identifier: AGPL-3.0-or-later
//! Drugs of a visit after the handover: doses given, goods used without a
//! prescription, returns from the ward; and what decides the price of a drug.

use rust_decimal::Decimal;
use sqlx::PgConnection;
use time::OffsetDateTime;
use uuid::Uuid;

// ----- prices ---------------------------------------------------------------------------

#[derive(Debug, Clone, Default)]
pub struct PriceSettingRow {
    pub round_to: Decimal,
    pub packaging_fee: Decimal,
    pub service_fee: Decimal,
    /// Part of the prices already.
    pub vat_percent: Decimal,
}

pub async fn price_setting(
    c: &mut PgConnection,
    facility_id: Uuid,
) -> sqlx::Result<PriceSettingRow> {
    Ok(sqlx::query_as!(
        PriceSettingRow,
        "SELECT round_to, packaging_fee, service_fee, vat_percent FROM pharmacy.price_setting
         WHERE facility_id = $1",
        facility_id
    )
    .fetch_optional(c)
    .await?
    .unwrap_or_default())
}

#[derive(Debug, Clone)]
pub struct PriceRuleRow {
    pub care: Option<String>,
    pub payer: Option<String>,
    pub care_class: Option<String>,
    pub drug_kind: Option<String>,
    pub basis: String,
    pub percent: Decimal,
}

pub async fn price_rules(
    c: &mut PgConnection,
    facility_id: Uuid,
) -> sqlx::Result<Vec<PriceRuleRow>> {
    sqlx::query_as!(
        PriceRuleRow,
        "SELECT care, payer, care_class, drug_kind, basis, percent FROM pharmacy.price_rule
         WHERE facility_id = $1
         ORDER BY payer NULLS FIRST, care_class NULLS FIRST, care NULLS FIRST, drug_kind NULLS FIRST",
        facility_id
    )
    .fetch_all(c)
    .await
}

#[derive(Debug, Clone)]
pub struct MethodRow {
    pub name: String,
    pub unit: String,
    pub fee: Decimal,
}

pub async fn compounding_methods(
    c: &mut PgConnection,
    facility_id: Uuid,
) -> sqlx::Result<Vec<MethodRow>> {
    sqlx::query_as!(
        MethodRow,
        "SELECT name, unit, fee FROM pharmacy.compounding_method WHERE facility_id = $1
         ORDER BY name",
        facility_id
    )
    .fetch_all(c)
    .await
}

/// Replaces everything that decides prices.
pub async fn save_prices(
    c: &mut PgConnection,
    facility_id: Uuid,
    setting: &PriceSettingRow,
    rules: &[PriceRuleRow],
    methods: &[MethodRow],
) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO pharmacy.price_setting (facility_id, round_to, packaging_fee, service_fee,
                                             vat_percent)
         VALUES ($1, $2, $3, $4, $5)
         ON CONFLICT (facility_id) DO UPDATE SET round_to = excluded.round_to,
             packaging_fee = excluded.packaging_fee, service_fee = excluded.service_fee,
             vat_percent = excluded.vat_percent",
        facility_id,
        setting.round_to,
        setting.packaging_fee,
        setting.service_fee,
        setting.vat_percent
    )
    .execute(&mut *c)
    .await?;
    sqlx::query!(
        "DELETE FROM pharmacy.price_rule WHERE facility_id = $1",
        facility_id
    )
    .execute(&mut *c)
    .await?;
    for r in rules {
        sqlx::query!(
            "INSERT INTO pharmacy.price_rule (id, facility_id, care, payer, care_class, drug_kind,
                    basis, percent)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
            Uuid::now_v7(),
            facility_id,
            r.care,
            r.payer,
            r.care_class,
            r.drug_kind,
            r.basis,
            r.percent
        )
        .execute(&mut *c)
        .await?;
    }
    sqlx::query!(
        "DELETE FROM pharmacy.compounding_method WHERE facility_id = $1",
        facility_id
    )
    .execute(&mut *c)
    .await?;
    for m in methods {
        sqlx::query!(
            "INSERT INTO pharmacy.compounding_method (id, facility_id, name, unit, fee)
             VALUES ($1, $2, $3, $4, $5)",
            Uuid::now_v7(),
            facility_id,
            m.name,
            m.unit,
            m.fee
        )
        .execute(&mut *c)
        .await?;
    }
    Ok(())
}

/// The last price paid for a unit of a drug; nothing when it was never
/// bought.
pub async fn last_cost(c: &mut PgConnection, drug_id: Uuid) -> sqlx::Result<Decimal> {
    Ok(sqlx::query_scalar!(
        "SELECT i.unit_cost FROM pharmacy.receipt_item i
         JOIN pharmacy.receipt r ON r.id = i.receipt_id
         WHERE i.drug_id = $1 ORDER BY r.received_at DESC LIMIT 1",
        drug_id
    )
    .fetch_optional(c)
    .await?
    .unwrap_or_default())
}

#[derive(Debug, Clone)]
pub struct VisitCareRow {
    pub payer: String,
    pub admitted: bool,
    pub emergency: bool,
    /// The class of the last bed.
    pub care_class: Option<String>,
}

/// The kind of care of a visit, for its prices.
pub async fn care_of_visit(
    c: &mut PgConnection,
    facility_id: Uuid,
    visit_id: Uuid,
) -> sqlx::Result<Option<VisitCareRow>> {
    sqlx::query_as!(
        VisitCareRow,
        r#"SELECT v.payer,
                  EXISTS (SELECT FROM inpatient.admission a WHERE a.visit_id = v.id) AS "admitted!",
                  EXISTS (SELECT FROM emergency.arrival e WHERE e.visit_id = v.id) AS "emergency!",
                  (SELECT s.care_class FROM inpatient.bed_stay s WHERE s.visit_id = v.id
                   ORDER BY s.started_at DESC LIMIT 1) AS care_class
           FROM visit.visit v WHERE v.facility_id = $1 AND v.id = $2"#,
        facility_id,
        visit_id
    )
    .fetch_optional(c)
    .await
}

// ----- the drugs of a visit ----------------------------------------------------------------

/// A drug handed over for a visit, with what became of it.
#[derive(Debug, Clone)]
pub struct HandedRow {
    pub id: Uuid,
    pub compound_id: Option<Uuid>,
    pub purpose: String,
    pub drug_name: String,
    pub unit: String,
    pub dose: String,
    pub frequency: String,
    pub route: String,
    pub instructions: Option<String>,
    pub high_alert: bool,
    pub dispensed_at: OffsetDateTime,
    pub quantity: Decimal,
    pub given: Decimal,
    pub returned: Decimal,
}

pub async fn handed_over(
    c: &mut PgConnection,
    facility_id: Uuid,
    visit_id: Uuid,
) -> sqlx::Result<Vec<HandedRow>> {
    sqlx::query_as!(
        HandedRow,
        r#"SELECT di.id, pi.compound_id, rx.purpose, di.drug_name, di.unit, pi.dose, pi.frequency,
                  pi.route, pi.instructions, dr.high_alert, d.dispensed_at, di.quantity,
                  (SELECT coalesce(sum(m.quantity), 0) FROM emr.medication_dose m
                   WHERE m.dispense_item_id = di.id AND m.cancelled_at IS NULL) AS "given!",
                  (SELECT coalesce(sum(r.quantity), 0) FROM pharmacy.drug_return_item r
                   WHERE r.dispense_item_id = di.id) AS "returned!"
           FROM pharmacy.dispense d
           JOIN pharmacy.dispense_item di ON di.dispense_id = d.id
           JOIN emr.prescription_item pi ON pi.id = di.prescription_item_id
           JOIN emr.prescription rx ON rx.id = d.prescription_id
           JOIN pharmacy.drug dr ON dr.id = di.drug_id
           WHERE d.facility_id = $1 AND d.visit_id = $2
           ORDER BY d.dispensed_at DESC, pi.position"#,
        facility_id,
        visit_id
    )
    .fetch_all(c)
    .await
}

/// A compounded drug handed over for a visit.
#[derive(Debug, Clone)]
pub struct CompoundHandedRow {
    pub id: Uuid,
    pub purpose: String,
    pub name: String,
    pub method: String,
    pub unit: String,
    pub dose: String,
    pub frequency: String,
    pub route: String,
    pub instructions: Option<String>,
    pub dispensed_at: OffsetDateTime,
    pub quantity: Decimal,
    pub given: Decimal,
}

pub async fn compounds_handed_over(
    c: &mut PgConnection,
    facility_id: Uuid,
    visit_id: Uuid,
) -> sqlx::Result<Vec<CompoundHandedRow>> {
    sqlx::query_as!(
        CompoundHandedRow,
        r#"SELECT k.id, rx.purpose, k.name, k.method, k.unit, k.dose, k.frequency, k.route,
                  k.instructions, d.dispensed_at, k.quantity,
                  (SELECT coalesce(sum(m.quantity), 0) FROM emr.medication_dose m
                   WHERE m.compound_id = k.id AND m.cancelled_at IS NULL) AS "given!"
           FROM pharmacy.dispense d
           JOIN emr.prescription rx ON rx.id = d.prescription_id
           JOIN emr.prescription_compound k ON k.prescription_id = rx.id AND k.removed_at IS NULL
           WHERE d.facility_id = $1 AND d.visit_id = $2
           ORDER BY d.dispensed_at DESC, k.position"#,
        facility_id,
        visit_id
    )
    .fetch_all(c)
    .await
}

#[derive(Debug, Clone)]
pub struct DoseRow {
    pub id: Uuid,
    pub facility_id: Uuid,
    pub visit_id: Uuid,
    pub patient_id: Uuid,
    pub dispense_item_id: Option<Uuid>,
    pub compound_id: Option<Uuid>,
    pub drug_name: String,
    pub dose: String,
    pub route: String,
    pub status: String,
    pub quantity: Decimal,
    pub given_at: OffsetDateTime,
    pub note: Option<String>,
    pub recorded_by: Uuid,
    pub recorded_by_name: String,
    pub checked_by: Option<Uuid>,
    pub checked_by_name: Option<String>,
    pub cancelled_at: Option<OffsetDateTime>,
    pub cancel_reason: Option<String>,
}

pub async fn insert_dose(c: &mut PgConnection, d: &DoseRow) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO emr.medication_dose (id, facility_id, visit_id, patient_id, dispense_item_id,
                compound_id, drug_name, dose, route, status, quantity, given_at, note, recorded_by,
                checked_by)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15)",
        d.id,
        d.facility_id,
        d.visit_id,
        d.patient_id,
        d.dispense_item_id,
        d.compound_id,
        d.drug_name,
        d.dose,
        d.route,
        d.status,
        d.quantity,
        d.given_at,
        d.note,
        d.recorded_by,
        d.checked_by
    )
    .execute(c)
    .await?;
    Ok(())
}

pub async fn doses(
    c: &mut PgConnection,
    facility_id: Uuid,
    visit_id: Uuid,
) -> sqlx::Result<Vec<DoseRow>> {
    sqlx::query_as!(
        DoseRow,
        r#"SELECT m.id, m.facility_id, m.visit_id, m.patient_id, m.dispense_item_id, m.compound_id,
                  m.drug_name, m.dose, m.route, m.status, m.quantity, m.given_at, m.note,
                  m.recorded_by, a.display_name AS recorded_by_name, m.checked_by,
                  e.full_name AS "checked_by_name?", m.cancelled_at, m.cancel_reason
           FROM emr.medication_dose m JOIN iam.user_account a ON a.id = m.recorded_by
           LEFT JOIN core.employee e ON e.id = m.checked_by
           WHERE m.facility_id = $1 AND m.visit_id = $2
           ORDER BY m.given_at DESC, m.id DESC"#,
        facility_id,
        visit_id
    )
    .fetch_all(c)
    .await
}

/// Cancels a dose that was recorded by mistake and returns its visit;
/// `None` when it was cancelled before or there is no such dose.
pub async fn cancel_dose(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Uuid,
    by: Uuid,
    reason: &str,
) -> sqlx::Result<Option<Uuid>> {
    sqlx::query_scalar!(
        "UPDATE emr.medication_dose SET cancelled_by = $3, cancelled_at = now(), cancel_reason = $4
         WHERE facility_id = $1 AND id = $2 AND cancelled_at IS NULL RETURNING visit_id",
        facility_id,
        id,
        by,
        reason
    )
    .fetch_optional(c)
    .await
}

// ----- used without a prescription ----------------------------------------------------------

#[derive(Debug, Clone)]
pub struct UseRow {
    pub id: Uuid,
    pub facility_id: Uuid,
    pub visit_id: Uuid,
    pub drug_id: Uuid,
    pub drug_name: String,
    pub unit: String,
    pub quantity: Decimal,
    pub unit_price: Decimal,
    pub note: Option<String>,
    pub used_by: Uuid,
    pub used_by_name: String,
    pub used_at: OffsetDateTime,
    pub cancelled_at: Option<OffsetDateTime>,
    pub cancel_reason: Option<String>,
}

pub async fn insert_use(c: &mut PgConnection, u: &UseRow) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO pharmacy.visit_use (id, facility_id, visit_id, drug_id, drug_name, unit,
                quantity, unit_price, note, used_by)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)",
        u.id,
        u.facility_id,
        u.visit_id,
        u.drug_id,
        u.drug_name,
        u.unit,
        u.quantity,
        u.unit_price,
        u.note,
        u.used_by
    )
    .execute(c)
    .await?;
    Ok(())
}

pub async fn uses(
    c: &mut PgConnection,
    facility_id: Uuid,
    visit_id: Uuid,
) -> sqlx::Result<Vec<UseRow>> {
    sqlx::query_as!(
        UseRow,
        "SELECT u.id, u.facility_id, u.visit_id, u.drug_id, u.drug_name, u.unit, u.quantity,
                u.unit_price, u.note, u.used_by, a.display_name AS used_by_name, u.used_at,
                u.cancelled_at, u.cancel_reason
         FROM pharmacy.visit_use u JOIN iam.user_account a ON a.id = u.used_by
         WHERE u.facility_id = $1 AND u.visit_id = $2
         ORDER BY u.used_at DESC, u.id DESC",
        facility_id,
        visit_id
    )
    .fetch_all(c)
    .await
}

/// Cancels a use and returns its visit and drug.
pub async fn cancel_use(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Uuid,
    by: Uuid,
    reason: &str,
) -> sqlx::Result<Option<(Uuid, Uuid)>> {
    let row = sqlx::query!(
        "UPDATE pharmacy.visit_use SET cancelled_by = $3, cancelled_at = now(), cancel_reason = $4
         WHERE facility_id = $1 AND id = $2 AND cancelled_at IS NULL RETURNING visit_id, drug_id",
        facility_id,
        id,
        by,
        reason
    )
    .fetch_optional(c)
    .await?;
    Ok(row.map(|r| (r.visit_id, r.drug_id)))
}

/// The visit of a dose or a use, cancelled or not.
pub async fn visit_of_entry(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Uuid,
) -> sqlx::Result<Option<Uuid>> {
    sqlx::query_scalar!(
        r#"SELECT visit_id AS "visit_id!" FROM (
               SELECT visit_id FROM emr.medication_dose WHERE facility_id = $1 AND id = $2
               UNION ALL
               SELECT visit_id FROM pharmacy.visit_use WHERE facility_id = $1 AND id = $2) x"#,
        facility_id,
        id
    )
    .fetch_optional(c)
    .await
}

/// What a document took out of the stock: store, batch and quantity.
pub async fn taken_for(
    c: &mut PgConnection,
    facility_id: Uuid,
    reference_id: Uuid,
) -> sqlx::Result<Vec<(Uuid, Uuid, Decimal)>> {
    let rows = sqlx::query!(
        "SELECT store_id, batch_id, -quantity AS \"quantity!\" FROM pharmacy.stock_movement
         WHERE facility_id = $1 AND reference_id = $2 AND quantity < 0
         ORDER BY store_id, batch_id",
        facility_id,
        reference_id
    )
    .fetch_all(c)
    .await?;
    Ok(rows
        .into_iter()
        .map(|r| (r.store_id, r.batch_id, r.quantity))
        .collect())
}

// ----- returned from the ward ---------------------------------------------------------------

/// The batches a handed over drug came from and what is left to return of
/// each, the one that expires last first.
pub async fn returnable_batches(
    c: &mut PgConnection,
    facility_id: Uuid,
    dispense_item_id: Uuid,
) -> sqlx::Result<Vec<(Uuid, Uuid, Uuid, Decimal)>> {
    let rows = sqlx::query!(
        r#"SELECT b.store_id, b.batch_id, x.drug_id,
                  b.quantity - coalesce((
                      SELECT sum(r.quantity) FROM pharmacy.drug_return_item r
                      WHERE r.dispense_item_id = b.dispense_item_id AND r.batch_id = b.batch_id
                        AND r.store_id = b.store_id), 0) AS "left!"
           FROM pharmacy.dispense_batch b JOIN pharmacy.batch x ON x.id = b.batch_id
           WHERE b.facility_id = $1 AND b.dispense_item_id = $2
           ORDER BY x.expiry_date DESC, b.batch_id"#,
        facility_id,
        dispense_item_id
    )
    .fetch_all(c)
    .await?;
    Ok(rows
        .into_iter()
        .map(|r| (r.store_id, r.batch_id, r.drug_id, r.left))
        .collect())
}

pub async fn insert_return(
    c: &mut PgConnection,
    id: Uuid,
    facility_id: Uuid,
    number: &str,
    visit_id: Uuid,
    reason: &str,
    by: Uuid,
) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO pharmacy.drug_return (id, facility_id, number, visit_id, reason, created_by)
         VALUES ($1, $2, $3, $4, $5, $6)",
        id,
        facility_id,
        number,
        visit_id,
        reason,
        by
    )
    .execute(c)
    .await?;
    Ok(())
}

pub async fn insert_return_item(
    c: &mut PgConnection,
    facility_id: Uuid,
    return_id: Uuid,
    dispense_item_id: Uuid,
    to: Option<(Uuid, Uuid)>,
    quantity: Decimal,
) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO pharmacy.drug_return_item (id, facility_id, return_id, dispense_item_id,
                store_id, batch_id, quantity)
         VALUES ($1, $2, $3, $4, $5, $6, $7)",
        Uuid::now_v7(),
        facility_id,
        return_id,
        dispense_item_id,
        to.map(|t| t.0),
        to.map(|t| t.1),
        quantity
    )
    .execute(c)
    .await?;
    Ok(())
}

#[derive(Debug, Clone)]
pub struct ReturnedRow {
    pub number: String,
    pub reason: String,
    pub created_by_name: String,
    pub created_at: OffsetDateTime,
    pub drug_name: String,
    pub unit: String,
    pub quantity: Decimal,
}

pub async fn returned(
    c: &mut PgConnection,
    facility_id: Uuid,
    visit_id: Uuid,
) -> sqlx::Result<Vec<ReturnedRow>> {
    sqlx::query_as!(
        ReturnedRow,
        r#"SELECT r.number, r.reason, a.display_name AS created_by_name, r.created_at,
                  di.drug_name, di.unit, sum(i.quantity) AS "quantity!"
           FROM pharmacy.drug_return r
           JOIN pharmacy.drug_return_item i ON i.return_id = r.id
           JOIN pharmacy.dispense_item di ON di.id = i.dispense_item_id
           JOIN iam.user_account a ON a.id = r.created_by
           WHERE r.facility_id = $1 AND r.visit_id = $2
           GROUP BY r.id, a.display_name, di.id
           ORDER BY r.created_at DESC, di.drug_name"#,
        facility_id,
        visit_id
    )
    .fetch_all(c)
    .await
}
