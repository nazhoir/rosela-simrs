// SPDX-License-Identifier: AGPL-3.0-or-later
//! The library: titles, copies, members, loans and fines.

use rust_decimal::Decimal;
use sqlx::PgConnection;
use time::{Date, OffsetDateTime};
use uuid::Uuid;

#[derive(Debug, Clone, Copy)]
pub struct SettingRow {
    pub loan_days: i32,
    pub max_loans: i32,
    pub daily_fine: Decimal,
}

pub async fn setting(c: &mut PgConnection, facility_id: Uuid) -> sqlx::Result<Option<SettingRow>> {
    sqlx::query_as!(
        SettingRow,
        "SELECT loan_days, max_loans, daily_fine FROM library.setting WHERE facility_id = $1",
        facility_id
    )
    .fetch_optional(c)
    .await
}

pub async fn save_setting(
    c: &mut PgConnection,
    facility_id: Uuid,
    s: SettingRow,
    by: Uuid,
) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO library.setting (facility_id, loan_days, max_loans, daily_fine, updated_by)
         VALUES ($1, $2, $3, $4, $5)
         ON CONFLICT (facility_id) DO UPDATE SET loan_days = EXCLUDED.loan_days,
             max_loans = EXCLUDED.max_loans, daily_fine = EXCLUDED.daily_fine,
             updated_at = now(), updated_by = EXCLUDED.updated_by",
        facility_id,
        s.loan_days,
        s.max_loans,
        s.daily_fine,
        by
    )
    .execute(c)
    .await?;
    Ok(())
}

// ----- titles and copies -----------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct TitleRow {
    pub id: Uuid,
    pub code: String,
    pub kind: String,
    pub name: String,
    pub author: Option<String>,
    pub publisher: Option<String>,
    pub category: Option<String>,
    pub published_in: Option<i32>,
    pub isbn: Option<String>,
    pub pages: Option<i32>,
    pub note: Option<String>,
    pub is_active: bool,
    pub has_file: bool,
    pub copies: i64,
    /// In good order and not lent.
    pub available: i64,
}

pub async fn titles(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Option<Uuid>,
    search: Option<&str>,
    kind: Option<&str>,
) -> sqlx::Result<Vec<TitleRow>> {
    let like = search.map(|s| format!("%{}%", s.replace(['%', '_', '\\'], "")));
    sqlx::query_as!(
        TitleRow,
        r#"SELECT t.id, t.code, t.kind, t.name, t.author, t.publisher, t.category,
                  t.published_in, t.isbn, t.pages, t.note, t.is_active,
                  t.content IS NOT NULL AS "has_file!", n.copies AS "copies!",
                  n.available AS "available!"
           FROM library.title t
           CROSS JOIN LATERAL (
               SELECT count(*) AS copies,
                      count(*) FILTER (WHERE k.condition = 'good' AND l.id IS NULL) AS available
               FROM library.copy k
               LEFT JOIN library.loan l ON l.copy_id = k.id AND l.returned_on IS NULL
               WHERE k.title_id = t.id) n
           WHERE t.facility_id = $1 AND ($2::uuid IS NULL OR t.id = $2)
             AND ($3::text IS NULL OR t.name ILIKE $3 OR t.author ILIKE $3 OR t.code ILIKE $3
                  OR t.isbn ILIKE $3 OR t.category ILIKE $3 OR t.publisher ILIKE $3)
             AND ($4::text IS NULL OR t.kind = $4)
           ORDER BY t.is_active DESC, t.name, t.code LIMIT 500"#,
        facility_id,
        id,
        like,
        kind
    )
    .fetch_all(c)
    .await
}

