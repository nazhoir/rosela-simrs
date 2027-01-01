// SPDX-License-Identifier: AGPL-3.0-or-later
//! The archive of letters, and the car park.

use rust_decimal::Decimal;
use sqlx::PgConnection;
use time::{Date, OffsetDateTime};
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct LetterRow {
    pub id: Uuid,
    pub direction: String,
    pub number: String,
    pub letter_no: String,
    pub letter_on: Date,
    pub handled_on: Date,
    pub sender: String,
    pub recipient: String,
    pub subject: String,
    pub classification: Option<String>,
    pub secrecy: String,
    pub urgency: String,
    pub attachments: Option<String>,
    pub copies_to: Option<String>,
    pub reply_by: Option<Date>,
    pub replied_on: Option<Date>,
    pub reply_id: Option<Uuid>,
    pub reply_number: Option<String>,
    pub room: Option<String>,
    pub cabinet: Option<String>,
    pub shelf: Option<String>,
    pub folder: Option<String>,
    pub status: String,
    pub note: Option<String>,
    pub media_type: Option<String>,
    pub created_by_name: String,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct LetterFilter<'a> {
    pub id: Option<Uuid>,
    pub direction: Option<&'a str>,
    pub search: Option<&'a str>,
    pub period: Option<(Date, Date)>,
    /// Only letters whose answer is still owed.
    pub unanswered: bool,
    pub confidential: bool,
}

pub async fn letters(
    c: &mut PgConnection,
    facility_id: Uuid,
    f: LetterFilter<'_>,
) -> sqlx::Result<Vec<LetterRow>> {
    let like = f
        .search
        .map(|s| format!("%{}%", s.replace(['%', '_', '\\'], "")));
    sqlx::query_as!(
        LetterRow,
        r#"SELECT l.id, l.direction, l.number, l.letter_no, l.letter_on, l.handled_on, l.sender,
                  l.recipient, l.subject, l.classification, l.secrecy, l.urgency, l.attachments,
                  l.copies_to, l.reply_by, l.replied_on, l.reply_id, r.number AS "reply_number?",
                  l.room, l.cabinet, l.shelf, l.folder, l.status, l.note, l.media_type,
                  u.display_name AS created_by_name
           FROM office.letter l
           JOIN iam.user_account u ON u.id = l.created_by
           LEFT JOIN office.letter r ON r.id = l.reply_id
           WHERE l.facility_id = $1 AND l.removed_at IS NULL
             AND ($2::uuid IS NULL OR l.id = $2)
             AND ($3::text IS NULL OR l.direction = $3)
             AND ($4::date IS NULL OR l.handled_on BETWEEN $4 AND $5)
             AND ($6::text IS NULL OR l.number ILIKE $6 OR l.letter_no ILIKE $6
                  OR l.sender ILIKE $6 OR l.recipient ILIKE $6 OR l.subject ILIKE $6
                  OR l.classification ILIKE $6)
             AND (NOT $7 OR (l.reply_by IS NOT NULL AND l.replied_on IS NULL))
             AND ($8 OR l.secrecy <> 'confidential')
           ORDER BY l.handled_on DESC, l.number DESC LIMIT 1000"#,
        facility_id,
        f.id,
        f.direction,
        f.period.map(|p| p.0),
        f.period.map(|p| p.1),
        like,
        f.unanswered,
        f.confidential
    )
    .fetch_all(c)
    .await
}

/// Adds or changes a letter. Its number and direction stay as they were.
pub async fn save_letter(
    c: &mut PgConnection,
    facility_id: Uuid,
    r: &LetterRow,
    by: Uuid,
) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO office.letter (id, facility_id, direction, number, letter_no, letter_on,
                handled_on, sender, recipient, subject, classification, secrecy, urgency,
                attachments, copies_to, reply_by, replied_on, reply_id, room, cabinet, shelf,
                folder, status, note, created_by)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16, $17, $18,
                 $19, $20, $21, $22, $23, $24, $25)
         ON CONFLICT (id) DO UPDATE SET letter_no = EXCLUDED.letter_no,
             letter_on = EXCLUDED.letter_on, handled_on = EXCLUDED.handled_on,
             sender = EXCLUDED.sender, recipient = EXCLUDED.recipient,
             subject = EXCLUDED.subject, classification = EXCLUDED.classification,
             secrecy = EXCLUDED.secrecy, urgency = EXCLUDED.urgency,
             attachments = EXCLUDED.attachments, copies_to = EXCLUDED.copies_to,
             reply_by = EXCLUDED.reply_by, replied_on = EXCLUDED.replied_on,
             reply_id = EXCLUDED.reply_id, room = EXCLUDED.room, cabinet = EXCLUDED.cabinet,
             shelf = EXCLUDED.shelf, folder = EXCLUDED.folder, status = EXCLUDED.status,
             note = EXCLUDED.note",
        r.id,
        facility_id,
        r.direction,
        r.number,
        r.letter_no,
        r.letter_on,
        r.handled_on,
        r.sender,
        r.recipient,
        r.subject,
        r.classification,
        r.secrecy,
        r.urgency,
        r.attachments,
        r.copies_to,
        r.reply_by,
        r.replied_on,
        r.reply_id,
        r.room,
        r.cabinet,
        r.shelf,
        r.folder,
        r.status,
        r.note,
        by
    )
    .execute(c)
    .await?;
    Ok(())
}

