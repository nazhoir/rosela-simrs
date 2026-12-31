// SPDX-License-Identifier: AGPL-3.0-or-later
//! Phrases and templates that a facility keeps for its clinical forms.

use sqlx::PgConnection;
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct PhraseRow {
    pub id: Uuid,
    pub facility_id: Uuid,
    pub list: String,
    pub parent_id: Option<Uuid>,
    pub title: String,
    pub body: Option<String>,
    pub is_active: bool,
}

pub async fn list(
    c: &mut PgConnection,
    facility_id: Uuid,
    list: &str,
    only_active: bool,
) -> sqlx::Result<Vec<PhraseRow>> {
    sqlx::query_as!(
        PhraseRow,
        "SELECT id, facility_id, list, parent_id, title, body, is_active FROM emr.phrase
         WHERE facility_id = $1 AND list = $2 AND (is_active OR NOT $3)
         ORDER BY lower(title), id",
        facility_id,
        list,
        only_active
    )
    .fetch_all(c)
    .await
}

pub async fn get(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Uuid,
) -> sqlx::Result<Option<PhraseRow>> {
    sqlx::query_as!(
        PhraseRow,
        "SELECT id, facility_id, list, parent_id, title, body, is_active FROM emr.phrase
         WHERE facility_id = $1 AND id = $2",
        facility_id,
        id
    )
    .fetch_optional(c)
    .await
}

pub async fn insert(c: &mut PgConnection, p: &PhraseRow) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO emr.phrase (id, facility_id, list, parent_id, title, body, is_active)
         VALUES ($1, $2, $3, $4, $5, $6, $7)",
        p.id,
        p.facility_id,
        p.list,
        p.parent_id,
        p.title,
        p.body,
        p.is_active
    )
    .execute(c)
    .await?;
    Ok(())
}

pub async fn update(c: &mut PgConnection, p: &PhraseRow) -> sqlx::Result<()> {
    sqlx::query!(
        "UPDATE emr.phrase SET title = $3, body = $4, is_active = $5
         WHERE facility_id = $1 AND id = $2",
        p.facility_id,
        p.id,
        p.title,
        p.body,
        p.is_active
    )
    .execute(c)
    .await?;
    Ok(())
}
