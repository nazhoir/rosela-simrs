// SPDX-License-Identifier: AGPL-3.0-or-later
//! The environmental laboratory: customers, parameters, kinds of sample with
//! their limits, samples, results and payments.

use rust_decimal::Decimal;
use sqlx::PgConnection;
use time::{Date, OffsetDateTime};
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct CustomerRow {
    pub id: Uuid,
    pub name: String,
    pub business: Option<String>,
    pub address: Option<String>,
    pub phone: Option<String>,
    pub contact: Option<String>,
    pub is_active: bool,
}

pub async fn customers(c: &mut PgConnection, facility_id: Uuid) -> sqlx::Result<Vec<CustomerRow>> {
    sqlx::query_as!(
        CustomerRow,
        "SELECT id, name, business, address, phone, contact, is_active FROM envlab.customer
         WHERE facility_id = $1 ORDER BY is_active DESC, name",
        facility_id
    )
    .fetch_all(c)
    .await
}

/// Adds or changes a customer. False when another one has the name.
pub async fn save_customer(
    c: &mut PgConnection,
    facility_id: Uuid,
    r: &CustomerRow,
) -> sqlx::Result<bool> {
    let taken = sqlx::query_scalar!(
        r#"SELECT EXISTS (SELECT FROM envlab.customer
           WHERE facility_id = $1 AND lower(name) = lower($2) AND id <> $3) AS "taken!""#,
        facility_id,
        r.name,
        r.id
    )
    .fetch_one(&mut *c)
    .await?;
    if taken {
        return Ok(false);
    }
    sqlx::query!(
        "INSERT INTO envlab.customer (id, facility_id, name, business, address, phone, contact,
                                      is_active)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
         ON CONFLICT (id) DO UPDATE SET name = EXCLUDED.name, business = EXCLUDED.business,
             address = EXCLUDED.address, phone = EXCLUDED.phone, contact = EXCLUDED.contact,
             is_active = EXCLUDED.is_active",
        r.id,
        facility_id,
        r.name,
        r.business,
        r.address,
        r.phone,
        r.contact,
        r.is_active
    )
    .execute(c)
    .await?;
    Ok(true)
}

#[derive(Debug, Clone)]
pub struct ParameterRow {
    pub id: Uuid,
    pub name: String,
    pub category: String,
    pub method: Option<String>,
    pub unit: Option<String>,
    pub price: Decimal,
    pub is_active: bool,
}

pub async fn parameters(
    c: &mut PgConnection,
    facility_id: Uuid,
) -> sqlx::Result<Vec<ParameterRow>> {
    sqlx::query_as!(
        ParameterRow,
        "SELECT id, name, category, method, unit, price, is_active FROM envlab.parameter
         WHERE facility_id = $1
         ORDER BY is_active DESC, array_position(ARRAY['physics', 'chemistry'], category), name",
        facility_id
    )
    .fetch_all(c)
    .await
}

/// Adds or changes a parameter. False when another one has the name.
pub async fn save_parameter(
    c: &mut PgConnection,
    facility_id: Uuid,
    r: &ParameterRow,
) -> sqlx::Result<bool> {
    let taken = sqlx::query_scalar!(
        r#"SELECT EXISTS (SELECT FROM envlab.parameter
           WHERE facility_id = $1 AND lower(name) = lower($2) AND id <> $3) AS "taken!""#,
        facility_id,
        r.name,
        r.id
    )
    .fetch_one(&mut *c)
    .await?;
    if taken {
        return Ok(false);
    }
    sqlx::query!(
        "INSERT INTO envlab.parameter (id, facility_id, name, category, method, unit, price,
                                       is_active)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
         ON CONFLICT (id) DO UPDATE SET name = EXCLUDED.name, category = EXCLUDED.category,
             method = EXCLUDED.method, unit = EXCLUDED.unit, price = EXCLUDED.price,
             is_active = EXCLUDED.is_active",
        r.id,
        facility_id,
        r.name,
        r.category,
        r.method,
        r.unit,
        r.price,
        r.is_active
    )
    .execute(c)
    .await?;
    Ok(true)
}