pub async fn remove_letter(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Uuid,
    reason: &str,
    by: Uuid,
) -> sqlx::Result<bool> {
    let done = sqlx::query!(
        "UPDATE office.letter SET removed_at = now(), removed_by = $4, remove_reason = $3
         WHERE facility_id = $1 AND id = $2 AND removed_at IS NULL",
        facility_id,
        id,
        reason,
        by
    )
    .execute(c)
    .await?;
    Ok(done.rows_affected() == 1)
}

/// Puts the scan of a letter in place of the one before.
pub async fn save_scan(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Uuid,
    content: &[u8],
    media_type: &str,
    sha256: &str,
) -> sqlx::Result<()> {
    sqlx::query!(
        "UPDATE office.letter SET content = $3, media_type = $4, sha256 = $5
         WHERE facility_id = $1 AND id = $2",
        facility_id,
        id,
        content,
        media_type,
        sha256
    )
    .execute(c)
    .await?;
    Ok(())
}

pub async fn scan(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Uuid,
) -> sqlx::Result<Option<(String, Vec<u8>)>> {
    let row = sqlx::query!(
        r#"SELECT media_type AS "media_type!", content AS "content!" FROM office.letter
           WHERE facility_id = $1 AND id = $2 AND content IS NOT NULL AND removed_at IS NULL"#,
        facility_id,
        id
    )
    .fetch_optional(c)
    .await?;
    Ok(row.map(|r| (r.media_type, r.content)))
}

/// The words used before for where letters are kept and how they are filed.
pub async fn words(c: &mut PgConnection, facility_id: Uuid) -> sqlx::Result<Vec<(String, String)>> {
    let rows = sqlx::query!(
        r#"SELECT DISTINCT v.field AS "field!", v.word AS "word!"
           FROM office.letter l
           CROSS JOIN LATERAL (VALUES ('classification', l.classification), ('room', l.room),
                                      ('cabinet', l.cabinet), ('shelf', l.shelf),
                                      ('folder', l.folder)) AS v (field, word)
           WHERE l.facility_id = $1 AND l.removed_at IS NULL AND v.word IS NOT NULL
             AND l.secrecy <> 'confidential'
           ORDER BY 1, 2"#,
        facility_id
    )
    .fetch_all(c)
    .await?;
    Ok(rows.into_iter().map(|r| (r.field, r.word)).collect())
}

// ----- car park --------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct RateRow {
    pub id: Uuid,
    pub name: String,
    pub unit: String,
    pub price: Decimal,
    pub is_active: bool,
}

pub async fn rates(c: &mut PgConnection, facility_id: Uuid) -> sqlx::Result<Vec<RateRow>> {
    sqlx::query_as!(
        RateRow,
        "SELECT id, name, unit, price, is_active FROM office.parking_rate
         WHERE facility_id = $1 ORDER BY is_active DESC, name",
        facility_id
    )
    .fetch_all(c)
    .await
}

/// Adds or changes a rate. False when another one has the name.
pub async fn save_rate(c: &mut PgConnection, facility_id: Uuid, r: &RateRow) -> sqlx::Result<bool> {
    let done = sqlx::query!(
        "INSERT INTO office.parking_rate (id, facility_id, name, unit, price, is_active)
         SELECT $1, $2, $3, $4, $5, $6
         WHERE NOT EXISTS (SELECT FROM office.parking_rate
                           WHERE facility_id = $2 AND lower(name) = lower($3) AND id <> $1)
         ON CONFLICT (id) DO UPDATE SET name = EXCLUDED.name, unit = EXCLUDED.unit,
             price = EXCLUDED.price, is_active = EXCLUDED.is_active",
        r.id,
        facility_id,
        r.name,
        r.unit,
        r.price,
        r.is_active
    )
    .execute(c)
    .await?;
    Ok(done.rows_affected() == 1)
}

#[derive(Debug, Clone)]
pub struct CardRow {
    pub id: Uuid,
    pub number: String,
    pub barcode: String,
    pub is_active: bool,
    pub in_use: bool,
}

pub async fn cards(c: &mut PgConnection, facility_id: Uuid) -> sqlx::Result<Vec<CardRow>> {
    sqlx::query_as!(
        CardRow,
        r#"SELECT k.id, k.number, k.barcode, k.is_active,
                  EXISTS (SELECT FROM office.parking_stay s
                          WHERE s.card_id = k.id AND s.left_at IS NULL) AS "in_use!"
           FROM office.parking_card k WHERE k.facility_id = $1
           ORDER BY k.is_active DESC, k.number"#,
        facility_id
    )
    .fetch_all(c)
    .await
}