pub async fn save_title(
    c: &mut PgConnection,
    facility_id: Uuid,
    t: &TitleRow,
    by: Uuid,
) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO library.title (id, facility_id, code, kind, name, author, publisher, category,
                                    published_in, isbn, pages, note, is_active, created_by)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14)
         ON CONFLICT (id) DO UPDATE SET code = EXCLUDED.code, kind = EXCLUDED.kind,
             name = EXCLUDED.name, author = EXCLUDED.author, publisher = EXCLUDED.publisher,
             category = EXCLUDED.category, published_in = EXCLUDED.published_in,
             isbn = EXCLUDED.isbn, pages = EXCLUDED.pages, note = EXCLUDED.note,
             is_active = EXCLUDED.is_active",
        t.id,
        facility_id,
        t.code,
        t.kind,
        t.name,
        t.author,
        t.publisher,
        t.category,
        t.published_in,
        t.isbn,
        t.pages,
        t.note,
        t.is_active,
        by
    )
    .execute(c)
    .await?;
    Ok(())
}

pub async fn save_file(
    c: &mut PgConnection,
    facility_id: Uuid,
    title_id: Uuid,
    content: &[u8],
    media_type: &str,
    sha256: &str,
) -> sqlx::Result<()> {
    sqlx::query!(
        "UPDATE library.title SET content = $3, media_type = $4, sha256 = $5
         WHERE facility_id = $1 AND id = $2",
        facility_id,
        title_id,
        content,
        media_type,
        sha256
    )
    .execute(c)
    .await?;
    Ok(())
}

pub async fn file(
    c: &mut PgConnection,
    facility_id: Uuid,
    title_id: Uuid,
) -> sqlx::Result<Option<(String, Vec<u8>)>> {
    let row = sqlx::query!(
        r#"SELECT media_type AS "media_type!", content AS "content!" FROM library.title
           WHERE facility_id = $1 AND id = $2 AND content IS NOT NULL"#,
        facility_id,
        title_id
    )
    .fetch_optional(c)
    .await?;
    Ok(row.map(|r| (r.media_type, r.content)))
}

/// Authors, publishers, categories and places used before.
pub async fn words(c: &mut PgConnection, facility_id: Uuid) -> sqlx::Result<Vec<(String, String)>> {
    let rows = sqlx::query!(
        r#"SELECT DISTINCT w.field AS "field!", w.word AS "word!" FROM (
               SELECT v.field, v.word FROM library.title t
               CROSS JOIN LATERAL (VALUES ('author', t.author), ('publisher', t.publisher),
                                          ('category', t.category)) AS v (field, word)
               WHERE t.facility_id = $1
               UNION ALL
               SELECT v.field, v.word FROM library.copy k
               CROSS JOIN LATERAL (VALUES ('room', k.room), ('shelf', k.shelf), ('box', k.box))
                   AS v (field, word)
               WHERE k.facility_id = $1) w
           WHERE w.word IS NOT NULL ORDER BY 1, 2"#,
        facility_id
    )
    .fetch_all(c)
    .await?;
    Ok(rows.into_iter().map(|r| (r.field, r.word)).collect())
}

#[derive(Debug, Clone)]
pub struct CopyRow {
    pub id: Uuid,
    pub title_id: Uuid,
    pub title_name: String,
    pub number: String,
    pub source: String,
    pub acquired_on: Option<Date>,
    pub price: Option<Decimal>,
    pub condition: String,
    pub room: Option<String>,
    pub shelf: Option<String>,
    pub box_no: Option<String>,
    pub lent_to: Option<String>,
    pub due_on: Option<Date>,
}

pub async fn copies(
    c: &mut PgConnection,
    facility_id: Uuid,
    title_id: Option<Uuid>,
    id: Option<Uuid>,
    number: Option<&str>,
) -> sqlx::Result<Vec<CopyRow>> {
    sqlx::query_as!(
        CopyRow,
        r#"SELECT k.id, k.title_id, t.name AS title_name, k.number, k.source, k.acquired_on,
                  k.price, k.condition, k.room, k.shelf, k.box AS box_no,
                  m.name AS "lent_to?", l.due_on AS "due_on?"
           FROM library.copy k
           JOIN library.title t ON t.id = k.title_id
           LEFT JOIN library.loan l ON l.copy_id = k.id AND l.returned_on IS NULL
           LEFT JOIN library.member m ON m.id = l.member_id
           WHERE k.facility_id = $1 AND ($2::uuid IS NULL OR k.title_id = $2)
             AND ($3::uuid IS NULL OR k.id = $3)
             AND ($4::text IS NULL OR lower(k.number) = lower($4))
           ORDER BY k.number LIMIT 1000"#,
        facility_id,
        title_id,
        id,
        number
    )
    .fetch_all(c)
    .await
}

