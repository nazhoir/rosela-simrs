// SPDX-License-Identifier: AGPL-3.0-or-later
//! The laboratory: the test list, orders, their items and results.

use rust_decimal::Decimal;
use sqlx::PgConnection;
use time::{Date, OffsetDateTime};
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct TestRow {
    pub id: Uuid,
    pub facility_id: Uuid,
    pub code: String,
    pub name: String,
    pub section: String,
    pub specimen: String,
    pub value_type: String,
    pub unit: Option<String>,
    pub reference_low: Option<Decimal>,
    pub reference_high: Option<Decimal>,
    pub reference_text: Option<String>,
    pub critical_low: Option<Decimal>,
    pub critical_high: Option<Decimal>,
    /// Ranges by sex and age, as JSON.
    pub ranges: serde_json::Value,
    pub loinc_code: Option<String>,
    pub tariff_id: Option<Uuid>,
    pub position: i32,
    pub is_active: bool,
}

pub async fn insert_test(c: &mut PgConnection, t: &TestRow) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO lab.test (id, facility_id, code, name, section, specimen, value_type, unit,
                reference_low, reference_high, reference_text, critical_low, critical_high,
                loinc_code, tariff_id, position, is_active, ranges)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16, $17, $18)",
        t.id,
        t.facility_id,
        t.code,
        t.name,
        t.section,
        t.specimen,
        t.value_type,
        t.unit,
        t.reference_low,
        t.reference_high,
        t.reference_text,
        t.critical_low,
        t.critical_high,
        t.loinc_code,
        t.tariff_id,
        t.position,
        t.is_active,
        t.ranges
    )
    .execute(c)
    .await?;
    Ok(())
}

pub async fn update_test(c: &mut PgConnection, t: &TestRow) -> sqlx::Result<bool> {
    let done = sqlx::query!(
        "UPDATE lab.test SET name = $3, section = $4, specimen = $5, value_type = $6, unit = $7,
                reference_low = $8, reference_high = $9, reference_text = $10, critical_low = $11,
                critical_high = $12, loinc_code = $13, tariff_id = $14, position = $15,
                is_active = $16, ranges = $17
         WHERE facility_id = $1 AND id = $2",
        t.facility_id,
        t.id,
        t.name,
        t.section,
        t.specimen,
        t.value_type,
        t.unit,
        t.reference_low,
        t.reference_high,
        t.reference_text,
        t.critical_low,
        t.critical_high,
        t.loinc_code,
        t.tariff_id,
        t.position,
        t.is_active,
        t.ranges
    )
    .execute(c)
    .await?;
    Ok(done.rows_affected() == 1)
}

/// Reads `TestRow`: the columns and tables every query of it shares, then the
/// rest of the query.
macro_rules! select_test {
    ($rest:literal, $($arg:expr),+ $(,)?) => {
        sqlx::query_as!(
            TestRow,
            "SELECT id, facility_id, code, name, section, specimen, value_type, unit, reference_low,
                reference_high, reference_text, critical_low, critical_high, ranges, loinc_code,
                tariff_id, position, is_active" + $rest,
            $($arg),+
        )
    };
}

pub async fn get_test(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Uuid,
) -> sqlx::Result<Option<TestRow>> {
    select_test!(
        "
         FROM lab.test WHERE facility_id = $1 AND id = $2",
        facility_id,
        id
    )
    .fetch_optional(c)
    .await
}

pub async fn list_tests(
    c: &mut PgConnection,
    facility_id: Uuid,
    active_only: bool,
) -> sqlx::Result<Vec<TestRow>> {
    select_test!(
        "
         FROM lab.test WHERE facility_id = $1 AND (NOT $2 OR is_active)
         ORDER BY section, position, name",
        facility_id,
        active_only
    )
    .fetch_all(c)
    .await
}

// ----- panels ---------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct PanelRow {
    pub id: Uuid,
    pub facility_id: Uuid,
    pub code: String,
    pub name: String,
    pub tariff_id: Option<Uuid>,
    pub test_ids: Vec<Uuid>,
    pub position: i32,
    pub is_active: bool,
}

