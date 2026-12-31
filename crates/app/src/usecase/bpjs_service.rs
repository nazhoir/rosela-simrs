// SPDX-License-Identifier: AGPL-3.0-or-later
//! The BPJS gateways beside VClaim, the online queue and Aplicares: their
//! connections, and the care history of a participant (i-Care).

use super::{audit_for, bpjs, secrets, validate};
use crate::dto::{BpjsServiceInput, BpjsServiceSettings, CareHistoryLink};
use crate::{App, AppError, AppResult, RequestMeta};
use rosela_auth::authz::Principal;
use rosela_db::repo::bpjs::{self as repo, ServiceRow};
use rosela_domain::bpjs::BpjsService;
use rosela_domain::ids::FacilityId;
use rosela_domain::permission::codes;
use rosela_integrations::bpjs::{self as client, BpjsConfig, Client, Service};
use serde_json::json;
use uuid::Uuid;

/// Where a stored secret of a gateway belongs; one cannot be put in the
/// place of another.
fn aad(facility: Uuid, service: BpjsService, what: &str) -> Vec<u8> {
    secrets::bpjs_aad(facility, &format!("{}.{what}", service.as_str()))
}

fn dto(service: BpjsService, s: Option<&ServiceRow>) -> BpjsServiceSettings {
    BpjsServiceSettings {
        service,
        configured: s.is_some(),
        enabled: s.is_some_and(|s| s.enabled),
        base_url: s.map(|s| s.base_url.clone()).unwrap_or_default(),
        cons_id: s.and_then(|s| s.cons_id.clone()),
        has_secret: s.is_some_and(|s| s.secret.is_some()),
        has_user_key: s.is_some(),
        username: s.and_then(|s| s.username.clone()),
        has_password: s.is_some_and(|s| s.password.is_some()),
        ppk_code: s.and_then(|s| s.ppk_code.clone()),
        updated_at: s.map(|s| s.updated_at),
    }
}

pub async fn list(app: &App, p: &Principal, facility: Uuid) -> AppResult<Vec<BpjsServiceSettings>> {
    p.require(FacilityId(facility), codes::BPJS_MANAGE)?;
    let mut tx = app.facility_tx(facility).await?;
    let rows = repo::services(&mut tx, facility).await?;
    Ok(BpjsService::ALL
        .iter()
        .map(|s| dto(*s, rows.iter().find(|r| r.service == s.as_str())))
        .collect())
}

pub async fn save(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    service: BpjsService,
    input: &BpjsServiceInput,
) -> AppResult<Vec<BpjsServiceSettings>> {
    p.require(FacilityId(facility), codes::BPJS_MANAGE)?;
    let base_url = validate::required("base_url", &input.base_url, 300)?;
    client::check_url(&base_url).map_err(|_| AppError::invalid("base_url", "bpjs.url_invalid"))?;
    let cons_id = validate::optional("cons_id", input.cons_id.as_deref(), 100)?;
    let username = validate::optional("username", input.username.as_deref(), 100)?;
    let ppk_code = validate::optional("ppk_code", input.ppk_code.as_deref(), 20)?;
    let mut tx = app.facility_tx(facility).await?;
    let old = repo::services(&mut tx, facility)
        .await?
        .into_iter()
        .find(|s| s.service == service.as_str());
    let seal = |field: &'static str, value: Option<&str>, stored: Option<Vec<u8>>| {
        Ok::<_, AppError>(match validate::optional(field, value, secrets::MAX_LEN)? {
            Some(v) => Some(
                app.cipher
                    .encrypt(v.as_bytes(), &aad(facility, service, field)),
            ),
            None => stored,
        })
    };
    let secret = seal(
        "secret",
        input.secret.as_deref(),
        old.as_ref().and_then(|o| o.secret.clone()),
    )?;
    let password = seal(
        "password",
        input.password.as_deref(),
        old.as_ref().and_then(|o| o.password.clone()),
    )?;
    let user_key = seal(
        "user_key",
        input.user_key.as_deref(),
        old.as_ref().map(|o| o.user_key.clone()),
    )?
    .ok_or(AppError::invalid("user_key", "common.required"))?;
    if cons_id.is_some() && secret.is_none() {
        return Err(AppError::invalid("secret", "common.required"));
    }
    if service == BpjsService::Pcare && (username.is_none() || password.is_none()) {
        let missing = if username.is_none() {
            "username"
        } else {
            "password"
        };
        return Err(AppError::invalid(missing, "common.required"));
    }
    let row = ServiceRow {
        facility_id: facility,
        service: service.as_str().into(),
        enabled: input.enabled,
        base_url,
        // Without a consumer id of its own, the secret is VClaim's too.
        secret: secret.filter(|_| cons_id.is_some()),
        cons_id,
        user_key,
        username,
        password,
        ppk_code,
        updated_at: time::OffsetDateTime::now_utc(),
    };
    repo::save_service(&mut tx, &row, p.user_id.0).await?;
    let mut r = audit_for(
        meta,
        p,
        facility,
        "integration.bpjs.service",
        "facility",
        facility,
    );
    r.details = json!({
        "service": service.as_str(),
        "enabled": input.enabled,
        "secret_changed": secrets::given(input.secret.as_deref()),
        "user_key_changed": secrets::given(input.user_key.as_deref()),
        "password_changed": secrets::given(input.password.as_deref()),
    });
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    tx.commit().await?;
    list(app, p, facility).await
}