pub async fn save_copy(c: &mut PgConnection, facility_id: Uuid, k: &CopyRow) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO library.copy (id, facility_id, title_id, number, source, acquired_on, price,
                                   condition, room, shelf, box)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)
         ON CONFLICT (id) DO UPDATE SET number = EXCLUDED.number, source = EXCLUDED.source,
             acquired_on = EXCLUDED.acquired_on, price = EXCLUDED.price,
             condition = EXCLUDED.condition, room = EXCLUDED.room, shelf = EXCLUDED.shelf,
             box = EXCLUDED.box",
        k.id,
        facility_id,
        k.title_id,
        k.number,
        k.source,
        k.acquired_on,
        k.price,
        k.condition,
        k.room,
        k.shelf,
        k.box_no
    )
    .execute(c)
    .await?;
    Ok(())
}

// ----- members ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct MemberRow {
    pub id: Uuid,
    pub code: String,
    pub kind: String,
    pub name: String,
    pub identity_no: Option<String>,
    pub phone: Option<String>,
    pub email: Option<String>,
    pub address: Option<String>,
    pub joined_on: Date,
    pub valid_until: Option<Date>,
    /// What the member has at home.
    pub loans: i64,
    pub fines_due: Decimal,
}

pub async fn members(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Option<Uuid>,
    search: Option<&str>,
) -> sqlx::Result<Vec<MemberRow>> {
    let like = search.map(|s| format!("%{}%", s.replace(['%', '_', '\\'], "")));
    sqlx::query_as!(
        MemberRow,
        r#"SELECT m.id, m.code, m.kind, m.name, m.identity_no, m.phone, m.email, m.address,
                  m.joined_on, m.valid_until,
                  (SELECT count(*) FROM library.loan l
                   WHERE l.member_id = m.id AND l.returned_on IS NULL) AS "loans!",
                  (SELECT coalesce(sum(f.amount), 0) FROM library.fine f
                   JOIN library.loan l ON l.id = f.loan_id
                   WHERE l.member_id = m.id AND f.paid_at IS NULL AND f.waived_at IS NULL)
                      AS "fines_due!"
           FROM library.member m
           WHERE m.facility_id = $1 AND ($2::uuid IS NULL OR m.id = $2)
             AND ($3::text IS NULL OR m.name ILIKE $3 OR m.code ILIKE $3
                  OR m.identity_no ILIKE $3)
           ORDER BY m.name LIMIT 500"#,
        facility_id,
        id,
        like
    )
    .fetch_all(c)
    .await
}

/// Two loans to one member wait for each other.
pub async fn lock_member(c: &mut PgConnection, facility_id: Uuid, id: Uuid) -> sqlx::Result<()> {
    sqlx::query!(
        "SELECT id FROM library.member WHERE facility_id = $1 AND id = $2 FOR UPDATE",
        facility_id,
        id
    )
    .fetch_optional(c)
    .await?;
    Ok(())
}

pub async fn save_member(
    c: &mut PgConnection,
    facility_id: Uuid,
    m: &MemberRow,
) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO library.member (id, facility_id, code, kind, name, identity_no, phone, email,
                                     address, joined_on, valid_until)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)
         ON CONFLICT (id) DO UPDATE SET code = EXCLUDED.code, kind = EXCLUDED.kind,
             name = EXCLUDED.name, identity_no = EXCLUDED.identity_no, phone = EXCLUDED.phone,
             email = EXCLUDED.email, address = EXCLUDED.address, joined_on = EXCLUDED.joined_on,
             valid_until = EXCLUDED.valid_until",
        m.id,
        facility_id,
        m.code,
        m.kind,
        m.name,
        m.identity_no,
        m.phone,
        m.email,
        m.address,
        m.joined_on,
        m.valid_until
    )
    .execute(c)
    .await?;
    Ok(())
}

