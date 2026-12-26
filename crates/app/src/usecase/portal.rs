// SPDX-License-Identifier: AGPL-3.0-or-later
//! The patient portal.
//!
//! Registration staff invite a patient, which gives a one-time activation
//! code valid for seven days, handed over in person. The patient sets a
//! password with their medical record number, birth date and the code,
//! then signs in with the record number and password. Sign-ins and
//! activations are rate limited per address and per account, and an
//! account is locked after repeated failures like a staff account. A
//! browser that signed in to an account before is exempt from what other
//! people do to that account (see [`known_device`]). Sessions are kept in
//! the database as token digests and end after 30 idle minutes or 8 hours.
//!
//! A patient reads only their own record: visits with diagnoses, validated
//! laboratory results, radiology reports and invoices.

use super::{audit, audit_alone};
use crate::dto::{
    PortalAccess, PortalActivateInput, PortalFacility, PortalInvite, PortalInvoice, PortalLabItem,
    PortalLabOrder, PortalLoginInput, PortalProfile, PortalRadiologyReport, PortalSessionInfo,
    PortalVisit,
};
use crate::{App, AppError, AppResult, RequestMeta};
use rosela_audit::Outcome;
use rosela_auth::authz::Principal;
use rosela_auth::token;
use rosela_db::repo::patient;
use rosela_db::repo::portal::{self as repo, AccountRow};
use rosela_domain::billing::InvoiceStatus;
use rosela_domain::ids::FacilityId;
use rosela_domain::permission::codes;
use rosela_domain::portal::{PortalStatus, normalize_code};
use rosela_domain::visit::{Payer, VisitStatus};
use serde_json::json;
use time::{Duration, OffsetDateTime};
use uuid::Uuid;

const ATTEMPTS_PER_IP: u64 = 30;
/// Attempts on one account from all addresses together, per hour.
const ATTEMPTS_PER_ACCOUNT: u64 = 50;
const ACCOUNT_WINDOW_SECS: i64 = 60 * 60;
const WINDOW_SECS: i64 = 15 * 60;
/// How long a browser stays known to an account after it signed in; each
/// sign-in starts the time anew.
const KNOWN_DEVICE_SECS: u64 = 90 * 86_400;
const CODE_DAYS: i64 = 7;
const IDLE_MINUTES: i32 = 30;
const SESSION_HOURS: i64 = 8;

/// A signed-in patient.
#[derive(Debug, Clone)]
pub struct PortalSession {
    pub facility_id: Uuid,
    pub patient_id: Uuid,
    pub csrf_token: String,
}

fn access_dto(a: Option<AccountRow>) -> PortalAccess {
    match a {
        Some(a) => PortalAccess {
            status: PortalStatus::parse(&a.status),
            invited_at: Some(a.invited_at),
            code_expires_at: a.activation_expires_at,
            activated_at: a.activated_at,
            last_login_at: a.last_login_at,
        },
        None => PortalAccess {
            status: None,
            invited_at: None,
            code_expires_at: None,
            activated_at: None,
            last_login_at: None,
        },
    }
}

pub async fn access(
    app: &App,
    p: &Principal,
    facility: Uuid,
    patient_id: Uuid,
) -> AppResult<PortalAccess> {
    p.require(FacilityId(facility), codes::PORTAL_MANAGE)?;
    let mut tx = app.facility_tx(facility).await?;
    Ok(access_dto(
        repo::account(&mut tx, facility, patient_id).await?,
    ))
}