/// A client of a gateway and the facility's code there.
pub(crate) async fn connect(
    app: &App,
    facility: Uuid,
    service: BpjsService,
) -> AppResult<(Client, String)> {
    let mut tx = app.facility_tx(facility).await?;
    let s = repo::services(&mut tx, facility)
        .await?
        .into_iter()
        .find(|s| s.service == service.as_str() && s.enabled)
        .ok_or(AppError::Conflict("bpjs.service_not_configured"))?;
    let base = repo::get_setting(&mut tx, facility).await?;
    drop(tx);
    let open = |what: &str, sealed: &[u8]| {
        secrets::open_bpjs(
            app,
            facility,
            &format!("{}.{what}", service.as_str()),
            sealed,
        )
    };
    let (cons_id, secret) = match (&s.cons_id, &s.secret, &base) {
        (Some(id), Some(sealed), _) => (id.clone(), open("secret", sealed)?),
        (_, _, Some(b)) => (
            b.cons_id.clone(),
            secrets::open_bpjs(app, facility, "secret", &b.secret)?,
        ),
        _ => return Err(AppError::Conflict("bpjs.not_configured")),
    };
    let ppk = s
        .ppk_code
        .clone()
        .or_else(|| base.map(|b| b.ppk_code))
        .unwrap_or_default();
    let config = BpjsConfig {
        base_url: s.base_url.clone(),
        cons_id,
        secret,
        user_key: open("user_key", &s.user_key)?,
    };
    let kind = match service {
        BpjsService::Icare => Service::Icare,
        BpjsService::Pcare => Service::Pcare,
        BpjsService::PrimaryQueue => Service::Antrean,
        BpjsService::Pharmacy => Service::Pharmacy,
        BpjsService::MedicalRecord => Service::MedicalRecord,
    };
    let mut c = Client::new(kind, &config)
        .map_err(|_| AppError::Conflict("bpjs.service_not_configured"))?;
    if let (Some(user), Some(sealed)) = (&s.username, &s.password) {
        c = c.signed_in(user, &open("password", sealed)?);
    }
    Ok((c, ppk))
}

/// The address of the participant's care history, which opens at BPJS. The
/// doctor who asks must be a DPJP there and may only ask for a visit.
pub async fn care_history(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    visit_id: Uuid,
) -> AppResult<CareHistoryLink> {
    p.require(FacilityId(facility), codes::EMR_READ)?;
    let sep = {
        let mut tx = app.facility_tx(facility).await?;
        repo::active_sep(&mut tx, facility, visit_id)
            .await?
            .ok_or(AppError::NotFound("bpjs.sep_not_found"))?
    };
    let doctor: i64 = sep
        .dpjp_code
        .parse()
        .map_err(|_| AppError::Conflict("bpjs.doctor_unmapped"))?;
    let (c, _) = connect(app, facility, BpjsService::Icare).await?;
    let answer = c
        .post(
            "api/rs/validate",
            &json!({ "param": sep.card_number, "kodedokter": doctor }),
        )
        .await
        .map_err(bpjs::upstream)?;
    let url = bpjs::text(&answer["url"])
        .filter(|u| client::check_url(u).is_ok())
        .ok_or(AppError::Conflict("bpjs.answer_invalid"))?;
    let mut tx = app.facility_tx(facility).await?;
    let r = audit_for(
        meta,
        p,
        facility,
        "bpjs.care_history.open",
        "visit",
        visit_id,
    );
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    tx.commit().await?;
    Ok(CareHistoryLink { url })
}