// ----- loans -----------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct LoanRow {
    pub id: Uuid,
    pub copy_id: Uuid,
    pub copy_number: String,
    pub copy_price: Option<Decimal>,
    pub title_name: String,
    pub member_id: Uuid,
    pub member_code: String,
    pub member_name: String,
    pub lent_on: Date,
    pub due_on: Date,
    pub daily_fine: Decimal,
    pub returned_on: Option<Date>,
    pub return_condition: Option<String>,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct LoanFilter {
    pub id: Option<Uuid>,
    /// Not back yet.
    pub open: bool,
    pub member_id: Option<Uuid>,
    /// Lent in this period.
    pub period: Option<(Date, Date)>,
}

pub async fn loans(
    c: &mut PgConnection,
    facility_id: Uuid,
    f: LoanFilter,
) -> sqlx::Result<Vec<LoanRow>> {
    sqlx::query_as!(
        LoanRow,
        "SELECT l.id, l.copy_id, k.number AS copy_number, k.price AS copy_price,
                t.name AS title_name, l.member_id, m.code AS member_code, m.name AS member_name,
                l.lent_on, l.due_on, l.daily_fine, l.returned_on, l.return_condition
         FROM library.loan l
         JOIN library.copy k ON k.id = l.copy_id
         JOIN library.title t ON t.id = k.title_id
         JOIN library.member m ON m.id = l.member_id
         WHERE l.facility_id = $1 AND ($2::uuid IS NULL OR l.id = $2)
           AND (NOT $3 OR l.returned_on IS NULL)
           AND ($4::uuid IS NULL OR l.member_id = $4)
           AND ($5::date IS NULL OR l.lent_on BETWEEN $5 AND $6)
         ORDER BY l.returned_on IS NOT NULL, l.due_on, m.name LIMIT 1000",
        facility_id,
        f.id,
        f.open,
        f.member_id,
        f.period.map(|p| p.0),
        f.period.map(|p| p.1)
    )
    .fetch_all(c)
    .await
}

#[derive(Debug, Clone, Copy)]
pub struct NewLoan {
    pub id: Uuid,
    pub copy_id: Uuid,
    pub member_id: Uuid,
    pub lent_on: Date,
    pub due_on: Date,
    pub daily_fine: Decimal,
}

/// Lends a copy. False when someone has it.
pub async fn lend(
    c: &mut PgConnection,
    facility_id: Uuid,
    l: NewLoan,
    by: Uuid,
) -> sqlx::Result<bool> {
    let done = sqlx::query!(
        "INSERT INTO library.loan (id, facility_id, copy_id, member_id, lent_on, due_on,
                                   daily_fine, lent_by)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
         ON CONFLICT (copy_id) WHERE returned_on IS NULL DO NOTHING",
        l.id,
        facility_id,
        l.copy_id,
        l.member_id,
        l.lent_on,
        l.due_on,
        l.daily_fine,
        by
    )
    .execute(c)
    .await?;
    Ok(done.rows_affected() == 1)
}

/// Moves the day a loan is due. False when it is back already.
pub async fn extend(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Uuid,
    due_on: Date,
) -> sqlx::Result<bool> {
    let done = sqlx::query!(
        "UPDATE library.loan SET due_on = $3
         WHERE facility_id = $1 AND id = $2 AND returned_on IS NULL",
        facility_id,
        id,
        due_on
    )
    .execute(c)
    .await?;
    Ok(done.rows_affected() == 1)
}

/// Ends a loan, and keeps the state the copy came back in. False when it was
/// ended before.
pub async fn give_back(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Uuid,
    on: Date,
    condition: &str,
    by: Uuid,
) -> sqlx::Result<bool> {
    let done = sqlx::query!(
        "WITH back AS (
             UPDATE library.loan SET returned_on = $3, return_condition = $4, returned_by = $5
             WHERE facility_id = $1 AND id = $2 AND returned_on IS NULL
             RETURNING copy_id)
         UPDATE library.copy k SET condition = $4 FROM back WHERE k.id = back.copy_id",
        facility_id,
        id,
        on,
        condition,
        by
    )
    .execute(c)
    .await?;
    Ok(done.rows_affected() == 1)
}

