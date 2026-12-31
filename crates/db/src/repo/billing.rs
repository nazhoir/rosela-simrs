// SPDX-License-Identifier: AGPL-3.0-or-later
//! Invoices, their lines and payments of the outpatient cashier.

use rust_decimal::Decimal;
use sqlx::PgConnection;
use time::{Date, OffsetDateTime};
use uuid::Uuid;

// ----- tariffs a polyclinic charges by itself -----------------------------------

#[derive(Debug, Clone)]
pub struct UnitTariffRow {
    pub unit_id: Uuid,
    pub unit_name: String,
    pub registration_tariff_id: Option<Uuid>,
    pub consultation_tariff_id: Option<Uuid>,
}

/// Every polyclinic and ward with the tariffs it charges, if chosen. A ward
/// charges its registration tariff once per stay and its consultation
/// tariff for each day a doctor visited.
pub async fn list_unit_tariffs(
    c: &mut PgConnection,
    facility_id: Uuid,
) -> sqlx::Result<Vec<UnitTariffRow>> {
    sqlx::query_as!(
        UnitTariffRow,
        r#"SELECT u.id AS unit_id, u.name AS unit_name,
                  t.registration_tariff_id AS "registration_tariff_id?",
                  t.consultation_tariff_id AS "consultation_tariff_id?"
           FROM core.unit u
           LEFT JOIN billing.unit_tariff t ON t.unit_id = u.id
           WHERE u.facility_id = $1 AND u.kind IN ('outpatient', 'inpatient')
           ORDER BY u.code"#,
        facility_id
    )
    .fetch_all(c)
    .await
}

pub async fn set_unit_tariff(
    c: &mut PgConnection,
    facility_id: Uuid,
    unit_id: Uuid,
    registration: Option<Uuid>,
    consultation: Option<Uuid>,
) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO billing.unit_tariff (unit_id, facility_id, registration_tariff_id,
                consultation_tariff_id)
         VALUES ($2, $1, $3, $4)
         ON CONFLICT (unit_id) DO UPDATE SET registration_tariff_id = $3,
                consultation_tariff_id = $4, updated_at = now()",
        facility_id,
        unit_id,
        registration,
        consultation
    )
    .execute(c)
    .await?;
    Ok(())
}

/// A tariff that can be charged now, and who did the work.
#[derive(Debug, Clone, Default)]
pub struct Charge {
    pub source_id: Uuid,
    pub description: String,
    pub quantity: Decimal,
    pub unit_price: Decimal,
    /// None for drugs and what the cashier added.
    pub tariff_id: Option<Uuid>,
    pub doctor_id: Option<Uuid>,
    pub nurse_id: Option<Uuid>,
    pub anaesthetist_id: Option<Uuid>,
    pub referrer_id: Option<Uuid>,
}

/// The registration and consultation tariffs of a visit's polyclinic.
pub async fn unit_charges(
    c: &mut PgConnection,
    facility_id: Uuid,
    unit_id: Uuid,
) -> sqlx::Result<(Option<Charge>, Option<Charge>)> {
    let row = sqlx::query!(
        r#"SELECT r.id AS "r_id?", r.name AS "r_name?", r.amount AS "r_amount?",
                  k.id AS "k_id?", k.name AS "k_name?", k.amount AS "k_amount?"
           FROM billing.unit_tariff t
           LEFT JOIN core.tariff r ON r.id = t.registration_tariff_id AND r.is_active
           LEFT JOIN core.tariff k ON k.id = t.consultation_tariff_id AND k.is_active
           WHERE t.facility_id = $1 AND t.unit_id = $2"#,
        facility_id,
        unit_id
    )
    .fetch_optional(c)
    .await?;
    let Some(row) = row else {
        return Ok((None, None));
    };
    let pick = |id: Option<Uuid>, name: Option<String>, amount: Option<Decimal>| match (
        id, name, amount,
    ) {
        (Some(id), Some(name), Some(amount)) => Some(Charge {
            source_id: id,
            description: name,
            quantity: Decimal::ONE,
            unit_price: amount,
            tariff_id: Some(id),
            ..Charge::default()
        }),
        _ => None,
    };
    Ok((
        pick(row.r_id, row.r_name, row.r_amount),
        pick(row.k_id, row.k_name, row.k_amount),
    ))
}

