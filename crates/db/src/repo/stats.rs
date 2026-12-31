// SPDX-License-Identifier: AGPL-3.0-or-later
//! Basic statistics of a facility over a range of days, read from the
//! records. Days are the facility's calendar days; times are turned into
//! days in the facility's time zone.

use rust_decimal::Decimal;
use sqlx::PgConnection;
use time::Date;
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct DayRow {
    pub day: Date,
    pub visits: i64,
    pub cancelled: i64,
}

pub async fn visits_by_day(
    c: &mut PgConnection,
    facility_id: Uuid,
    from: Date,
    to: Date,
) -> sqlx::Result<Vec<DayRow>> {
    sqlx::query_as!(
        DayRow,
        r#"SELECT visit_date AS "day!",
                  count(*) FILTER (WHERE status <> 'cancelled') AS "visits!",
                  count(*) FILTER (WHERE status = 'cancelled') AS "cancelled!"
           FROM visit.visit
           WHERE facility_id = $1 AND visit_date BETWEEN $2 AND $3
           GROUP BY visit_date ORDER BY visit_date"#,
        facility_id,
        from,
        to
    )
    .fetch_all(c)
    .await
}

#[derive(Debug, Clone)]
pub struct CountRow {
    pub key: String,
    pub label: Option<String>,
    pub count: i64,
}

pub async fn visits_by_unit(
    c: &mut PgConnection,
    facility_id: Uuid,
    from: Date,
    to: Date,
) -> sqlx::Result<Vec<CountRow>> {
    sqlx::query_as!(
        CountRow,
        r#"SELECT u.kind AS "key!", u.name AS "label?", count(*) AS "count!"
           FROM visit.visit v JOIN core.unit u ON u.id = v.unit_id
           WHERE v.facility_id = $1 AND v.visit_date BETWEEN $2 AND $3 AND v.status <> 'cancelled'
           GROUP BY u.id, u.kind, u.name ORDER BY 3 DESC, 2"#,
        facility_id,
        from,
        to
    )
    .fetch_all(c)
    .await
}

pub async fn visits_by_payer(
    c: &mut PgConnection,
    facility_id: Uuid,
    from: Date,
    to: Date,
) -> sqlx::Result<Vec<CountRow>> {
    sqlx::query_as!(
        CountRow,
        r#"SELECT payer AS "key!", NULL::text AS "label?", count(*) AS "count!"
           FROM visit.visit
           WHERE facility_id = $1 AND visit_date BETWEEN $2 AND $3 AND status <> 'cancelled'
           GROUP BY payer ORDER BY 3 DESC"#,
        facility_id,
        from,
        to
    )
    .fetch_all(c)
    .await
}

/// Patients seen in the range, and those whose first visit was in it.
pub async fn patients(
    c: &mut PgConnection,
    facility_id: Uuid,
    from: Date,
    to: Date,
) -> sqlx::Result<(i64, i64)> {
    let r = sqlx::query!(
        r#"SELECT count(*) AS "seen!",
                  count(*) FILTER (WHERE NOT EXISTS (
                      SELECT FROM visit.visit e
                      WHERE e.patient_id = seen.patient_id AND e.facility_id = $1
                        AND e.status <> 'cancelled' AND e.visit_date < $2)) AS "new!"
           FROM (SELECT DISTINCT patient_id FROM visit.visit
                 WHERE facility_id = $1 AND status <> 'cancelled'
                   AND visit_date BETWEEN $2 AND $3) seen"#,
        facility_id,
        from,
        to
    )
    .fetch_one(c)
    .await?;
    Ok((r.seen, r.new))
}