// ----- fines -----------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct FineRow {
    pub id: Uuid,
    pub number: String,
    pub loan_id: Uuid,
    pub member_code: String,
    pub member_name: String,
    pub title_name: String,
    pub reason: String,
    pub amount: Decimal,
    pub created_on: Date,
    pub paid_at: Option<OffsetDateTime>,
    pub paid_by_name: Option<String>,
    pub method: Option<String>,
    pub waived_at: Option<OffsetDateTime>,
    pub waive_reason: Option<String>,
}

pub async fn fines(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Option<Uuid>,
    loan_id: Option<Uuid>,
    due: bool,
    period: Option<(Date, Date)>,
) -> sqlx::Result<Vec<FineRow>> {
    sqlx::query_as!(
        FineRow,
        r#"SELECT f.id, f.number, f.loan_id, m.code AS member_code, m.name AS member_name,
                  t.name AS title_name, f.reason, f.amount, f.created_on, f.paid_at,
                  u.display_name AS "paid_by_name?", f.method, f.waived_at, f.waive_reason
           FROM library.fine f
           JOIN library.loan l ON l.id = f.loan_id
           JOIN library.member m ON m.id = l.member_id
           JOIN library.copy k ON k.id = l.copy_id
           JOIN library.title t ON t.id = k.title_id
           LEFT JOIN iam.user_account u ON u.id = f.paid_by
           WHERE f.facility_id = $1 AND ($2::uuid IS NULL OR f.id = $2)
             AND ($3::uuid IS NULL OR f.loan_id = $3)
             AND (NOT $4 OR (f.paid_at IS NULL AND f.waived_at IS NULL))
             AND ($5::date IS NULL OR f.created_on BETWEEN $5 AND $6)
           ORDER BY f.created_on DESC, f.number DESC LIMIT 1000"#,
        facility_id,
        id,
        loan_id,
        due,
        period.map(|p| p.0),
        period.map(|p| p.1)
    )
    .fetch_all(c)
    .await
}

#[derive(Debug, Clone, Copy)]
pub struct NewFine<'a> {
    pub loan_id: Uuid,
    pub number: &'a str,
    pub reason: &'a str,
    pub amount: Decimal,
    pub on: Date,
}

pub async fn insert_fine(
    c: &mut PgConnection,
    facility_id: Uuid,
    f: NewFine<'_>,
) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO library.fine (id, facility_id, loan_id, number, reason, amount, created_on)
         VALUES ($1, $2, $3, $4, $5, $6, $7)",
        Uuid::now_v7(),
        facility_id,
        f.loan_id,
        f.number,
        f.reason,
        f.amount,
        f.on
    )
    .execute(c)
    .await?;
    Ok(())
}

/// Takes the money of a fine. False when it is paid or let off already.
pub async fn pay_fine(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Uuid,
    method: &str,
    reference: Option<&str>,
    by: Uuid,
) -> sqlx::Result<bool> {
    let done = sqlx::query!(
        "UPDATE library.fine SET paid_at = now(), paid_by = $5, method = $3, reference = $4
         WHERE facility_id = $1 AND id = $2 AND paid_at IS NULL AND waived_at IS NULL",
        facility_id,
        id,
        method,
        reference,
        by
    )
    .execute(c)
    .await?;
    Ok(done.rows_affected() == 1)
}

pub async fn waive_fine(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Uuid,
    reason: &str,
    by: Uuid,
) -> sqlx::Result<bool> {
    let done = sqlx::query!(
        "UPDATE library.fine SET waived_at = now(), waived_by = $4, waive_reason = $3
         WHERE facility_id = $1 AND id = $2 AND paid_at IS NULL AND waived_at IS NULL",
        facility_id,
        id,
        reason,
        by
    )
    .execute(c)
    .await?;
    Ok(done.rows_affected() == 1)
}