/// Procedures of a visit that carry a tariff.
pub async fn procedure_charges(
    c: &mut PgConnection,
    facility_id: Uuid,
    visit_id: Uuid,
) -> sqlx::Result<Vec<Charge>> {
    sqlx::query_as!(
        Charge,
        r#"SELECT p.id AS source_id, t.name AS description,
                  p.quantity::numeric AS "quantity!", t.amount AS unit_price,
                  t.id AS "tariff_id?", p.doctor_id, p.nurse_id,
                  NULL::uuid AS anaesthetist_id, NULL::uuid AS referrer_id
           FROM emr.procedure p
           JOIN core.tariff t ON t.id = p.tariff_id
           WHERE p.facility_id = $1 AND p.visit_id = $2 AND p.removed_at IS NULL
           ORDER BY p.recorded_at"#,
        facility_id,
        visit_id
    )
    .fetch_all(c)
    .await
}

/// Drugs handed over for a visit and not given back, at the price of the
/// handover, with the fees of the pharmacy, and goods used without a
/// prescription.
pub async fn drug_charges(
    c: &mut PgConnection,
    facility_id: Uuid,
    visit_id: Uuid,
) -> sqlx::Result<Vec<Charge>> {
    sqlx::query_as!(
        Charge,
        r#"SELECT x.source_id AS "source_id!", x.description AS "description!",
                  x.quantity AS "quantity!", x.unit_price AS "unit_price!",
                  NULL::uuid AS tariff_id, NULL::uuid AS doctor_id,
                  NULL::uuid AS nurse_id, NULL::uuid AS anaesthetist_id,
                  NULL::uuid AS referrer_id
           FROM (
               SELECT di.id AS source_id, di.drug_name || ' (' || di.unit || ')' AS description,
                      di.quantity - coalesce((
                          SELECT sum(r.quantity) FROM pharmacy.drug_return_item r
                          WHERE r.dispense_item_id = di.id), 0) AS quantity,
                      di.unit_price, d.dispensed_at AS at, pi.position
               FROM pharmacy.dispense d
               JOIN pharmacy.dispense_item di ON di.dispense_id = d.id
               JOIN emr.prescription_item pi ON pi.id = di.prescription_item_id
               WHERE d.facility_id = $1 AND d.visit_id = $2
               UNION ALL
               SELECT d.id, 'Embalase dan tuslah', 1, d.service_fee, d.dispensed_at, 32767
               FROM pharmacy.dispense d
               WHERE d.facility_id = $1 AND d.visit_id = $2 AND d.service_fee > 0
               UNION ALL
               SELECT u.id, u.drug_name || ' (' || u.unit || ')', u.quantity, u.unit_price,
                      u.used_at, 1
               FROM pharmacy.visit_use u
               WHERE u.facility_id = $1 AND u.visit_id = $2 AND u.cancelled_at IS NULL) x
           WHERE x.quantity > 0
           ORDER BY x.at, x.position"#,
        facility_id,
        visit_id
    )
    .fetch_all(c)
    .await
}

/// Laboratory panels and tests with a tariff from the visit's orders that
/// were not cancelled. A test of a panel with a tariff has none of its own.
/// The responsible doctor leads the work, whoever validated it did it.
pub async fn lab_charges(
    c: &mut PgConnection,
    facility_id: Uuid,
    visit_id: Uuid,
) -> sqlx::Result<Vec<Charge>> {
    sqlx::query_as!(
        Charge,
        r#"SELECT i.source_id AS "source_id!", t.name AS description, 1::numeric AS "quantity!",
                  t.amount AS unit_price, t.id AS "tariff_id?",
                  (SELECT l.employee_id FROM core.service_lead l
                   WHERE l.facility_id = o.facility_id AND l.service = 'laboratory') AS doctor_id,
                  iam.employee_of(o.facility_id, o.validated_by) AS nurse_id,
                  NULL::uuid AS anaesthetist_id,
                  iam.employee_of(o.facility_id, o.ordered_by) AS referrer_id
           FROM lab.order o
           JOIN (SELECT order_id, id AS source_id, tariff_id, position, 0 AS part
                 FROM lab.order_panel
                 UNION ALL
                 SELECT order_id, id, tariff_id, position, 1 FROM lab.order_item) i
             ON i.order_id = o.id
           JOIN core.tariff t ON t.id = i.tariff_id
           WHERE o.facility_id = $1 AND o.visit_id = $2 AND o.status <> 'cancelled'
           ORDER BY o.ordered_at, i.part, i.position"#,
        facility_id,
        visit_id
    )
    .fetch_all(c)
    .await
}