pub async fn list_panels(
    c: &mut PgConnection,
    facility_id: Uuid,
    active_only: bool,
) -> sqlx::Result<Vec<PanelRow>> {
    sqlx::query_as!(
        PanelRow,
        "SELECT id, facility_id, code, name, tariff_id, test_ids, position, is_active
         FROM lab.panel WHERE facility_id = $1 AND (NOT $2 OR is_active)
         ORDER BY position, name",
        facility_id,
        active_only
    )
    .fetch_all(c)
    .await
}

pub async fn insert_panel(c: &mut PgConnection, p: &PanelRow) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO lab.panel (id, facility_id, code, name, tariff_id, test_ids, position, is_active)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
        p.id,
        p.facility_id,
        p.code,
        p.name,
        p.tariff_id,
        &p.test_ids,
        p.position,
        p.is_active
    )
    .execute(c)
    .await?;
    Ok(())
}

pub async fn update_panel(c: &mut PgConnection, p: &PanelRow) -> sqlx::Result<bool> {
    let done = sqlx::query!(
        "UPDATE lab.panel SET name = $3, tariff_id = $4, test_ids = $5, position = $6, is_active = $7
         WHERE facility_id = $1 AND id = $2",
        p.facility_id,
        p.id,
        p.name,
        p.tariff_id,
        &p.test_ids,
        p.position,
        p.is_active
    )
    .execute(c)
    .await?;
    Ok(done.rows_affected() == 1)
}

/// Copies a panel into an order as it is now.
pub async fn insert_order_panel(
    c: &mut PgConnection,
    id: Uuid,
    order_id: Uuid,
    p: &PanelRow,
    position: i16,
) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO lab.order_panel (id, facility_id, order_id, panel_id, panel_name, tariff_id, position)
         VALUES ($1, $2, $3, $4, $5, $6, $7)",
        id,
        p.facility_id,
        order_id,
        p.id,
        p.name,
        p.tariff_id,
        position
    )
    .execute(c)
    .await?;
    Ok(())
}

/// The names of an order's panels by their id in the order.
pub async fn panels_of(
    c: &mut PgConnection,
    facility_id: Uuid,
    order_id: Uuid,
) -> sqlx::Result<Vec<(Uuid, String)>> {
    Ok(sqlx::query!(
        "SELECT id, panel_name FROM lab.order_panel WHERE facility_id = $1 AND order_id = $2
         ORDER BY position",
        facility_id,
        order_id
    )
    .fetch_all(c)
    .await?
    .into_iter()
    .map(|r| (r.id, r.panel_name))
    .collect())
}

pub async fn next_number(c: &mut PgConnection, facility_id: Uuid, year: i32) -> sqlx::Result<i32> {
    sqlx::query_scalar!(
        "INSERT INTO lab.document_counter (facility_id, year, last_value) VALUES ($1, $2, 1)
         ON CONFLICT (facility_id, year)
         DO UPDATE SET last_value = lab.document_counter.last_value + 1
         RETURNING last_value",
        facility_id,
        year
    )
    .fetch_one(c)
    .await
}

#[allow(clippy::too_many_arguments)]
pub async fn insert_order(
    c: &mut PgConnection,
    id: Uuid,
    facility_id: Uuid,
    number: &str,
    visit_id: Uuid,
    patient_id: Uuid,
    user: Uuid,
    priority: &str,
    clinical_note: Option<&str>,
) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO lab.order (id, facility_id, number, visit_id, patient_id, ordered_by, priority,
                clinical_note)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
        id,
        facility_id,
        number,
        visit_id,
        patient_id,
        user,
        priority,
        clinical_note
    )
    .execute(c)
    .await?;
    Ok(())
}

/// Copies a test into an order as it is now.
pub async fn insert_item(
    c: &mut PgConnection,
    facility_id: Uuid,
    order_id: Uuid,
    test: &TestRow,
    order_panel_id: Option<Uuid>,
    position: i16,
) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO lab.order_item (id, facility_id, order_id, test_id, test_name, section,
                specimen, value_type, unit, reference_low, reference_high, reference_text,
                critical_low, critical_high, loinc_code, tariff_id, position,
                order_panel_id)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16, $17, $18)",
        Uuid::now_v7(),
        facility_id,
        order_id,
        test.id,
        test.name,
        test.section,
        test.specimen,
        test.value_type,
        test.unit,
        test.reference_low,
        test.reference_high,
        test.reference_text,
        test.critical_low,
        test.critical_high,
        test.loinc_code,
        test.tariff_id,
        position,
        order_panel_id
    )
    .execute(c)
    .await?;
    Ok(())
}

