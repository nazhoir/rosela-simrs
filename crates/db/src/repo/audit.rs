// SPDX-License-Identifier: AGPL-3.0-or-later
//! Append-only audit log with a hash chain.

use rosela_audit::{AuditRecord, GENESIS_HASH, Outcome};
use sqlx::PgConnection;
use time::OffsetDateTime;
use uuid::Uuid;

/// Appends one event. Call inside the use case's transaction so the event is
/// committed together with the change it describes.
pub async fn append(c: &mut PgConnection, record: &AuditRecord) -> sqlx::Result<()> {
    // Serialise writers so every row links to the one before it.
    sqlx::query!("SELECT pg_advisory_xact_lock(hashtext('audit.event'))")
        .execute(&mut *c)
        .await?;
    sqlx::query!("SELECT audit.ensure_partition($1)", record.occurred_at)
        .execute(&mut *c)
        .await?;
    // audit.last_hash() reads past row level security, so the chain never
    // depends on which facility the transaction may see.
    let prev: Vec<u8> = sqlx::query_scalar!("SELECT audit.last_hash()")
        .fetch_one(&mut *c)
        .await?
        .unwrap_or_else(|| GENESIS_HASH.to_vec());
    let hash = record.chain_hash(&prev);
    // No RETURNING: it would require the new row to pass the SELECT policy,
    // and sign-in events belong to no facility.
    sqlx::query!(
        "INSERT INTO audit.event
            (id, occurred_at, actor_user_id, facility_id, action, resource_type, resource_id,
             outcome, ip, request_id, reason, details, prev_hash, hash)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14)",
        record.id,
        record.occurred_at,
        record.actor_user_id,
        record.facility_id,
        record.action,
        record.resource_type,
        record.resource_id,
        record.outcome.as_str(),
        record.ip,
        record.request_id,
        record.reason,
        record.details,
        prev,
        hash.as_slice()
    )
    .execute(c)
    .await?;
    Ok(())
}

/// Creates next month's partition ahead of time (the worker calls this), so
/// the first insert of a month does not have to.
pub async fn prepare_next_partition(c: &mut PgConnection) -> sqlx::Result<()> {
    sqlx::query!("SELECT audit.ensure_partition(now() + interval '1 month')")
        .execute(c)
        .await?;
    Ok(())
}

#[derive(Debug, Clone)]
pub struct EventRow {
    pub seq: i64,
    pub id: Uuid,
    pub occurred_at: OffsetDateTime,
    pub actor_user_id: Option<Uuid>,
    pub actor_username: Option<String>,
    pub facility_id: Option<Uuid>,
    pub action: String,
    pub resource_type: String,
    pub resource_id: Option<String>,
    pub outcome: String,
    pub ip: Option<String>,
    pub request_id: Option<String>,
    pub reason: Option<String>,
    pub details: serde_json::Value,
    pub prev_hash: Vec<u8>,
    pub hash: Vec<u8>,
}

impl EventRow {
    pub fn to_record(&self) -> AuditRecord {
        AuditRecord {
            id: self.id,
            occurred_at: self.occurred_at,
            actor_user_id: self.actor_user_id,
            facility_id: self.facility_id,
            action: self.action.clone(),
            resource_type: self.resource_type.clone(),
            resource_id: self.resource_id.clone(),
            outcome: Outcome::parse(&self.outcome).unwrap_or(Outcome::Failure),
            ip: self.ip.clone(),
            request_id: self.request_id.clone(),
            reason: self.reason.clone(),
            details: self.details.clone(),
        }
    }
}

/// Latest events of one facility, newest first, before `before_seq`.
pub async fn list_for_facility(
    c: &mut PgConnection,
    facility_id: Uuid,
    before_seq: Option<i64>,
    limit: i64,
) -> sqlx::Result<Vec<EventRow>> {
    sqlx::query_as!(
        EventRow,
        r#"SELECT e.seq, e.id, e.occurred_at, e.actor_user_id, u.username AS "actor_username?",
                  e.facility_id, e.action, e.resource_type, e.resource_id, e.outcome, e.ip,
                  e.request_id, e.reason, e.details, e.prev_hash, e.hash
           FROM audit.event e
           LEFT JOIN iam.user_account u ON u.id = e.actor_user_id
           WHERE e.facility_id = $1 AND ($2::bigint IS NULL OR e.seq < $2)
           ORDER BY e.seq DESC
           LIMIT $3"#,
        facility_id,
        before_seq,
        limit
    )
    .fetch_all(c)
    .await
}

/// Events in chain order, for verification in pages of `limit`.
pub async fn list_chain(
    c: &mut PgConnection,
    after_seq: i64,
    limit: i64,
) -> sqlx::Result<Vec<EventRow>> {
    sqlx::query_as!(
        EventRow,
        r#"SELECT e.seq, e.id, e.occurred_at, e.actor_user_id, NULL::text AS "actor_username?",
                  e.facility_id, e.action, e.resource_type, e.resource_id, e.outcome, e.ip,
                  e.request_id, e.reason, e.details, e.prev_hash, e.hash
           FROM audit.event e
           WHERE e.seq > $1
           ORDER BY e.seq
           LIMIT $2"#,
        after_seq,
        limit
    )
    .fetch_all(c)
    .await
}
