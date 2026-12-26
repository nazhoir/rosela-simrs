// SPDX-License-Identifier: AGPL-3.0-or-later
pub mod aplicares;
pub mod audit_log;
pub mod auth;
pub mod billing;
pub mod bpjs;
pub mod claim;
pub mod clinical;
pub mod devices;
pub mod emergency;
pub mod events;
pub mod facilities;
pub mod fhir_api;
pub mod finance;
pub mod hr;
pub mod idempotency;
pub mod inpatient;
pub mod jkn;
pub mod lab;
pub mod nutrition;
pub mod outbox;
pub mod passkeys;
pub mod patients;
pub mod payments;
pub mod pharmacy;
pub mod portal;
pub mod queue;
pub mod radiology;
pub mod report;
pub mod rounds;
pub mod satusehat;
pub mod setup;
pub mod sso;
pub mod sso_provider;
pub mod statistics;
pub mod stock;
pub mod surgery;
pub mod telemetry;
pub mod terminology;
pub mod tickets;
pub mod users;
pub mod visits;

mod validate;

use crate::{App, AppError, AppResult, RequestMeta};
use rosela_audit::AuditRecord;
use uuid::Uuid;

/// Starts an audit record filled with request facts.
pub(crate) fn audit(
    meta: &RequestMeta,
    actor: Option<Uuid>,
    facility: Option<Uuid>,
    action: &str,
    resource_type: &str,
) -> AuditRecord {
    let mut r = AuditRecord::now(action, resource_type);
    r.actor_user_id = actor;
    r.facility_id = facility;
    r.ip = meta.ip.clone();
    r.request_id = meta.request_id.clone();
    r
}

/// Writes a single audit event in its own transaction (for events that
/// have no other database change, such as a failed login).
pub(crate) async fn audit_alone(app: &App, record: AuditRecord) -> AppResult<()> {
    let mut tx = app.db.begin().await.map_err(AppError::from)?;
    rosela_db::repo::audit::append(&mut tx, &record).await?;
    tx.commit().await?;
    Ok(())
}