#[derive(Debug, Clone)]
pub struct OrderRow {
    pub id: Uuid,
    pub number: String,
    pub visit_id: Uuid,
    pub patient_id: Uuid,
    pub mrn: String,
    pub patient_name: String,
    pub sex: String,
    pub birth_date: Date,
    pub visit_date: Date,
    pub unit_name: String,
    pub queue_code: String,
    pub ordered_by: Uuid,
    pub ordered_by_name: String,
    pub ordered_at: OffsetDateTime,
    pub priority: String,
    pub clinical_note: Option<String>,
    pub status: String,
    pub collected_at: Option<OffsetDateTime>,
    pub collected_by_name: Option<String>,
    pub validated_at: Option<OffsetDateTime>,
    pub validated_by_name: Option<String>,
    pub conclusion: Option<String>,
    pub suggestion: Option<String>,
    pub responsible_name: Option<String>,
    pub cancelled_reason: Option<String>,
    pub item_count: i64,
}

/// Orders of a day, a visit or one order, newest first. Urgent ones first
/// within a day's open orders is left to the screen.
pub async fn orders(
    c: &mut PgConnection,
    facility_id: Uuid,
    day: Option<Date>,
    visit_id: Option<Uuid>,
    id: Option<Uuid>,
    status: Option<&str>,
) -> sqlx::Result<Vec<OrderRow>> {
    sqlx::query_as!(
        OrderRow,
        "SELECT o.id, o.number, o.visit_id, o.patient_id, p.mrn, p.full_name AS patient_name,
                p.sex, p.birth_date, v.visit_date, u.name AS unit_name, v.queue_code,
                o.ordered_by, a.display_name AS ordered_by_name, o.ordered_at, o.priority,
                o.clinical_note, o.status, o.collected_at,
                ca.display_name AS \"collected_by_name?\", o.validated_at,
                va.display_name AS \"validated_by_name?\", o.conclusion, o.suggestion,
                o.responsible_name, o.cancelled_reason,
                (SELECT count(*) FROM lab.order_item i WHERE i.order_id = o.id) AS \"item_count!\"
         FROM lab.order o
         JOIN visit.visit v ON v.id = o.visit_id
         JOIN patient.patient p ON p.id = o.patient_id
         JOIN core.unit u ON u.id = v.unit_id
         JOIN iam.user_account a ON a.id = o.ordered_by
         LEFT JOIN iam.user_account ca ON ca.id = o.collected_by
         LEFT JOIN iam.user_account va ON va.id = o.validated_by
         WHERE o.facility_id = $1
           AND ($2::date IS NULL OR v.visit_date = $2)
           AND ($3::uuid IS NULL OR o.visit_id = $3)
           AND ($4::uuid IS NULL OR o.id = $4)
           AND ($5::text IS NULL OR o.status = $5)
         ORDER BY o.ordered_at DESC
         LIMIT 500",
        facility_id,
        day,
        visit_id,
        id,
        status
    )
    .fetch_all(c)
    .await
}

/// Locks an order for a change of its state.
pub async fn lock_status(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Uuid,
) -> sqlx::Result<Option<String>> {
    sqlx::query_scalar!(
        "SELECT status FROM lab.order WHERE facility_id = $1 AND id = $2 FOR UPDATE",
        facility_id,
        id
    )
    .fetch_optional(c)
    .await
}

pub async fn set_collected(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Uuid,
    user: Uuid,
) -> sqlx::Result<()> {
    sqlx::query!(
        "UPDATE lab.order SET status = 'collected', collected_at = now(), collected_by = $3
         WHERE facility_id = $1 AND id = $2",
        facility_id,
        id,
        user
    )
    .execute(c)
    .await?;
    Ok(())
}

pub async fn set_status(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Uuid,
    status: &str,
) -> sqlx::Result<()> {
    sqlx::query!(
        "UPDATE lab.order SET status = $3 WHERE facility_id = $1 AND id = $2",
        facility_id,
        id,
        status
    )
    .execute(c)
    .await?;
    Ok(())
}