/// Invites a patient, or invites them again when they forgot their
/// password: a new code, and any password and session is dropped.
pub async fn invite(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    patient_id: Uuid,
) -> AppResult<PortalInvite> {
    p.require(FacilityId(facility), codes::PORTAL_MANAGE)?;
    let mut tx = app.facility_tx(facility).await?;
    let pat = patient::get(&mut tx, facility, patient_id)
        .await?
        .ok_or(AppError::NotFound("patient.not_found"))?;
    let code = token::recovery_code();
    let expires_at = OffsetDateTime::now_utc() + Duration::days(CODE_DAYS);
    repo::invite(
        &mut tx,
        facility,
        patient_id,
        &token::digest(&normalize_code(&code)),
        expires_at,
        p.user_id.0,
    )
    .await?;
    let mut r = audit(
        meta,
        Some(p.user_id.0),
        Some(facility),
        "portal.access.invite",
        "patient",
    );
    r.resource_id = Some(patient_id.to_string());
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    tx.commit().await?;
    Ok(PortalInvite {
        code,
        expires_at,
        mrn: pat.mrn,
    })
}

pub async fn revoke(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    patient_id: Uuid,
) -> AppResult<PortalAccess> {
    p.require(FacilityId(facility), codes::PORTAL_MANAGE)?;
    let mut tx = app.facility_tx(facility).await?;
    if !repo::revoke(&mut tx, facility, patient_id, p.user_id.0).await? {
        return Err(AppError::Conflict("portal.not_invited"));
    }
    let mut r = audit(
        meta,
        Some(p.user_id.0),
        Some(facility),
        "portal.access.revoke",
        "patient",
    );
    r.resource_id = Some(patient_id.to_string());
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    tx.commit().await?;
    let mut tx = app.facility_tx(facility).await?;
    Ok(access_dto(
        repo::account(&mut tx, facility, patient_id).await?,
    ))
}

pub async fn facilities(app: &App) -> AppResult<Vec<PortalFacility>> {
    let mut tx = app.system_tx().await?;
    Ok(repo::facilities(&mut tx)
        .await?
        .into_iter()
        .map(|(id, name)| PortalFacility { id, name })
        .collect())
}

/// The key under which a browser is known to an account. The browser's
/// value is a random secret in an HttpOnly cookie; only its digest is kept.
fn device_key(facility: Uuid, mrn: &str, device: &str) -> String {
    format!("portal:{facility}:{mrn}:device:{}", token::digest(device))
}

/// The key of a browser that signed in to this account before, if this
/// request comes from one.
///
/// Record numbers are given out in order, so anyone can try sign-ins
/// against a patient's account. Every limit that such tries count towards
/// (the address, the account, the lock) would otherwise also turn the
/// patient away. A browser that signed in before is held only to its own
/// lock, which nobody else can reach without its secret.
async fn known_device(
    app: &App,
    facility: Uuid,
    mrn: &str,
    device: Option<&str>,
) -> AppResult<Option<String>> {
    let Some(device) = device.filter(|d| super::auth::valid_device_id(d)) else {
        return Ok(None);
    };
    let key = device_key(facility, mrn, device);
    Ok(app.limiter.remembers(&key).await?.then_some(key))
}

/// The lock of an account: for a known browser its own, otherwise one per
/// address, so that guessing from elsewhere does not lock the patient out.
fn lock_key(meta: &RequestMeta, facility: Uuid, mrn: &str, known: Option<&str>) -> String {
    match known {
        Some(device) => device.to_owned(),
        None => format!(
            "portal:{facility}:{mrn}:ip:{}",
            meta.ip.as_deref().unwrap_or("unknown")
        ),
    }
}

/// Checks the limits before an attempt. A known browser skips the limits
/// per address and per account, which everyone shares; the cap per account
/// still bounds guessing from all other browsers together.
async fn guard(
    app: &App,
    meta: &RequestMeta,
    what: &str,
    facility: Uuid,
    mrn: &str,
    key: &str,
    known: bool,
) -> AppResult<()> {
    if !known {
        let ip_key = format!(
            "portal:{what}:ip:{}",
            meta.ip.as_deref().unwrap_or("unknown")
        );
        if !app
            .limiter
            .hit(&ip_key, ATTEMPTS_PER_IP, WINDOW_SECS)
            .await?
        {
            return Err(AppError::RateLimited);
        }
        let account_key = format!("portal:{what}:account:{facility}:{mrn}");
        if !app
            .limiter
            .hit(&account_key, ATTEMPTS_PER_ACCOUNT, ACCOUNT_WINDOW_SECS)
            .await?
        {
            return Err(AppError::RateLimited);
        }
    }
    if let Some(retry_after) = app.limiter.locked_for(key).await? {
        return Err(AppError::Locked { retry_after });
    }
    Ok(())
}

