// SPDX-License-Identifier: AGPL-3.0-or-later
pub mod aplicares;
pub mod asset;
pub mod audit_log;
pub mod auth;
pub mod bank_transfer;
pub mod billing;
pub mod blood;
pub mod bpjs;
pub mod bpjs_letter;
pub mod bpjs_lookup;
pub mod bpjs_record;
pub mod bpjs_service;
pub mod cashbook;
pub mod cashier;
pub mod checkup;
pub mod claim;
pub mod clinical;
pub mod clock;
pub mod consultation;
pub mod devices;
pub mod drug_claim;
pub mod emergency;
pub mod envlab;
pub mod events;
pub mod facilities;
pub mod fee;
pub mod fhir_api;
pub mod filing;
pub mod finance;
pub mod followup;
pub mod forms;
pub mod hr;
pub mod idempotency;
pub mod inhealth;
pub mod inpatient;
pub mod jkn;
pub mod kemkes;
pub mod lab;
pub mod lab_study;
pub mod library;
pub mod life_event;
pub mod medication;
pub mod nutrition;
pub mod office;
pub mod outbox;
pub mod passkeys;
pub mod patients;
pub mod payable;
pub mod payments;
pub mod pcare;
pub mod pcare_activity;
pub mod personnel;
pub mod pharmacy;
pub mod phrases;
pub mod pivot;
pub mod planning;
pub mod portal;
pub mod portal_message;
pub mod project;
pub mod quality;
pub mod queue;
pub mod radiology;
pub mod report;
pub mod rounds;
pub mod sale;
pub mod satusehat;
pub mod service_code;
pub mod setup;
pub mod shop;
pub mod sso;
pub mod sso_provider;
pub mod statistics;
pub mod stock;
pub mod store_work;
pub mod supply;
pub mod surgery;
pub mod system_update;
pub mod telemetry;
pub mod terminology;
pub mod tickets;
pub mod users;
pub mod visits;

mod lookup;
mod secrets;
mod validate;

use crate::{App, AppError, AppResult, RequestMeta};
use rosela_audit::AuditRecord;
use rosela_auth::authz::Principal;
use std::collections::HashMap;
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

/// An audit record of what a signed-in user did to one thing in a facility.
pub(crate) fn audit_for(
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    action: &str,
    resource_type: &str,
    resource_id: Uuid,
) -> AuditRecord {
    let mut r = audit(
        meta,
        Some(p.user_id.0),
        Some(facility),
        action,
        resource_type,
    );
    r.resource_id = Some(resource_id.to_string());
    r
}

/// Groups rows by the record they belong to, keeping their order.
pub(crate) fn group_by_id<T>(
    rows: impl IntoIterator<Item = T>,
    id: impl Fn(&T) -> Uuid,
) -> HashMap<Uuid, Vec<T>> {
    let mut out: HashMap<Uuid, Vec<T>> = HashMap::new();
    for row in rows {
        out.entry(id(&row)).or_default().push(row);
    }
    out
}

/// Writes a single audit event in its own transaction (for events that
/// have no other database change, such as a failed login).
pub(crate) async fn audit_alone(app: &App, record: AuditRecord) -> AppResult<()> {
    let mut tx = app.db.begin().await.map_err(AppError::from)?;
    rosela_db::repo::audit::append(&mut tx, &record).await?;
    tx.commit().await?;
    Ok(())
}