/// Radiology examinations with a tariff from the visit's orders that were
/// not cancelled. The doctor is whoever read it, the responsible doctor
/// until then.
pub async fn radiology_charges(
    c: &mut PgConnection,
    facility_id: Uuid,
    visit_id: Uuid,
) -> sqlx::Result<Vec<Charge>> {
    sqlx::query_as!(
        Charge,
        r#"SELECT o.id AS source_id, t.name AS description, 1::numeric AS "quantity!",
                  t.amount AS unit_price, t.id AS "tariff_id?",
                  coalesce(
                      (SELECT iam.employee_of(r.facility_id, r.reported_by)
                       FROM radiology.report r WHERE r.order_id = o.id
                       ORDER BY r.reported_at DESC LIMIT 1),
                      (SELECT l.employee_id FROM core.service_lead l
                       WHERE l.facility_id = o.facility_id AND l.service = 'radiology')
                  ) AS doctor_id,
                  iam.employee_of(o.facility_id, o.performed_by) AS nurse_id,
                  NULL::uuid AS anaesthetist_id,
                  iam.employee_of(o.facility_id, o.ordered_by) AS referrer_id
           FROM radiology.order o
           JOIN core.tariff t ON t.id = o.tariff_id
           WHERE o.facility_id = $1 AND o.visit_id = $2 AND o.status <> 'cancelled'
           ORDER BY o.ordered_at"#,
        facility_id,
        visit_id
    )
    .fetch_all(c)
    .await
}

/// The status of a visit's prescription, when there is one. When an
/// inpatient visit has several, one still at the pharmacy comes first.
pub async fn prescription_status(
    c: &mut PgConnection,
    facility_id: Uuid,
    visit_id: Uuid,
) -> sqlx::Result<Option<String>> {
    sqlx::query_scalar!(
        "SELECT status FROM emr.prescription WHERE facility_id = $1 AND visit_id = $2
         ORDER BY status IN ('submitted', 'reviewed') DESC, created_at DESC LIMIT 1",
        facility_id,
        visit_id
    )
    .fetch_optional(c)
    .await
}

// ----- invoices ------------------------------------------------------------------

/// The next invoice number of a month; numbers are never reused.
pub async fn next_invoice_value(
    c: &mut PgConnection,
    facility_id: Uuid,
    period: &str,
) -> sqlx::Result<i32> {
    sqlx::query_scalar!(
        "INSERT INTO billing.invoice_sequence (facility_id, period, last_value)
         VALUES ($1, $2, 1)
         ON CONFLICT (facility_id, period) DO UPDATE
             SET last_value = billing.invoice_sequence.last_value + 1
         RETURNING last_value",
        facility_id,
        period
    )
    .fetch_one(c)
    .await
}

#[derive(Debug, Clone)]
pub struct InvoiceRow {
    pub id: Uuid,
    pub facility_id: Uuid,
    pub visit_id: Uuid,
    pub patient_id: Uuid,
    pub number: String,
    pub status: String,
    pub total: Decimal,
    pub created_at: OffsetDateTime,
    pub paid_at: Option<OffsetDateTime>,
    pub voided_at: Option<OffsetDateTime>,
    pub void_reason: Option<String>,
}

pub async fn insert_invoice(
    c: &mut PgConnection,
    i: &InvoiceRow,
    created_by: Uuid,
) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO billing.invoice (id, facility_id, visit_id, patient_id, number, total,
                created_by)
         VALUES ($1, $2, $3, $4, $5, $6, $7)",
        i.id,
        i.facility_id,
        i.visit_id,
        i.patient_id,
        i.number,
        i.total,
        created_by
    )
    .execute(c)
    .await?;
    Ok(())
}

pub async fn get_invoice(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Uuid,
) -> sqlx::Result<Option<InvoiceRow>> {
    sqlx::query_as!(
        InvoiceRow,
        "SELECT id, facility_id, visit_id, patient_id, number, status, total, created_at,
                paid_at, voided_at, void_reason
         FROM billing.invoice WHERE facility_id = $1 AND id = $2",
        facility_id,
        id
    )
    .fetch_optional(c)
    .await
}

/// The invoice in force for a visit (open or paid), locked for change.
pub async fn invoice_of_visit(
    c: &mut PgConnection,
    facility_id: Uuid,
    visit_id: Uuid,
) -> sqlx::Result<Option<InvoiceRow>> {
    sqlx::query_as!(
        InvoiceRow,
        "SELECT id, facility_id, visit_id, patient_id, number, status, total, created_at,
                paid_at, voided_at, void_reason
         FROM billing.invoice
         WHERE facility_id = $1 AND visit_id = $2 AND status <> 'void'
         FOR UPDATE",
        facility_id,
        visit_id
    )
    .fetch_optional(c)
    .await
}

