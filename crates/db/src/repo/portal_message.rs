// SPDX-License-Identifier: AGPL-3.0-or-later
//! Announcements and conversations of the patient portal.

use sqlx::PgConnection;
use time::{Date, OffsetDateTime};
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct AnnouncementRow {
    pub id: Uuid,
    pub title: String,
    pub body: String,
    pub starts_on: Date,
    pub ends_on: Option<Date>,
    pub updated_by_name: String,
}

/// The announcements of a facility, newest first; with `on` only those that
/// show on that day.
pub async fn announcements(
    c: &mut PgConnection,
    facility_id: Uuid,
    on: Option<Date>,
) -> sqlx::Result<Vec<AnnouncementRow>> {
    sqlx::query_as!(
        AnnouncementRow,
        "SELECT a.id, a.title, a.body, a.starts_on, a.ends_on, u.display_name AS updated_by_name
         FROM portal.announcement a JOIN iam.user_account u ON u.id = a.updated_by
         WHERE a.facility_id = $1 AND a.removed_at IS NULL
           AND ($2::date IS NULL OR (a.starts_on <= $2 AND (a.ends_on IS NULL OR a.ends_on >= $2)))
         ORDER BY a.starts_on DESC, a.created_at DESC LIMIT 200",
        facility_id,
        on
    )
    .fetch_all(c)
    .await
}

#[derive(Debug, Clone, Copy)]
pub struct NewAnnouncement<'a> {
    pub title: &'a str,
    pub body: &'a str,
    pub starts_on: Date,
    pub ends_on: Option<Date>,
}

pub async fn insert_announcement(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Uuid,
    a: &NewAnnouncement<'_>,
    by: Uuid,
) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO portal.announcement (id, facility_id, title, body, starts_on, ends_on,
                created_by, updated_by)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $7)",
        id,
        facility_id,
        a.title,
        a.body,
        a.starts_on,
        a.ends_on,
        by
    )
    .execute(c)
    .await?;
    Ok(())
}

pub async fn update_announcement(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Uuid,
    a: &NewAnnouncement<'_>,
    by: Uuid,
) -> sqlx::Result<bool> {
    let n = sqlx::query!(
        "UPDATE portal.announcement SET title = $3, body = $4, starts_on = $5, ends_on = $6,
                updated_by = $7, updated_at = now()
         WHERE facility_id = $1 AND id = $2 AND removed_at IS NULL",
        facility_id,
        id,
        a.title,
        a.body,
        a.starts_on,
        a.ends_on,
        by
    )
    .execute(c)
    .await?
    .rows_affected();
    Ok(n == 1)
}

pub async fn remove_announcement(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Uuid,
    by: Uuid,
) -> sqlx::Result<bool> {
    let n = sqlx::query!(
        "UPDATE portal.announcement SET removed_at = now(), updated_by = $3, updated_at = now()
         WHERE facility_id = $1 AND id = $2 AND removed_at IS NULL",
        facility_id,
        id,
        by
    )
    .execute(c)
    .await?
    .rows_affected();
    Ok(n == 1)
}

// ----- conversations ----------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct ConversationRow {
    pub id: Uuid,
    pub patient_id: Uuid,
    pub mrn: String,
    pub patient_name: String,
    pub kind: String,
    pub subject: String,
    pub created_at: OffsetDateTime,
    pub last_at: OffsetDateTime,
    pub waiting: bool,
    pub closed_at: Option<OffsetDateTime>,
    pub unread: i64,
}

#[derive(Debug, Default)]
pub struct ConversationFilter {
    pub id: Option<Uuid>,
    pub patient_id: Option<Uuid>,
    pub open_only: bool,
    /// Counts as unread what the staff wrote, for the patient's own list.
    pub for_patient: bool,
}