#[derive(Debug, Clone)]
pub struct SampleKindRow {
    pub id: Uuid,
    pub name: String,
    pub standard: Option<String>,
    pub is_active: bool,
}

pub async fn sample_kinds(
    c: &mut PgConnection,
    facility_id: Uuid,
) -> sqlx::Result<Vec<SampleKindRow>> {
    sqlx::query_as!(
        SampleKindRow,
        "SELECT id, name, standard, is_active FROM envlab.sample_kind
         WHERE facility_id = $1 ORDER BY is_active DESC, name",
        facility_id
    )
    .fetch_all(c)
    .await
}

#[derive(Debug, Clone)]
pub struct LimitRow {
    pub sample_kind_id: Uuid,
    pub parameter_id: Uuid,
    pub lower_limit: Option<Decimal>,
    pub upper_limit: Option<Decimal>,
    pub expected: Option<String>,
}

pub async fn limits(c: &mut PgConnection, facility_id: Uuid) -> sqlx::Result<Vec<LimitRow>> {
    sqlx::query_as!(
        LimitRow,
        "SELECT l.sample_kind_id, l.parameter_id, l.lower_limit, l.upper_limit, l.expected
         FROM envlab.sample_limit l JOIN envlab.parameter p ON p.id = l.parameter_id
         WHERE l.facility_id = $1
         ORDER BY array_position(ARRAY['physics', 'chemistry'], p.category), p.name",
        facility_id
    )
    .fetch_all(c)
    .await
}

/// Adds or changes a kind of sample with all its limits. False when another
/// one has the name.
pub async fn save_sample_kind(
    c: &mut PgConnection,
    facility_id: Uuid,
    r: &SampleKindRow,
    limits: &[LimitRow],
) -> sqlx::Result<bool> {
    let taken = sqlx::query_scalar!(
        r#"SELECT EXISTS (SELECT FROM envlab.sample_kind
           WHERE facility_id = $1 AND lower(name) = lower($2) AND id <> $3) AS "taken!""#,
        facility_id,
        r.name,
        r.id
    )
    .fetch_one(&mut *c)
    .await?;
    if taken {
        return Ok(false);
    }
    sqlx::query!(
        "INSERT INTO envlab.sample_kind (id, facility_id, name, standard, is_active)
         VALUES ($1, $2, $3, $4, $5)
         ON CONFLICT (id) DO UPDATE SET name = EXCLUDED.name, standard = EXCLUDED.standard,
             is_active = EXCLUDED.is_active",
        r.id,
        facility_id,
        r.name,
        r.standard,
        r.is_active
    )
    .execute(&mut *c)
    .await?;
    sqlx::query!(
        "DELETE FROM envlab.sample_limit WHERE facility_id = $1 AND sample_kind_id = $2",
        facility_id,
        r.id
    )
    .execute(&mut *c)
    .await?;
    for l in limits {
        sqlx::query!(
            "INSERT INTO envlab.sample_limit (sample_kind_id, parameter_id, facility_id,
                                              lower_limit, upper_limit, expected)
             VALUES ($1, $2, $3, $4, $5, $6)",
            r.id,
            l.parameter_id,
            facility_id,
            l.lower_limit,
            l.upper_limit,
            l.expected
        )
        .execute(&mut *c)
        .await?;
    }
    Ok(true)
}

