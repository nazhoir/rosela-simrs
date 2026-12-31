// SPDX-License-Identifier: AGPL-3.0-or-later
//! The codes that doctors, polyclinics, drugs and tariffs of the facility
//! have at the BPJS services beside VClaim.

use super::{audit_for, validate};
use crate::dto::{ServiceCode, ServiceCodeInput, ServiceCodeQuery};
use crate::{App, AppError, AppResult, RequestMeta};
use rosela_auth::authz::Principal;
use rosela_db::repo::pcare as repo;
use rosela_domain::bpjs::BpjsService;
use rosela_domain::ids::FacilityId;
use rosela_domain::pcare::MappedKind;
use rosela_domain::permission::codes;
use uuid::Uuid;

const PAGE: i64 = 100;

/// Only the services that ask for codes of their own.
fn check(service: BpjsService) -> AppResult<()> {
    match service {
        BpjsService::Pcare | BpjsService::Pharmacy => Ok(()),
        BpjsService::Icare | BpjsService::PrimaryQueue | BpjsService::MedicalRecord => {
            Err(AppError::invalid("service", "bpjs.choice_invalid"))
        }
    }
}

pub async fn list(
    app: &App,
    p: &Principal,
    facility: Uuid,
    service: BpjsService,
    kind: MappedKind,
    query: &ServiceCodeQuery,
) -> AppResult<Vec<ServiceCode>> {
    p.require(FacilityId(facility), codes::BPJS_MANAGE)?;
    check(service)?;
    let q = validate::optional("q", query.q.as_deref(), 100)?.unwrap_or_default();
    let mut tx = app.facility_tx(facility).await?;
    let rows = repo::codes(&mut tx, facility, service.as_str(), kind.as_str(), &q, PAGE).await?;
    Ok(rows
        .into_iter()
        .map(|r| ServiceCode {
            id: r.id,
            name: r.name,
            code: r.code,
            code_name: r.code_name,
        })
        .collect())
}

pub async fn set(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    (service, kind, id): (BpjsService, MappedKind, Uuid),
    input: &ServiceCodeInput,
) -> AppResult<()> {
    p.require(FacilityId(facility), codes::BPJS_MANAGE)?;
    check(service)?;
    let code = validate::optional("code", input.code.as_deref(), 50)?;
    let name = validate::optional("name", input.name.as_deref(), 300)?;
    let mut tx = app.facility_tx(facility).await?;
    if !repo::can_have_code(&mut tx, facility, kind.as_str(), id).await? {
        return Err(AppError::NotFound("bpjs.code_target_not_found"));
    }
    repo::set_code(
        &mut tx,
        facility,
        service.as_str(),
        kind.as_str(),
        id,
        code.as_deref().map(|c| (c, name.as_deref())),
        p.user_id.0,
    )
    .await?;
    let mut r = audit_for(
        meta,
        p,
        facility,
        "integration.bpjs.code",
        kind.as_str(),
        id,
    );
    r.details = serde_json::json!({ "service": service.as_str(), "code": code });
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    tx.commit().await?;
    Ok(())
}