/// After a successful sign-in, makes this browser known to the account and
/// returns the value for its cookie. A value the server did not already
/// know for this account is replaced by a new one, so a value planted in
/// the patient's browser by someone else never becomes known.
async fn remember_device(
    app: &App,
    facility: Uuid,
    mrn: &str,
    device: Option<&str>,
    known: Option<&str>,
) -> AppResult<String> {
    let value = match (device, known) {
        (Some(d), Some(_)) => d.to_owned(),
        _ => token::random_token(32),
    };
    app.limiter
        .remember(&device_key(facility, mrn, &value), KNOWN_DEVICE_SECS)
        .await?;
    Ok(value)
}

async fn failed(
    app: &App,
    meta: &RequestMeta,
    facility: Uuid,
    key: &str,
    action: &str,
    patient: Option<Uuid>,
    code: &'static str,
) -> AppError {
    let lock = match app.limiter.record_failure(key).await {
        Ok(l) => l,
        Err(e) => return e.into(),
    };
    let mut r = audit(meta, None, Some(facility), action, "patient");
    r.outcome = Outcome::Failure;
    r.resource_id = patient.map(|p| p.to_string());
    r.details = json!({ "locked_seconds": lock.map(|l| l.seconds) });
    if let Err(e) = audit_alone(app, r).await {
        return e;
    }
    match lock {
        Some(l) => AppError::Locked {
            retry_after: l.seconds,
        },
        None => AppError::Unauthenticated(code),
    }
}

async fn start_session(
    app: &App,
    meta: &RequestMeta,
    facility: Uuid,
    patient_id: Uuid,
    action: &str,
) -> AppResult<(String, PortalSessionInfo)> {
    let raw = token::random_token(32);
    let csrf = token::random_token(24);
    let mut tx = app.facility_tx(facility).await?;
    repo::insert_session(
        &mut tx,
        &token::digest(&raw),
        facility,
        patient_id,
        &csrf,
        OffsetDateTime::now_utc() + Duration::hours(SESSION_HOURS),
    )
    .await?;
    repo::set_last_login(&mut tx, facility, patient_id).await?;
    let mut r = audit(meta, None, Some(facility), action, "patient");
    r.resource_id = Some(patient_id.to_string());
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    tx.commit().await?;
    Ok((raw, PortalSessionInfo { csrf_token: csrf }))
}

async fn hash(app: &App, password: &str) -> AppResult<String> {
    app.hasher
        .check_policy(password, app.breached.as_ref())
        .map_err(|e| AppError::invalid("password", e.code()))?;
    let hasher = app.hasher.clone();
    let pw = password.to_owned();
    tokio::task::spawn_blocking(move || hasher.hash(&pw))
        .await
        .map_err(|e| AppError::Internal(e.into()))?
        .map_err(|e| AppError::Internal(anyhow::anyhow!("{e}")))
}

/// A completed activation or sign-in.
pub struct PortalSignIn {
    /// The session token, for the session cookie.
    pub token: String,
    pub info: PortalSessionInfo,
    /// The value for the browser's device cookie (see [`known_device`]).
    pub device: String,
}