// ----- samples ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct RequestRow {
    pub id: Uuid,
    pub number: String,
    pub customer_id: Uuid,
    pub customer: String,
    pub customer_address: Option<String>,
    pub sample_kind_id: Uuid,
    pub sample_kind: String,
    pub received_on: Date,
    pub sampled_on: Option<Date>,
    pub sampled_by: Option<String>,
    pub location: Option<String>,
    pub description: Option<String>,
    pub quantity: Option<String>,
    pub container: Option<String>,
    pub condition: Option<String>,
    pub note: Option<String>,
    pub status: String,
    pub refuse_reason: Option<String>,
    pub analyst_id: Option<Uuid>,
    pub analyst_name: Option<String>,
    pub due_on: Option<Date>,
    pub return_reason: Option<String>,
    pub standard: Option<String>,
    pub conclusion: Option<String>,
    pub total: Decimal,
    pub tests: i64,
    pub tested: i64,
    pub failed: i64,
    pub verified_by_name: Option<String>,
    pub released_at: Option<OffsetDateTime>,
    pub released_by_name: Option<String>,
    pub payment_id: Option<Uuid>,
    pub payment_number: Option<String>,
    pub paid_on: Option<Date>,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct RequestFilter<'a> {
    pub id: Option<Uuid>,
    pub status: Option<&'a str>,
    pub customer_id: Option<Uuid>,
    pub period: Option<(Date, Date)>,
}

pub async fn requests(
    c: &mut PgConnection,
    facility_id: Uuid,
    f: RequestFilter<'_>,
) -> sqlx::Result<Vec<RequestRow>> {
    sqlx::query_as!(
        RequestRow,
        r#"SELECT r.id, r.number, r.customer_id, c.name AS customer,
                  c.address AS customer_address, r.sample_kind_id, k.name AS sample_kind,
                  r.received_on, r.sampled_on, r.sampled_by, r.location, r.description,
                  r.quantity, r.container, r.condition, r.note, r.status, r.refuse_reason,
                  r.analyst_id, e.full_name AS "analyst_name?", r.due_on, r.return_reason,
                  coalesce(r.standard, k.standard) AS standard, r.conclusion, r.total,
                  coalesce(t.tests, 0) AS "tests!", coalesce(t.tested, 0) AS "tested!",
                  coalesce(t.failed, 0) AS "failed!", v.display_name AS "verified_by_name?",
                  r.released_at, l.display_name AS "released_by_name?",
                  p.id AS "payment_id?", p.number AS "payment_number?", p.paid_on AS "paid_on?"
           FROM envlab.request r
           JOIN envlab.customer c ON c.id = r.customer_id
           JOIN envlab.sample_kind k ON k.id = r.sample_kind_id
           LEFT JOIN core.employee e ON e.id = r.analyst_id
           LEFT JOIN iam.user_account v ON v.id = r.verified_by
           LEFT JOIN iam.user_account l ON l.id = r.released_by
           LEFT JOIN envlab.payment p ON p.request_id = r.id AND p.voided_at IS NULL
           LEFT JOIN LATERAL (SELECT count(*) AS tests, count(x.result) AS tested,
                                     count(*) FILTER (WHERE NOT x.meets) AS failed
                              FROM envlab.test x WHERE x.request_id = r.id) t ON true
           WHERE r.facility_id = $1 AND ($2::uuid IS NULL OR r.id = $2)
             AND ($3::text IS NULL OR r.status = $3)
             AND ($4::uuid IS NULL OR r.customer_id = $4)
             AND ($5::date IS NULL OR r.received_on BETWEEN $5 AND $6)
           ORDER BY r.received_on DESC, r.number DESC LIMIT 2000"#,
        facility_id,
        f.id,
        f.status,
        f.customer_id,
        f.period.map(|p| p.0),
        f.period.map(|p| p.1)
    )
    .fetch_all(c)
    .await
}

/// Locks a sample and returns its status.
pub async fn lock_request(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Uuid,
) -> sqlx::Result<Option<String>> {
    sqlx::query_scalar!(
        "SELECT status FROM envlab.request WHERE facility_id = $1 AND id = $2 FOR UPDATE",
        facility_id,
        id
    )
    .fetch_optional(c)
    .await
}

#[derive(Debug)]
pub struct NewRequest<'a> {
    pub id: Uuid,
    pub number: &'a str,
    pub customer_id: Uuid,
    pub sample_kind_id: Uuid,
    pub received_on: Date,
    pub sampled_on: Option<Date>,
    pub sampled_by: Option<&'a str>,
    pub location: Option<&'a str>,
    pub description: Option<&'a str>,
    pub quantity: Option<&'a str>,
    pub container: Option<&'a str>,
    pub condition: Option<&'a str>,
    pub note: Option<&'a str>,
}