/// Conversations, those that wait for an answer first.
pub async fn conversations(
    c: &mut PgConnection,
    facility_id: Uuid,
    f: &ConversationFilter,
) -> sqlx::Result<Vec<ConversationRow>> {
    sqlx::query_as!(
        ConversationRow,
        r#"SELECT k.id, k.patient_id, p.mrn, p.full_name AS patient_name, k.kind, k.subject,
                  k.created_at, k.last_at, k.waiting, k.closed_at,
                  (SELECT count(*) FROM portal.message m
                   WHERE m.conversation_id = k.id AND m.read_at IS NULL
                     AND (m.author_id IS NOT NULL) = $5) AS "unread!"
           FROM portal.conversation k JOIN patient.patient p ON p.id = k.patient_id
           WHERE k.facility_id = $1 AND ($2::uuid IS NULL OR k.id = $2)
             AND ($3::uuid IS NULL OR k.patient_id = $3) AND (NOT $4 OR k.closed_at IS NULL)
           ORDER BY (k.waiting AND k.closed_at IS NULL) DESC, k.last_at DESC LIMIT 300"#,
        facility_id,
        f.id,
        f.patient_id,
        f.open_only,
        f.for_patient
    )
    .fetch_all(c)
    .await
}

/// Locks an open conversation of a patient; `None` when there is none.
pub async fn lock_open(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Uuid,
) -> sqlx::Result<Option<(Uuid, bool)>> {
    Ok(sqlx::query!(
        r#"SELECT patient_id, closed_at IS NOT NULL AS "closed!" FROM portal.conversation
           WHERE facility_id = $1 AND id = $2 FOR UPDATE"#,
        facility_id,
        id
    )
    .fetch_optional(c)
    .await?
    .map(|r| (r.patient_id, r.closed)))
}

pub async fn insert_conversation(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Uuid,
    patient_id: Uuid,
    kind: &str,
    subject: &str,
) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO portal.conversation (id, facility_id, patient_id, kind, subject)
         VALUES ($1, $2, $3, $4, $5)",
        id,
        facility_id,
        patient_id,
        kind,
        subject
    )
    .execute(c)
    .await?;
    Ok(())
}

pub async fn close_conversation(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Uuid,
    by: Uuid,
) -> sqlx::Result<()> {
    sqlx::query!(
        "UPDATE portal.conversation SET closed_at = now(), closed_by = $3, waiting = false
         WHERE facility_id = $1 AND id = $2",
        facility_id,
        id,
        by
    )
    .execute(c)
    .await?;
    Ok(())
}

#[derive(Debug, Clone)]
pub struct MessageRow {
    pub id: Uuid,
    pub conversation_id: Uuid,
    pub from_patient: bool,
    pub author_name: String,
    pub body: String,
    pub sent_at: OffsetDateTime,
    pub read_at: Option<OffsetDateTime>,
}

pub async fn messages(
    c: &mut PgConnection,
    facility_id: Uuid,
    conversations: &[Uuid],
) -> sqlx::Result<Vec<MessageRow>> {
    sqlx::query_as!(
        MessageRow,
        r#"SELECT id, conversation_id, author_id IS NULL AS "from_patient!", author_name, body,
                  sent_at, read_at
           FROM portal.message WHERE facility_id = $1 AND conversation_id = ANY($2)
           ORDER BY sent_at, id"#,
        facility_id,
        conversations
    )
    .fetch_all(c)
    .await
}

/// Adds a message, and notes who has to answer now.
pub async fn insert_message(
    c: &mut PgConnection,
    facility_id: Uuid,
    conversation_id: Uuid,
    author_id: Option<Uuid>,
    author_name: &str,
    body: &str,
) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO portal.message (id, facility_id, conversation_id, author_id, author_name, body)
         VALUES ($1, $2, $3, $4, $5, $6)",
        Uuid::now_v7(),
        facility_id,
        conversation_id,
        author_id,
        author_name,
        body
    )
    .execute(&mut *c)
    .await?;
    sqlx::query!(
        "UPDATE portal.conversation SET last_at = now(), waiting = $3
         WHERE facility_id = $1 AND id = $2",
        facility_id,
        conversation_id,
        author_id.is_none()
    )
    .execute(c)
    .await?;
    Ok(())
}

/// Notes that one side has opened what the other wrote.
pub async fn mark_read(
    c: &mut PgConnection,
    facility_id: Uuid,
    conversations: &[Uuid],
    by_patient: bool,
) -> sqlx::Result<()> {
    sqlx::query!(
        "UPDATE portal.message SET read_at = now()
         WHERE facility_id = $1 AND conversation_id = ANY($2) AND read_at IS NULL
           AND (author_id IS NOT NULL) = $3",
        facility_id,
        conversations,
        by_patient
    )
    .execute(c)
    .await?;
    Ok(())
}
