// SPDX-License-Identifier: AGPL-3.0-or-later
use crate::dto::AuditEvent;
use crate::{App, AppError, AppResult};
use rosela_audit::{ChainCheck, GENESIS_HASH};
use rosela_auth::authz::Principal;
use rosela_db::repo::audit;
use rosela_domain::ids::FacilityId;
use rosela_domain::permission::codes;
use uuid::Uuid;

pub async fn list(
    app: &App,
    p: &Principal,
    facility: Uuid,
    before: Option<i64>,
    limit: Option<i64>,
) -> AppResult<Vec<AuditEvent>> {
    p.require(FacilityId(facility), codes::AUDIT_READ)?;
    let mut conn = app.facility_tx(facility).await?;
    Ok(audit::list_for_facility(
        &mut conn,
        facility,
        before,
        limit.unwrap_or(50).clamp(1, 200),
    )
    .await?
    .into_iter()
    .map(|e| AuditEvent {
        seq: e.seq,
        id: e.id,
        occurred_at: e.occurred_at,
        actor_user_id: e.actor_user_id,
        actor_username: e.actor_username,
        action: e.action,
        resource_type: e.resource_type,
        resource_id: e.resource_id,
        outcome: e.outcome,
        ip: e.ip,
        request_id: e.request_id,
        reason: e.reason,
        details: e.details,
    })
    .collect())
}

/// Creates next month's audit partition ahead of time (worker, hourly).
pub async fn prepare_partitions(app: &App) -> AppResult<()> {
    let mut conn = app.db.acquire().await.map_err(AppError::from)?;
    audit::prepare_next_partition(&mut conn).await?;
    Ok(())
}

/// Walks the whole chain in pages and reports the first broken link.
pub async fn verify_chain(app: &App) -> AppResult<ChainCheck> {
    // Runs from roselactl on the server; it must see every facility's events.
    let mut conn = app.system_tx().await?;
    Ok(check_chain(&mut conn).await?)
}

/// The chain check on a connection that sees every event (system scope or
/// the schema owner).
pub async fn check_chain(
    conn: &mut rosela_db::PgConnection,
) -> rosela_db::sqlx::Result<ChainCheck> {
    let mut after = 0;
    let mut prev = GENESIS_HASH.to_vec();
    let mut total = 0;
    loop {
        let rows = audit::list_chain(conn, after, 1_000).await?;
        if rows.is_empty() {
            return Ok(ChainCheck::Intact { events: total });
        }
        for row in &rows {
            let record = row.to_record();
            if row.prev_hash != prev || record.chain_hash(&row.prev_hash).as_slice() != row.hash {
                return Ok(ChainCheck::Broken { at_seq: row.seq });
            }
            prev = row.hash.clone();
            total += 1;
            after = row.seq;
        }
    }
}
