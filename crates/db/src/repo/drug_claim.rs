// SPDX-License-Identifier: AGPL-3.0-or-later
//! Claims of medicines at Apotek Online.

use rust_decimal::Decimal;
use sqlx::PgConnection;
use time::{Date, OffsetDateTime};
use uuid::Uuid;

/// The prescription a claim is about.
#[derive(Debug, Clone)]
pub struct ClaimableRow {
    pub visit_id: Uuid,
    pub status: String,
    pub prescribed_at: OffsetDateTime,
    pub dispensed_at: Option<OffsetDateTime>,
}

pub async fn claimable(
    c: &mut PgConnection,
    facility_id: Uuid,
    prescription_id: Uuid,
) -> sqlx::Result<Option<ClaimableRow>> {
    sqlx::query_as!(
        ClaimableRow,
        r#"SELECT p.visit_id, p.status, COALESCE(p.submitted_at, p.created_at) AS "prescribed_at!",
                (SELECT max(d.dispensed_at) FROM pharmacy.dispense d
                 WHERE d.prescription_id = p.id) AS dispensed_at
         FROM emr.prescription p WHERE p.facility_id = $1 AND p.id = $2"#,
        facility_id,
        prescription_id
    )
    .fetch_optional(c)
    .await
}

#[derive(Debug, Clone)]
pub struct DrugClaimRow {
    pub prescription_id: Uuid,
    pub visit_id: Uuid,
    pub sep_number: String,
    pub claim_number: String,
    pub receipt_number: String,
    pub kind: String,
    pub repeatable: bool,
    pub handed_on: Date,
}

pub async fn claim(
    c: &mut PgConnection,
    facility_id: Uuid,
    prescription_id: Uuid,
) -> sqlx::Result<Option<DrugClaimRow>> {
    sqlx::query_as!(
        DrugClaimRow,
        "SELECT prescription_id, visit_id, sep_number, claim_number, receipt_number, kind,
                repeatable, handed_on
         FROM integration.drug_claim WHERE facility_id = $1 AND prescription_id = $2",
        facility_id,
        prescription_id
    )
    .fetch_optional(c)
    .await
}

/// The next receipt number: five digits, starting over after 99999.
pub async fn next_receipt(c: &mut PgConnection, facility_id: Uuid) -> sqlx::Result<String> {
    sqlx::query_scalar!(
        r#"SELECT lpad(((COALESCE(
             (SELECT receipt_number::integer FROM integration.drug_claim
              WHERE facility_id = $1 AND receipt_number ~ '^[0-9]{5}$'
              ORDER BY created_at DESC LIMIT 1), 0) % 99999) + 1)::text, 5, '0') AS "next!""#,
        facility_id
    )
    .fetch_one(c)
    .await
}

pub async fn insert_claim(
    c: &mut PgConnection,
    facility_id: Uuid,
    x: &DrugClaimRow,
    by: Uuid,
) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO integration.drug_claim (prescription_id, facility_id, visit_id, sep_number,
             claim_number, receipt_number, kind, repeatable, handed_on, created_by)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)",
        x.prescription_id,
        facility_id,
        x.visit_id,
        x.sep_number,
        x.claim_number,
        x.receipt_number,
        x.kind,
        x.repeatable,
        x.handed_on,
        by
    )
    .execute(c)
    .await?;
    Ok(())
}

pub async fn delete_claim(
    c: &mut PgConnection,
    facility_id: Uuid,
    prescription_id: Uuid,
) -> sqlx::Result<()> {
    sqlx::query!(
        "DELETE FROM integration.drug_claim WHERE facility_id = $1 AND prescription_id = $2",
        facility_id,
        prescription_id
    )
    .execute(c)
    .await?;
    Ok(())
}

#[derive(Debug, Clone)]
pub struct DrugClaimItemRow {
    pub dispense_item_id: Uuid,
    pub name: String,
    pub quantity: i32,
    pub days: i32,
    pub state: String,
    pub message: Option<String>,
}

pub async fn claim_items(
    c: &mut PgConnection,
    facility_id: Uuid,
    prescription_id: Uuid,
) -> sqlx::Result<Vec<DrugClaimItemRow>> {
    sqlx::query_as!(
        DrugClaimItemRow,
        "SELECT dispense_item_id, name, quantity, days, state, message
         FROM integration.drug_claim_item WHERE facility_id = $1 AND prescription_id = $2
         ORDER BY name",
        facility_id,
        prescription_id
    )
    .fetch_all(c)
    .await
}

pub async fn save_claim_item(
    c: &mut PgConnection,
    facility_id: Uuid,
    prescription_id: Uuid,
    i: &DrugClaimItemRow,
) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO integration.drug_claim_item (prescription_id, dispense_item_id, facility_id,
             name, quantity, days, state, message)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
         ON CONFLICT (prescription_id, dispense_item_id) DO UPDATE
         SET quantity = EXCLUDED.quantity, days = EXCLUDED.days, state = EXCLUDED.state,
             message = EXCLUDED.message, updated_at = now()",
        prescription_id,
        i.dispense_item_id,
        facility_id,
        i.name,
        i.quantity,
        i.days,
        i.state,
        i.message
    )
    .execute(c)
    .await?;
    Ok(())
}

/// A claim in the list, with when its medicines run out.
#[derive(Debug, Clone)]
pub struct DrugClaimEntryRow {
    pub prescription_id: Uuid,
    pub patient_name: String,
    pub mrn: String,
    pub phone: Option<String>,
    pub sep_number: String,
    pub claim_number: String,
    pub kind: String,
    pub repeatable: bool,
    pub handed_on: Date,
    pub items: i64,
    pub unsent: i64,
    pub amount: Decimal,
    pub runs_out_on: Option<Date>,
    /// The patient has a later claim of the same kind.
    pub repeated: bool,
}

pub async fn claims(
    c: &mut PgConnection,
    facility_id: Uuid,
    from: Date,
    to: Date,
) -> sqlx::Result<Vec<DrugClaimEntryRow>> {
    sqlx::query_as!(
        DrugClaimEntryRow,
        r#"SELECT x.prescription_id, p.full_name AS patient_name, p.mrn, p.phone, x.sep_number,
                x.claim_number, x.kind, x.repeatable, x.handed_on,
                i.items AS "items!", i.unsent AS "unsent!", i.amount AS "amount!",
                (x.handed_on + i.days) AS runs_out_on,
                EXISTS (SELECT 1 FROM integration.drug_claim y
                        JOIN visit.visit w ON w.id = y.visit_id
                        WHERE y.facility_id = $1 AND w.patient_id = v.patient_id
                          AND y.kind = x.kind AND y.handed_on > x.handed_on) AS "repeated!"
         FROM integration.drug_claim x
         JOIN visit.visit v ON v.id = x.visit_id
         JOIN patient.patient p ON p.id = v.patient_id
         CROSS JOIN LATERAL (
             SELECT count(*) AS items, count(*) FILTER (WHERE ci.state <> 'sent') AS unsent,
                    COALESCE(sum(ci.quantity * di.unit_price), 0) AS amount,
                    max(ci.days) AS days
             FROM integration.drug_claim_item ci
             JOIN pharmacy.dispense_item di ON di.id = ci.dispense_item_id
             WHERE ci.prescription_id = x.prescription_id) i
         WHERE x.facility_id = $1 AND x.handed_on BETWEEN $2 AND $3
         ORDER BY x.handed_on DESC, x.created_at DESC"#,
        facility_id,
        from,
        to
    )
    .fetch_all(c)
    .await
}