pub async fn top_diagnoses(
    c: &mut PgConnection,
    facility_id: Uuid,
    from: Date,
    to: Date,
    limit: i64,
) -> sqlx::Result<Vec<CountRow>> {
    sqlx::query_as!(
        CountRow,
        r#"SELECT d.code AS "key!", max(d.display) AS "label?", count(*) AS "count!"
           FROM emr.diagnosis d JOIN visit.visit v ON v.id = d.visit_id
           WHERE d.facility_id = $1 AND v.visit_date BETWEEN $2 AND $3
             AND d.removed_at IS NULL AND v.status <> 'cancelled'
           GROUP BY d.code ORDER BY 3 DESC, 1 LIMIT $4"#,
        facility_id,
        from,
        to,
        limit
    )
    .fetch_all(c)
    .await
}

/// Emergency visits by triage level ("1" to "5", "none") and disposition
/// ("open" while still in the department).
pub async fn emergency(
    c: &mut PgConnection,
    facility_id: Uuid,
    from: Date,
    to: Date,
) -> sqlx::Result<(Vec<CountRow>, Vec<CountRow>)> {
    let levels = sqlx::query_as!(
        CountRow,
        r#"SELECT coalesce(a.triage_level::text, 'none') AS "key!", NULL::text AS "label?",
                  count(*) AS "count!"
           FROM emergency.arrival a JOIN visit.visit v ON v.id = a.visit_id
           WHERE a.facility_id = $1 AND v.visit_date BETWEEN $2 AND $3 AND v.status <> 'cancelled'
           GROUP BY 1 ORDER BY 1"#,
        facility_id,
        from,
        to
    )
    .fetch_all(&mut *c)
    .await?;
    let dispositions = sqlx::query_as!(
        CountRow,
        r#"SELECT coalesce(a.disposition, 'open') AS "key!", NULL::text AS "label?",
                  count(*) AS "count!"
           FROM emergency.arrival a JOIN visit.visit v ON v.id = a.visit_id
           WHERE a.facility_id = $1 AND v.visit_date BETWEEN $2 AND $3 AND v.status <> 'cancelled'
           GROUP BY 1 ORDER BY 3 DESC"#,
        facility_id,
        from,
        to
    )
    .fetch_all(c)
    .await?;
    Ok((levels, dispositions))
}

#[derive(Debug, Clone)]
pub struct Services {
    pub lab_orders: i64,
    pub radiology_orders: i64,
    pub dispenses: i64,
}

pub async fn services(
    c: &mut PgConnection,
    facility_id: Uuid,
    from: Date,
    to: Date,
) -> sqlx::Result<Services> {
    sqlx::query_as!(
        Services,
        r#"SELECT
             (SELECT count(*) FROM lab.order o WHERE o.facility_id = $1 AND o.status <> 'cancelled'
                AND o.ordered_at >= core.day_start($1, $2)
                AND o.ordered_at < core.day_start($1, $3::date + 1)) AS "lab_orders!",
             (SELECT count(*) FROM radiology.order o WHERE o.facility_id = $1 AND o.status <> 'cancelled'
                AND o.ordered_at >= core.day_start($1, $2)
                AND o.ordered_at < core.day_start($1, $3::date + 1)) AS "radiology_orders!",
             (SELECT count(*) FROM pharmacy.dispense d WHERE d.facility_id = $1
                AND d.dispensed_at >= core.day_start($1, $2)
                AND d.dispensed_at < core.day_start($1, $3::date + 1)) AS "dispenses!""#,
        facility_id,
        from,
        to
    )
    .fetch_one(c)
    .await
}

/// Paid invoices in the range: their number and the sum received.
pub async fn receipts(
    c: &mut PgConnection,
    facility_id: Uuid,
    from: Date,
    to: Date,
) -> sqlx::Result<(i64, Decimal)> {
    let r = sqlx::query!(
        r#"SELECT count(*) AS "count!", coalesce(sum(i.total), 0) AS "total!"
           FROM billing.invoice i
           WHERE i.facility_id = $1 AND i.status = 'paid'
             AND i.paid_at >= core.day_start($1, $2)
             AND i.paid_at < core.day_start($1, $3::date + 1)"#,
        facility_id,
        from,
        to
    )
    .fetch_one(c)
    .await?;
    Ok((r.count, r.total))
}
