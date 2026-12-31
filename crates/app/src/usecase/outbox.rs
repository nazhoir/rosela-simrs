// SPDX-License-Identifier: AGPL-3.0-or-later
//! The transactional outbox, as the worker sees it. Use cases enqueue with
//! `enqueue` inside their own transaction; the worker claims due messages,
//! hands each to the handler for its kind and settles the result here.

use crate::{App, AppError, AppResult};
use rosela_db::PgConnection;
use rosela_db::repo::outbox;
use std::time::Duration;
use time::OffsetDateTime;
use uuid::Uuid;

pub use rosela_db::repo::outbox::{OutboxCount, OutboxRow};

/// How a send ended, for the worker: finished, or try again later.
#[derive(Debug)]
pub enum Outcome {
    Done,
    Retry(String),
}

/// Attempts before a message is given up (status `dead`).
pub const MAX_ATTEMPTS: i32 = 12;
/// How long a worker may hold a message while sending it: longer than any
/// handler takes when every call it makes times out.
const HOLD_SECS: f64 = 300.0;

/// Adds a message in the caller's transaction. It is sent only if that
/// transaction commits.
pub async fn enqueue(
    c: &mut PgConnection,
    facility_id: Option<Uuid>,
    kind: &str,
    payload: &serde_json::Value,
) -> AppResult<Uuid> {
    Ok(outbox::enqueue(c, facility_id, kind, payload).await?)
}

/// Delay before attempt `attempts + 1`: 30 s, 1 min, 2 min, ... up to 6 h.
pub fn backoff(attempts: i32) -> Duration {
    let exp = attempts.clamp(1, 20) as u32 - 1;
    Duration::from_secs((30u64 << exp.min(10)).min(6 * 3600))
}

/// Takes the next due message of these kinds.
pub async fn claim(app: &App, kinds: &[String]) -> AppResult<Option<OutboxRow>> {
    let mut tx = app.system_tx().await?;
    let row = outbox::claim(&mut tx, kinds, HOLD_SECS).await?;
    tx.commit().await?;
    Ok(row)
}

/// Records what happened to a claimed message.
pub async fn settle(app: &App, row: &OutboxRow, result: Result<(), String>) -> AppResult<()> {
    let mut tx = app.system_tx().await?;
    match result {
        Ok(()) => outbox::mark_sent(&mut tx, row.id).await?,
        Err(error) => {
            let retry_at = (row.attempts < MAX_ATTEMPTS)
                .then(|| OffsetDateTime::now_utc() + backoff(row.attempts));
            if retry_at.is_none() {
                tracing::warn!(id = %row.id, kind = %row.kind, %error, "outbox message given up");
            }
            outbox::mark_failed(&mut tx, row.id, &error, retry_at).await?;
        }
    }
    tx.commit().await?;
    Ok(())
}

/// Wakes the worker when a message is committed (PostgreSQL LISTEN).
pub struct Waker(rosela_db::sqlx::postgres::PgListener);

impl Waker {
    pub async fn connect(app: &App) -> AppResult<Self> {
        let mut listener = rosela_db::sqlx::postgres::PgListener::connect_with(&app.db).await?;
        listener.listen(outbox::CHANNEL).await?;
        Ok(Self(listener))
    }

    /// Returns after a notification or after `timeout`, whichever is first.
    pub async fn wait(&mut self, timeout: Duration) -> AppResult<()> {
        match tokio::time::timeout(timeout, self.0.recv()).await {
            Ok(Ok(_)) | Err(_) => Ok(()),
            Ok(Err(e)) => Err(AppError::from(e)),
        }
    }
}

/// Messages per kind and status (`roselactl outbox`).
pub async fn counts(app: &App) -> AppResult<Vec<OutboxCount>> {
    let mut tx = app.system_tx().await?;
    Ok(outbox::counts(&mut tx).await?)
}

/// Requeues every message that was given up (`roselactl outbox --retry-dead`).
pub async fn retry_dead(app: &App) -> AppResult<u64> {
    let mut tx = app.system_tx().await?;
    let n = outbox::retry_dead(&mut tx).await?;
    tx.commit().await?;
    Ok(n)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backoff_doubles_and_is_capped() {
        assert_eq!(backoff(1), Duration::from_secs(30));
        assert_eq!(backoff(2), Duration::from_secs(60));
        assert_eq!(backoff(5), Duration::from_secs(480));
        assert_eq!(backoff(11), Duration::from_secs(6 * 3600));
        assert_eq!(backoff(40), Duration::from_secs(6 * 3600));
    }
}