#[derive(Debug, Clone)]
pub struct LineRow {
    pub id: Uuid,
    pub position: i16,
    pub kind: String,
    pub source_id: Option<Uuid>,
    pub description: String,
    pub quantity: Decimal,
    pub unit_price: Decimal,
    pub amount: Decimal,
    pub tariff_id: Option<Uuid>,
    pub doctor_id: Option<Uuid>,
    pub nurse_id: Option<Uuid>,
    pub anaesthetist_id: Option<Uuid>,
    pub referrer_id: Option<Uuid>,
}

/// Replaces the lines of an open invoice and sets its total.
pub async fn replace_lines(
    c: &mut PgConnection,
    facility_id: Uuid,
    invoice_id: Uuid,
    lines: &[LineRow],
    total: Decimal,
) -> sqlx::Result<()> {
    sqlx::query!(
        "UPDATE billing.invoice_line SET removed_at = now()
         WHERE facility_id = $1 AND invoice_id = $2 AND removed_at IS NULL",
        facility_id,
        invoice_id
    )
    .execute(&mut *c)
    .await?;
    for l in lines {
        sqlx::query!(
            "INSERT INTO billing.invoice_line (id, facility_id, invoice_id, position, kind,
                    source_id, description, quantity, unit_price, amount, tariff_id, doctor_id,
                    nurse_id, anaesthetist_id, referrer_id)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15)",
            l.id,
            facility_id,
            invoice_id,
            l.position,
            l.kind,
            l.source_id,
            l.description,
            l.quantity,
            l.unit_price,
            l.amount,
            l.tariff_id,
            l.doctor_id,
            l.nurse_id,
            l.anaesthetist_id,
            l.referrer_id
        )
        .execute(&mut *c)
        .await?;
    }
    sqlx::query!(
        "UPDATE billing.invoice SET total = $3, updated_at = now()
         WHERE facility_id = $1 AND id = $2 AND status = 'open'",
        facility_id,
        invoice_id,
        total
    )
    .execute(c)
    .await?;
    Ok(())
}

pub async fn lines_of(
    c: &mut PgConnection,
    facility_id: Uuid,
    invoice_id: Uuid,
) -> sqlx::Result<Vec<LineRow>> {
    sqlx::query_as!(
        LineRow,
        "SELECT id, position, kind, source_id, description, quantity, unit_price, amount,
                tariff_id, doctor_id, nurse_id, anaesthetist_id, referrer_id
         FROM billing.invoice_line
         WHERE facility_id = $1 AND invoice_id = $2 AND removed_at IS NULL
         ORDER BY position",
        facility_id,
        invoice_id
    )
    .fetch_all(c)
    .await
}

pub async fn mark_paid(c: &mut PgConnection, facility_id: Uuid, id: Uuid) -> sqlx::Result<bool> {
    let done = sqlx::query!(
        "UPDATE billing.invoice SET status = 'paid', paid_at = now(), updated_at = now()
         WHERE facility_id = $1 AND id = $2 AND status = 'open'",
        facility_id,
        id
    )
    .execute(c)
    .await?;
    Ok(done.rows_affected() == 1)
}

pub async fn void(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Uuid,
    by: Uuid,
    reason: &str,
) -> sqlx::Result<bool> {
    let done = sqlx::query!(
        "UPDATE billing.invoice SET status = 'void', voided_at = now(), voided_by = $3,
                void_reason = $4, updated_at = now()
         WHERE facility_id = $1 AND id = $2 AND status <> 'void'",
        facility_id,
        id,
        by,
        reason
    )
    .execute(c)
    .await?;
    Ok(done.rows_affected() == 1)
}

// ----- payments ------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct PaymentRow {
    pub id: Uuid,
    pub facility_id: Uuid,
    pub invoice_id: Uuid,
    pub method: String,
    pub amount: Decimal,
    pub tendered: Option<Decimal>,
    pub change: Option<Decimal>,
    pub edc_reference: Option<String>,
    /// The virtual account number or QRIS reference of a bank payment.
    pub bank_reference: Option<String>,
    pub request_id: Option<Uuid>,
    /// The part the patient's deposit covered.
    pub deposit_amount: Decimal,
    /// The part that stays owed.
    pub receivable_amount: Decimal,
    pub received_by: Uuid,
    pub receiver_name: String,
    pub received_at: OffsetDateTime,
}