/// Sets the password with the activation code and signs the patient in.
/// `device` is the browser's device cookie, if it sent one.
pub async fn activate(
    app: &App,
    meta: &RequestMeta,
    input: &PortalActivateInput,
    device: Option<&str>,
) -> AppResult<PortalSignIn> {
    let facility = input.facility_id;
    let mrn = input.mrn.trim().to_owned();
    let known = known_device(app, facility, &mrn, device).await?;
    let key = lock_key(meta, facility, &mrn, known.as_deref());
    guard(app, meta, "activate", facility, &mrn, &key, known.is_some()).await?;
    let password = hash(app, &input.password).await?;
    let found = {
        let mut tx = app.facility_tx(facility).await?;
        repo::account_by_mrn(&mut tx, facility, &mrn).await?
    };
    let digest = token::digest(&normalize_code(&input.code));
    let fits = found.as_ref().is_some_and(|(a, birth)| {
        a.status == PortalStatus::Invited.as_str()
            && *birth == input.birth_date
            && a.activation_expires_at
                .is_some_and(|e| e > OffsetDateTime::now_utc())
            && a.activation_digest
                .as_deref()
                .is_some_and(|d| token::constant_time_eq(d, &digest))
    });
    let patient = found.as_ref().map(|(a, _)| a.patient_id);
    let Some(patient_id) = patient.filter(|_| fits) else {
        return Err(failed(
            app,
            meta,
            facility,
            &key,
            "portal.activate",
            patient,
            "portal.activation_invalid",
        )
        .await);
    };
    {
        let mut tx = app.facility_tx(facility).await?;
        if !repo::activate(&mut tx, facility, patient_id, &digest, &password).await? {
            return Err(AppError::Unauthenticated("portal.activation_invalid"));
        }
        tx.commit().await?;
    }
    app.limiter.clear_failures(&key).await?;
    let (token, info) = start_session(app, meta, facility, patient_id, "portal.activate").await?;
    let device = remember_device(app, facility, &mrn, device, known.as_deref()).await?;
    Ok(PortalSignIn {
        token,
        info,
        device,
    })
}

/// Signs the patient in. `device` is the browser's device cookie, if it
/// sent one.
pub async fn login(
    app: &App,
    meta: &RequestMeta,
    input: &PortalLoginInput,
    device: Option<&str>,
) -> AppResult<PortalSignIn> {
    let facility = input.facility_id;
    let mrn = input.mrn.trim().to_owned();
    let known = known_device(app, facility, &mrn, device).await?;
    let key = lock_key(meta, facility, &mrn, known.as_deref());
    guard(app, meta, "login", facility, &mrn, &key, known.is_some()).await?;
    let found = {
        let mut tx = app.facility_tx(facility).await?;
        repo::account_by_mrn(&mut tx, facility, &mrn).await?
    };
    let stored = found
        .as_ref()
        .filter(|(a, _)| a.status == PortalStatus::Active.as_str())
        .and_then(|(a, _)| a.password_hash.clone());
    let hasher = app.hasher.clone();
    let pw = input.password.clone();
    let valid = tokio::task::spawn_blocking(move || match stored {
        Some(h) => hasher.verify(&pw, &h),
        None => {
            hasher.burn_time(&pw);
            false
        }
    })
    .await
    .map_err(|e| AppError::Internal(e.into()))?;
    let patient = found.as_ref().map(|(a, _)| a.patient_id);
    let Some(patient_id) = patient.filter(|_| valid) else {
        return Err(failed(
            app,
            meta,
            facility,
            &key,
            "portal.login",
            patient,
            "portal.invalid_credentials",
        )
        .await);
    };
    app.limiter.clear_failures(&key).await?;
    let (token, info) = start_session(app, meta, facility, patient_id, "portal.login").await?;
    let device = remember_device(app, facility, &mrn, device, known.as_deref()).await?;
    Ok(PortalSignIn {
        token,
        info,
        device,
    })
}

/// The patient of a session token, while the session lives.
pub async fn authenticate(app: &App, raw: &str) -> AppResult<PortalSession> {
    let mut tx = app.system_tx().await?;
    let s = repo::touch_session(&mut tx, &token::digest(raw), IDLE_MINUTES)
        .await?
        .ok_or(AppError::Unauthenticated("portal.session_missing"))?;
    tx.commit().await?;
    Ok(PortalSession {
        facility_id: s.facility_id,
        patient_id: s.patient_id,
        csrf_token: s.csrf_token,
    })
}

pub async fn logout(app: &App, raw: &str) -> AppResult<()> {
    let mut tx = app.system_tx().await?;
    repo::delete_session(&mut tx, &token::digest(raw)).await?;
    tx.commit().await?;
    Ok(())
}