/// Writes a sample down, or changes one that nobody decided on yet.
pub async fn save_request(
    c: &mut PgConnection,
    facility_id: Uuid,
    r: &NewRequest<'_>,
    by: Uuid,
) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO envlab.request (id, facility_id, number, customer_id, sample_kind_id,
                received_on, sampled_on, sampled_by, location, description, quantity, container,
                condition, note, created_by)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15)
         ON CONFLICT (id) DO UPDATE SET customer_id = EXCLUDED.customer_id,
             sample_kind_id = EXCLUDED.sample_kind_id, received_on = EXCLUDED.received_on,
             sampled_on = EXCLUDED.sampled_on, sampled_by = EXCLUDED.sampled_by,
             location = EXCLUDED.location, description = EXCLUDED.description,
             quantity = EXCLUDED.quantity, container = EXCLUDED.container,
             condition = EXCLUDED.condition, note = EXCLUDED.note",
        r.id,
        facility_id,
        r.number,
        r.customer_id,
        r.sample_kind_id,
        r.received_on,
        r.sampled_on,
        r.sampled_by,
        r.location,
        r.description,
        r.quantity,
        r.container,
        r.condition,
        r.note,
        by
    )
    .execute(c)
    .await?;
    Ok(())
}

pub async fn refuse(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Uuid,
    reason: &str,
    by: Uuid,
) -> sqlx::Result<()> {
    sqlx::query!(
        "UPDATE envlab.request SET status = 'refused', refuse_reason = $3, decided_at = now(),
                decided_by = $4
         WHERE facility_id = $1 AND id = $2",
        facility_id,
        id,
        reason,
        by
    )
    .execute(c)
    .await?;
    Ok(())
}

#[derive(Debug, Clone)]
pub struct TestRow {
    pub parameter_id: Uuid,
    pub name: String,
    pub category: String,
    pub method: Option<String>,
    pub unit: Option<String>,
    pub price: Decimal,
    pub lower_limit: Option<Decimal>,
    pub upper_limit: Option<Decimal>,
    pub expected: Option<String>,
    pub result: Option<String>,
    pub meets: Option<bool>,
    pub tested_by: Option<Uuid>,
    pub tested_by_name: Option<String>,
}

pub async fn tests(
    c: &mut PgConnection,
    facility_id: Uuid,
    request_id: Uuid,
) -> sqlx::Result<Vec<TestRow>> {
    sqlx::query_as!(
        TestRow,
        r#"SELECT t.parameter_id, t.name, t.category, t.method, t.unit, t.price, t.lower_limit,
                  t.upper_limit, t.expected, t.result, t.meets, t.tested_by,
                  u.display_name AS "tested_by_name?"
           FROM envlab.test t LEFT JOIN iam.user_account u ON u.id = t.tested_by
           WHERE t.facility_id = $1 AND t.request_id = $2
           ORDER BY array_position(ARRAY['physics', 'chemistry'], t.category), t.name"#,
        facility_id,
        request_id
    )
    .fetch_all(c)
    .await
}

/// Accepts a sample: its tests, who does them, and what they cost.
pub async fn accept(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Uuid,
    tests: &[TestRow],
    analyst_id: Option<Uuid>,
    due_on: Option<Date>,
    by: Uuid,
) -> sqlx::Result<()> {
    for t in tests {
        sqlx::query!(
            "INSERT INTO envlab.test (request_id, parameter_id, facility_id, name, category,
                    method, unit, price, lower_limit, upper_limit, expected)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)",
            id,
            t.parameter_id,
            facility_id,
            t.name,
            t.category,
            t.method,
            t.unit,
            t.price,
            t.lower_limit,
            t.upper_limit,
            t.expected
        )
        .execute(&mut *c)
        .await?;
    }
    sqlx::query!(
        "UPDATE envlab.request r SET status = 'testing', analyst_id = $3, due_on = $4,
                decided_at = now(), decided_by = $5, standard = k.standard,
                total = (SELECT coalesce(sum(price), 0) FROM envlab.test WHERE request_id = $2)
         FROM envlab.sample_kind k
         WHERE k.id = r.sample_kind_id AND r.facility_id = $1 AND r.id = $2",
        facility_id,
        id,
        analyst_id,
        due_on,
        by
    )
    .execute(c)
    .await?;
    Ok(())
}