pub async fn insert_payment(c: &mut PgConnection, p: &PaymentRow) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO billing.payment (id, facility_id, invoice_id, method, amount, tendered,
                change, edc_reference, bank_reference, request_id, deposit_amount,
                receivable_amount, received_by)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13)",
        p.id,
        p.facility_id,
        p.invoice_id,
        p.method,
        p.amount,
        p.tendered,
        p.change,
        p.edc_reference,
        p.bank_reference,
        p.request_id,
        p.deposit_amount,
        p.receivable_amount,
        p.received_by
    )
    .execute(c)
    .await?;
    Ok(())
}

pub async fn payment_of(
    c: &mut PgConnection,
    facility_id: Uuid,
    invoice_id: Uuid,
) -> sqlx::Result<Option<PaymentRow>> {
    sqlx::query_as!(
        PaymentRow,
        "SELECT p.id, p.facility_id, p.invoice_id, p.method, p.amount, p.tendered, p.change,
                p.edc_reference, p.bank_reference, p.request_id, p.deposit_amount,
                p.receivable_amount, p.received_by,
                a.display_name AS receiver_name, p.received_at
         FROM billing.payment p JOIN iam.user_account a ON a.id = p.received_by
         WHERE p.facility_id = $1 AND p.invoice_id = $2",
        facility_id,
        invoice_id
    )
    .fetch_optional(c)
    .await
}

// ----- the cashier's day -----------------------------------------------------------

/// A visit of the day as the cashier sees it.
#[derive(Debug, Clone)]
pub struct CashierRow {
    pub visit_id: Uuid,
    pub patient_id: Uuid,
    pub mrn: String,
    pub patient_name: String,
    pub payer: String,
    pub unit_name: String,
    pub queue_code: String,
    pub visit_status: String,
    pub prescription_status: Option<String>,
    pub invoice_id: Option<Uuid>,
    pub invoice_number: Option<String>,
    pub invoice_status: Option<String>,
    pub total: Option<Decimal>,
}

/// Visits of a day that were not cancelled or skipped, in queue order, and
/// inpatient stays that ended that day.
pub async fn cashier_day(
    c: &mut PgConnection,
    facility_id: Uuid,
    day: Date,
) -> sqlx::Result<Vec<CashierRow>> {
    sqlx::query_as!(
        CashierRow,
        r#"WITH due AS (
               SELECT v.id FROM visit.visit v
               WHERE v.facility_id = $1 AND v.visit_date = $2
                 AND NOT EXISTS (SELECT FROM inpatient.admission a WHERE a.visit_id = v.id)
               UNION ALL
               -- An inpatient stay is billed on the day of discharge.
               SELECT a.visit_id FROM inpatient.admission a
               WHERE a.facility_id = $1
                 AND a.discharged_at >= core.day_start($1, $2)
                 AND a.discharged_at < core.day_start($1, $2::date + 1))
           SELECT v.id AS visit_id, v.patient_id, p.mrn, p.full_name AS patient_name, v.payer,
                  u.name AS unit_name, v.queue_code, v.status AS visit_status,
                  rx.status AS "prescription_status?", i.id AS "invoice_id?",
                  i.number AS "invoice_number?", i.status AS "invoice_status?",
                  i.total AS "total?"
           FROM due
           JOIN visit.visit v ON v.id = due.id
           JOIN patient.patient p ON p.id = v.patient_id
           JOIN core.unit u ON u.id = v.unit_id
           LEFT JOIN LATERAL (
               SELECT status FROM emr.prescription
               WHERE visit_id = v.id
               ORDER BY status IN ('submitted', 'reviewed') DESC, created_at DESC LIMIT 1
           ) rx ON true
           LEFT JOIN billing.invoice i ON i.visit_id = v.id AND i.status <> 'void'
           WHERE v.status NOT IN ('cancelled', 'skipped')
           ORDER BY v.registered_at"#,
        facility_id,
        day
    )
    .fetch_all(c)
    .await
}

/// Money received on a day, in the facility's time zone, by method: paid
/// invoices, deposits and receivables, less what was given back.
pub async fn received_on(
    c: &mut PgConnection,
    facility_id: Uuid,
    day: Date,
) -> sqlx::Result<Vec<(String, i64, Decimal)>> {
    let rows = sqlx::query!(
        r#"SELECT e.method AS "method!", count(*) AS "count!", coalesce(sum(e.amount), 0) AS "amount!"
           FROM billing.cash_event e
           WHERE e.facility_id = $1 AND e.at >= core.day_start($1, $2)
             AND e.at < core.day_start($1, $2::date + 1)
           GROUP BY e.method ORDER BY e.method"#,
        facility_id,
        day
    )
    .fetch_all(c)
    .await?;
    Ok(rows
        .into_iter()
        .map(|r| (r.method, r.count, r.amount))
        .collect())
}