pub async fn set_validated(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Uuid,
    user: Uuid,
    conclusion: Option<&str>,
    suggestion: Option<&str>,
    responsible_name: Option<&str>,
) -> sqlx::Result<()> {
    sqlx::query!(
        "UPDATE lab.order SET status = 'validated', validated_at = now(), validated_by = $3,
                conclusion = $4, suggestion = $5, responsible_name = $6
         WHERE facility_id = $1 AND id = $2",
        facility_id,
        id,
        user,
        conclusion,
        suggestion,
        responsible_name
    )
    .execute(c)
    .await?;
    Ok(())
}

pub async fn set_cancelled(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Uuid,
    user: Uuid,
    reason: &str,
) -> sqlx::Result<()> {
    sqlx::query!(
        "UPDATE lab.order SET status = 'cancelled', cancelled_at = now(), cancelled_by = $3,
                cancelled_reason = $4
         WHERE facility_id = $1 AND id = $2",
        facility_id,
        id,
        user,
        reason
    )
    .execute(c)
    .await?;
    Ok(())
}

#[derive(Debug, Clone)]
pub struct ItemRow {
    pub id: Uuid,
    pub order_id: Uuid,
    pub test_id: Uuid,
    pub test_name: String,
    pub section: String,
    pub specimen: String,
    pub value_type: String,
    pub unit: Option<String>,
    pub reference_low: Option<Decimal>,
    pub reference_high: Option<Decimal>,
    pub reference_text: Option<String>,
    pub critical_low: Option<Decimal>,
    pub critical_high: Option<Decimal>,
    pub loinc_code: Option<String>,
    pub tariff_id: Option<Uuid>,
    pub position: i16,
    pub order_panel_id: Option<Uuid>,
}

pub async fn items_of(
    c: &mut PgConnection,
    facility_id: Uuid,
    order_id: Uuid,
) -> sqlx::Result<Vec<ItemRow>> {
    sqlx::query_as!(
        ItemRow,
        "SELECT id, order_id, test_id, test_name, section, specimen, value_type, unit,
                reference_low, reference_high, reference_text, critical_low, critical_high,
                loinc_code, tariff_id, position, order_panel_id
         FROM lab.order_item WHERE facility_id = $1 AND order_id = $2
         ORDER BY position",
        facility_id,
        order_id
    )
    .fetch_all(c)
    .await
}

#[derive(Debug, Clone)]
pub struct ResultRow {
    pub id: Uuid,
    pub order_item_id: Uuid,
    pub value_numeric: Option<Decimal>,
    pub value_text: Option<String>,
    pub flag: String,
    pub note: Option<String>,
    pub entered_by_name: String,
    pub entered_at: OffsetDateTime,
    pub correction_reason: Option<String>,
}

/// Every value entered for the items of an order, newest first.
pub async fn results_of(
    c: &mut PgConnection,
    facility_id: Uuid,
    order_id: Uuid,
) -> sqlx::Result<Vec<ResultRow>> {
    sqlx::query_as!(
        ResultRow,
        "SELECT r.id, r.order_item_id, r.value_numeric, r.value_text, r.flag, r.note,
                a.display_name AS entered_by_name, r.entered_at, r.correction_reason
         FROM lab.result r
         JOIN lab.order_item i ON i.id = r.order_item_id
         JOIN iam.user_account a ON a.id = r.entered_by
         WHERE r.facility_id = $1 AND i.order_id = $2
         ORDER BY r.entered_at DESC, r.id DESC",
        facility_id,
        order_id
    )
    .fetch_all(c)
    .await
}

#[allow(clippy::too_many_arguments)]
pub async fn insert_result(
    c: &mut PgConnection,
    facility_id: Uuid,
    item_id: Uuid,
    value_numeric: Option<Decimal>,
    value_text: Option<&str>,
    flag: &str,
    note: Option<&str>,
    user: Uuid,
    correction_reason: Option<&str>,
) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO lab.result (id, facility_id, order_item_id, value_numeric, value_text, flag,
                note, entered_by, correction_reason)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)",
        Uuid::now_v7(),
        facility_id,
        item_id,
        value_numeric,
        value_text,
        flag,
        note,
        user,
        correction_reason
    )
    .execute(c)
    .await?;
    Ok(())
}