/// Enters or clears one result. False when the sample has no such test.
pub async fn save_result(
    c: &mut PgConnection,
    facility_id: Uuid,
    request_id: Uuid,
    parameter_id: Uuid,
    result: Option<&str>,
    meets: Option<bool>,
    by: Uuid,
) -> sqlx::Result<()> {
    // Who tested stays the one who wrote the result that stands.
    sqlx::query!(
        "UPDATE envlab.test SET result = $4, meets = $5,
                tested_at = CASE WHEN $4::text IS NULL THEN NULL ELSE now() END,
                tested_by = CASE WHEN $4::text IS NULL THEN NULL ELSE $6::uuid END
         WHERE facility_id = $1 AND request_id = $2 AND parameter_id = $3
           AND result IS DISTINCT FROM $4",
        facility_id,
        request_id,
        parameter_id,
        result,
        meets,
        by
    )
    .execute(c)
    .await?;
    Ok(())
}

/// Moves a sample on, or back to the analyst with a reason.
pub async fn set_status(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Uuid,
    status: &str,
    note: Option<&str>,
    by: Uuid,
) -> sqlx::Result<()> {
    sqlx::query!(
        "UPDATE envlab.request SET status = $3,
                return_reason = CASE WHEN $3 = 'testing' THEN $4 END,
                conclusion = CASE WHEN $3 = 'released' THEN $4 END,
                verified_at = CASE $3 WHEN 'testing' THEN NULL WHEN 'verified' THEN now()
                                      ELSE verified_at END,
                verified_by = CASE $3 WHEN 'testing' THEN NULL WHEN 'verified' THEN $5::uuid
                                      ELSE verified_by END,
                released_at = CASE WHEN $3 = 'released' THEN now() END,
                released_by = CASE WHEN $3 = 'released' THEN $5::uuid END
         WHERE facility_id = $1 AND id = $2",
        facility_id,
        id,
        status,
        note,
        by
    )
    .execute(c)
    .await?;
    Ok(())
}

// ----- payments --------------------------------------------------------------------------

#[derive(Debug)]
pub struct NewPayment<'a> {
    pub id: Uuid,
    pub number: &'a str,
    pub request_id: Uuid,
    pub paid_on: Date,
    pub amount: Decimal,
    pub method: &'a str,
    pub account_id: Option<Uuid>,
    pub reference: Option<&'a str>,
}

pub async fn insert_payment(
    c: &mut PgConnection,
    facility_id: Uuid,
    p: &NewPayment<'_>,
    by: Uuid,
) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO envlab.payment (id, facility_id, number, request_id, paid_on, amount, method,
                                     account_id, reference, created_by)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)",
        p.id,
        facility_id,
        p.number,
        p.request_id,
        p.paid_on,
        p.amount,
        p.method,
        p.account_id,
        p.reference,
        by
    )
    .execute(c)
    .await?;
    Ok(())
}

/// Voids the payment of a sample; returns its number, or None without one.
pub async fn void_payment(
    c: &mut PgConnection,
    facility_id: Uuid,
    request_id: Uuid,
    reason: &str,
    by: Uuid,
) -> sqlx::Result<Option<(Uuid, String)>> {
    let row = sqlx::query!(
        "UPDATE envlab.payment SET voided_at = now(), voided_by = $4, void_reason = $3
         WHERE facility_id = $1 AND request_id = $2 AND voided_at IS NULL
         RETURNING id, number",
        facility_id,
        request_id,
        reason,
        by
    )
    .fetch_optional(c)
    .await?;
    Ok(row.map(|r| (r.id, r.number)))
}