pub async fn profile(app: &App, s: &PortalSession) -> AppResult<PortalProfile> {
    let mut tx = app.facility_tx(s.facility_id).await?;
    let p = repo::profile(&mut tx, s.facility_id, s.patient_id)
        .await?
        .ok_or(AppError::NotFound("patient.not_found"))?;
    Ok(PortalProfile {
        mrn: p.mrn,
        full_name: p.full_name,
        birth_date: p.birth_date,
        sex: p.sex,
        phone: p.phone,
        facility_name: p.facility_name,
        csrf_token: s.csrf_token.clone(),
    })
}

pub async fn visits(app: &App, s: &PortalSession) -> AppResult<Vec<PortalVisit>> {
    let mut tx = app.facility_tx(s.facility_id).await?;
    Ok(repo::visits(&mut tx, s.facility_id, s.patient_id)
        .await?
        .into_iter()
        .map(|v| PortalVisit {
            id: v.id,
            visit_date: v.visit_date,
            unit_name: v.unit_name,
            practitioner_name: v.practitioner_name,
            status: VisitStatus::parse(&v.status).unwrap_or(VisitStatus::Waiting),
            payer: Payer::parse(&v.payer).unwrap_or(Payer::SelfPay),
            diagnoses: v.diagnoses,
        })
        .collect())
}

fn number(d: rust_decimal::Decimal) -> String {
    d.normalize().to_string()
}

pub async fn lab_results(app: &App, s: &PortalSession) -> AppResult<Vec<PortalLabOrder>> {
    let mut tx = app.facility_tx(s.facility_id).await?;
    let rows = repo::lab_results(&mut tx, s.facility_id, s.patient_id).await?;
    let mut out: Vec<(Uuid, PortalLabOrder)> = Vec::new();
    for r in rows {
        let reference = match (r.reference_low, r.reference_high, r.reference_text.clone()) {
            (Some(lo), Some(hi), _) => Some(format!("{} - {}", number(lo), number(hi))),
            (Some(lo), None, _) => Some(format!(">= {}", number(lo))),
            (None, Some(hi), _) => Some(format!("<= {}", number(hi))),
            (None, None, t) => t,
        };
        let item = PortalLabItem {
            test_name: r.test_name,
            value: r.value_numeric.map(number).or(r.value_text),
            unit: r.unit,
            reference,
            flag: r.flag,
        };
        match out.last_mut() {
            Some((id, o)) if *id == r.order_id => o.items.push(item),
            _ => out.push((
                r.order_id,
                PortalLabOrder {
                    number: r.number,
                    validated_at: r.validated_at,
                    conclusion: r.conclusion,
                    items: vec![item],
                },
            )),
        }
    }
    Ok(out.into_iter().map(|(_, o)| o).collect())
}

pub async fn radiology_reports(
    app: &App,
    s: &PortalSession,
) -> AppResult<Vec<PortalRadiologyReport>> {
    let mut tx = app.facility_tx(s.facility_id).await?;
    Ok(
        repo::radiology_reports(&mut tx, s.facility_id, s.patient_id)
            .await?
            .into_iter()
            .map(|r| PortalRadiologyReport {
                number: r.number,
                exam_name: r.exam_name,
                modality: r.modality,
                findings: r.findings,
                impression: r.impression,
                reported_at: r.reported_at,
            })
            .collect(),
    )
}

pub async fn invoices(app: &App, s: &PortalSession) -> AppResult<Vec<PortalInvoice>> {
    let mut tx = app.facility_tx(s.facility_id).await?;
    Ok(repo::invoices(&mut tx, s.facility_id, s.patient_id)
        .await?
        .into_iter()
        .map(|i| PortalInvoice {
            number: i.number,
            visit_date: i.visit_date,
            unit_name: i.unit_name,
            status: InvoiceStatus::parse(&i.status).unwrap_or(InvoiceStatus::Open),
            total: i.total,
            created_at: i.created_at,
            paid_at: i.paid_at,
        })
        .collect())
}
