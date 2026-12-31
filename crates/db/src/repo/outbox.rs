// SPDX-License-Identifier: AGPL-3.0-or-later
//! Transactional outbox: enqueue inside a use case's transaction, claim
//! and settle from the worker.

use sqlx::PgConnection;
use time::OffsetDateTime;
use uuid::Uuid;

/// Channel the worker listens on; an insert notifies it on commit.
pub const CHANNEL: &str = "rosela_outbox";

#[derive(Debug, Clone)]
pub struct OutboxRow {
    pub id: Uuid,
    pub facility_id: Option<Uuid>,
    pub kind: String,
    pub payload: serde_json::Value,
    pub attempts: i32,
}

/// Adds a message. The worker is woken when the transaction commits.
pub async fn enqueue(
    c: &mut PgConnection,
    facility_id: Option<Uuid>,
    kind: &str,
    payload: &serde_json::Value,
) -> sqlx::Result<Uuid> {
    let id = Uuid::now_v7();
    sqlx::query!(
        "INSERT INTO integration.outbox (id, facility_id, kind, payload) VALUES ($1, $2, $3, $4)",
        id,
        facility_id,
        kind,
        payload
    )
    .execute(&mut *c)
    .await?;
    sqlx::query!("SELECT pg_notify('rosela_outbox', $1)", kind)
        .fetch_one(c)
        .await?;
    Ok(id)
}

/// Takes the due message of the given kinds that has waited longest, the
/// first written when several became due together, and holds it for
/// `hold_secs`. A message held by a worker that crashed becomes due again
/// when the hold runs out. Several workers never take the same message.
pub async fn claim(
    c: &mut PgConnection,
    kinds: &[String],
    hold_secs: f64,
) -> sqlx::Result<Option<OutboxRow>> {
    sqlx::query_as!(
        OutboxRow,
        "UPDATE integration.outbox o
         SET locked_until = now() + make_interval(secs => $2), attempts = o.attempts + 1
         WHERE o.id = (
             SELECT id FROM integration.outbox
             WHERE status = 'pending' AND next_attempt_at <= now()
               AND (locked_until IS NULL OR locked_until < now())
               AND kind = ANY($1)
             ORDER BY next_attempt_at, id
             LIMIT 1
             FOR UPDATE SKIP LOCKED)
         RETURNING o.id, o.facility_id, o.kind, o.payload, o.attempts",
        kinds,
        hold_secs
    )
    .fetch_optional(c)
    .await
}

pub async fn mark_sent(c: &mut PgConnection, id: Uuid) -> sqlx::Result<()> {
    sqlx::query!(
        "UPDATE integration.outbox
         SET status = 'sent', sent_at = now(), locked_until = NULL, last_error = NULL
         WHERE id = $1",
        id
    )
    .execute(c)
    .await?;
    Ok(())
}

/// Records a failed attempt: retry at `retry_at`, or give up (`None`).
pub async fn mark_failed(
    c: &mut PgConnection,
    id: Uuid,
    error: &str,
    retry_at: Option<OffsetDateTime>,
) -> sqlx::Result<()> {
    sqlx::query!(
        "UPDATE integration.outbox
         SET status = CASE WHEN $3::timestamptz IS NULL THEN 'dead' ELSE 'pending' END,
             next_attempt_at = coalesce($3, next_attempt_at),
             locked_until = NULL,
             last_error = left($2, 2000)
         WHERE id = $1",
        id,
        error,
        retry_at
    )
    .execute(c)
    .await?;
    Ok(())
}

#[derive(Debug, Clone)]
pub struct OutboxCount {
    pub kind: String,
    pub status: String,
    pub count: i64,
}

/// Messages per kind and status, for `roselactl outbox`.
pub async fn counts(c: &mut PgConnection) -> sqlx::Result<Vec<OutboxCount>> {
    sqlx::query_as!(
        OutboxCount,
        r#"SELECT kind, status, count(*) AS "count!" FROM integration.outbox
           GROUP BY kind, status ORDER BY kind, status"#
    )
    .fetch_all(c)
    .await
}

/// Puts every message that gave up back in the queue.
pub async fn retry_dead(c: &mut PgConnection) -> sqlx::Result<u64> {
    Ok(sqlx::query!(
        "UPDATE integration.outbox
         SET status = 'pending', attempts = 0, next_attempt_at = now(), last_error = NULL
         WHERE status = 'dead'"
    )
    .execute(c)
    .await?
    .rows_affected())
}