/// Adds or changes a card. False when another one has its number or barcode.
pub async fn save_card(c: &mut PgConnection, facility_id: Uuid, r: &CardRow) -> sqlx::Result<bool> {
    let done = sqlx::query!(
        "INSERT INTO office.parking_card (id, facility_id, number, barcode, is_active)
         SELECT $1, $2, $3, $4, $5
         WHERE NOT EXISTS (SELECT FROM office.parking_card
                           WHERE facility_id = $2 AND id <> $1
                             AND (lower(number) = lower($3) OR lower(barcode) = lower($4)))
         ON CONFLICT (id) DO UPDATE SET number = EXCLUDED.number, barcode = EXCLUDED.barcode,
             is_active = EXCLUDED.is_active",
        r.id,
        facility_id,
        r.number,
        r.barcode,
        r.is_active
    )
    .execute(c)
    .await?;
    Ok(done.rows_affected() == 1)
}

#[derive(Debug, Clone)]
pub struct StayRow {
    pub id: Uuid,
    pub number: String,
    pub card_number: Option<String>,
    pub plate: String,
    pub rate: String,
    pub unit: String,
    pub price: Decimal,
    pub entered_at: OffsetDateTime,
    pub entered_by_name: String,
    pub left_at: Option<OffsetDateTime>,
    pub left_by_name: Option<String>,
    pub units: Option<i32>,
    pub amount: Option<Decimal>,
    pub note: Option<String>,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct StayFilter<'a> {
    pub id: Option<Uuid>,
    /// A ticket number, a card, its barcode, or a plate.
    pub code: Option<&'a str>,
    /// Vehicles that are still there.
    pub inside: bool,
    /// The day they left.
    pub period: Option<(Date, Date)>,
}

pub async fn stays(
    c: &mut PgConnection,
    facility_id: Uuid,
    f: StayFilter<'_>,
) -> sqlx::Result<Vec<StayRow>> {
    sqlx::query_as!(
        StayRow,
        r#"SELECT s.id, s.number, k.number AS "card_number?", s.plate, r.name AS rate, s.unit,
                  s.price, s.entered_at, u.display_name AS entered_by_name, s.left_at,
                  l.display_name AS "left_by_name?", s.units, s.amount, s.note
           FROM office.parking_stay s
           JOIN office.parking_rate r ON r.id = s.rate_id
           JOIN iam.user_account u ON u.id = s.entered_by
           JOIN core.facility f ON f.id = s.facility_id
           LEFT JOIN office.parking_card k ON k.id = s.card_id
           LEFT JOIN iam.user_account l ON l.id = s.left_by
           WHERE s.facility_id = $1 AND ($2::uuid IS NULL OR s.id = $2)
             AND ($3::text IS NULL
                  OR lower($3) IN (lower(s.number), lower(k.number), lower(k.barcode))
                  OR s.plate = upper(regexp_replace($3, '\s', '', 'g')))
             AND (NOT $4 OR s.left_at IS NULL)
             AND ($5::date IS NULL
                  OR (s.left_at AT TIME ZONE f.time_zone)::date BETWEEN $5 AND $6)
           ORDER BY s.entered_at DESC LIMIT 2000"#,
        facility_id,
        f.id,
        f.code,
        f.inside,
        f.period.map(|p| p.0),
        f.period.map(|p| p.1)
    )
    .fetch_all(c)
    .await
}

#[derive(Debug)]
pub struct NewStay<'a> {
    pub id: Uuid,
    pub number: &'a str,
    pub card_id: Option<Uuid>,
    pub plate: &'a str,
    pub rate_id: Uuid,
    pub unit: &'a str,
    pub price: Decimal,
    pub note: Option<&'a str>,
}

/// Lets a vehicle in. False when it, or its card, is inside already.
pub async fn enter(
    c: &mut PgConnection,
    facility_id: Uuid,
    s: &NewStay<'_>,
    by: Uuid,
) -> sqlx::Result<bool> {
    let done = sqlx::query!(
        "INSERT INTO office.parking_stay (id, facility_id, number, card_id, plate, rate_id, unit,
                                          price, note, entered_by)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)
         ON CONFLICT DO NOTHING",
        s.id,
        facility_id,
        s.number,
        s.card_id,
        s.plate,
        s.rate_id,
        s.unit,
        s.price,
        s.note,
        by
    )
    .execute(c)
    .await?;
    Ok(done.rows_affected() == 1)
}

/// Lets a vehicle out. False when it left already.
pub async fn leave(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Uuid,
    at: OffsetDateTime,
    units: i32,
    amount: Decimal,
    by: Uuid,
) -> sqlx::Result<bool> {
    let done = sqlx::query!(
        "UPDATE office.parking_stay SET left_at = greatest($3, entered_at), units = $4,
                amount = $5, left_by = $6
         WHERE facility_id = $1 AND id = $2 AND left_at IS NULL",
        facility_id,
        id,
        at,
        units,
        amount,
        by
    )
    .execute(c)
    .await?;
    Ok(done.rows_affected() == 1)
}
