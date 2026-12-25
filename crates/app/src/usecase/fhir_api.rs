// SPDX-License-Identifier: AGPL-3.0-or-later
//! A read-only FHIR R4 interface for outside parties: another hospital that
//! takes a referral, an insurer, the health office.
//!
//! A facility registers each party with the resource types it may read and
//! why. The party exchanges its client id and secret for an access token
//! (OAuth 2.0 client credentials) and reads Patient, Encounter, Condition,
//! Observation (laboratory results) and DiagnosticReport (laboratory and
//! radiology) of that facility only. Searches always name a patient or an
//! encounter, so nobody can list the whole register; every answer is
//! audited with the party and what it asked for.

use super::{audit, audit_alone};
use crate::dto::{
    FhirClient, FhirClientInput, FhirClientSecret, FhirClientUpdate, FhirTokenRequest,
    FhirTokenResponse,
};
use crate::{App, AppError, AppResult, RequestMeta};
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use rosela_audit::Outcome;
use rosela_auth::authz::Principal;
use rosela_auth::token;
use rosela_db::repo::fhir::{
    self as repo, ClientRow, ConditionRow, EncounterRow, LabResultRow, NewClient, PatientRow,
    ReportRow,
};
use rosela_domain::ids::FacilityId;
use rosela_domain::permission::codes;
use rust_decimal::Decimal;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use time::format_description::well_known::Rfc3339;
use time::{Date, Duration, OffsetDateTime};
use uuid::Uuid;

pub const RESOURCE_TYPES: [&str; 5] = [
    "Patient",
    "Encounter",
    "Condition",
    "Observation",
    "DiagnosticReport",
];
pub const NIK_SYSTEM: &str = "https://fhir.kemkes.go.id/id/nik";
pub const IHS_SYSTEM: &str = "https://fhir.kemkes.go.id/id/ihs-number";
const LOINC: &str = "http://loinc.org";
const ICD10: &str = "http://hl7.org/fhir/sid/icd-10";
const MAX_COUNT: i64 = 100;
const DEFAULT_COUNT: i64 = 50;

/// A failure answered with an OperationOutcome.
#[derive(Debug)]
pub struct FhirFailure {
    pub status: u16,
    /// The FHIR issue type, such as `not-found` or `invalid`.
    pub code: &'static str,
    pub diagnostics: String,
    /// Seconds to wait, for `throttled`.
    pub retry_after: Option<u64>,
}

impl FhirFailure {
    fn new(status: u16, code: &'static str, diagnostics: impl Into<String>) -> Self {
        Self {
            status,
            code,
            diagnostics: diagnostics.into(),
            retry_after: None,
        }
    }

    fn invalid(diagnostics: impl Into<String>) -> Self {
        Self::new(400, "invalid", diagnostics)
    }

    pub fn outcome(&self) -> Value {
        json!({
            "resourceType": "OperationOutcome",
            "issue": [{
                "severity": "error",
                "code": self.code,
                "diagnostics": self.diagnostics,
            }],
        })
    }
}

impl From<AppError> for FhirFailure {
    fn from(e: AppError) -> Self {
        match e {
            AppError::NotFound(_) => Self::new(404, "not-found", "not found"),
            AppError::RateLimited => Self {
                retry_after: Some(60),
                ..Self::new(429, "throttled", "too many requests")
            },
            other => {
                tracing::error!(error = %other, "FHIR API failure");
                Self::new(500, "exception", "the request could not be answered")
            }
        }
    }
}

impl From<rosela_db::sqlx::Error> for FhirFailure {
    fn from(e: rosela_db::sqlx::Error) -> Self {
        AppError::from(e).into()
    }
}

pub type FhirResult<T> = Result<T, FhirFailure>;

fn base_url(app: &App) -> Option<String> {
    app.config
        .fhir
        .base_url
        .as_deref()
        .map(|b| b.trim_end_matches('/').to_owned())
        .filter(|b| !b.is_empty())
}

fn base(app: &App) -> FhirResult<String> {
    base_url(app).ok_or_else(|| FhirFailure::new(404, "not-supported", "the FHIR API is off"))
}

// ---- Administration -------------------------------------------------------

fn client_dto(c: ClientRow) -> FhirClient {
    FhirClient {
        id: c.id,
        client_id: c.client_id,
        name: c.name,
        purpose: c.purpose,
        resource_types: c.resource_types,
        include_contact: c.include_contact,
        is_active: c.is_active,
        created_at: c.created_at,
        last_used_at: c.last_used_at,
    }
}

fn check_types(types: &[String]) -> AppResult<Vec<String>> {
    let mut out: Vec<String> = RESOURCE_TYPES
        .iter()
        .filter(|t| types.iter().any(|x| x == *t))
        .map(|t| (*t).to_owned())
        .collect();
    if out.is_empty() || types.iter().any(|t| !RESOURCE_TYPES.contains(&t.as_str())) {
        return Err(AppError::invalid(
            "resource_types",
            "fhir.resource_types_invalid",
        ));
    }
    out.dedup();
    Ok(out)
}

pub async fn clients(app: &App, p: &Principal, facility: Uuid) -> AppResult<Vec<FhirClient>> {
    p.require(FacilityId(facility), codes::FHIR_CLIENT_MANAGE)?;
    let mut tx = app.facility_tx(facility).await?;
    Ok(repo::clients(&mut tx, facility)
        .await?
        .into_iter()
        .map(client_dto)
        .collect())
}

pub async fn create_client(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    input: &FhirClientInput,
) -> AppResult<FhirClientSecret> {
    p.require(FacilityId(facility), codes::FHIR_CLIENT_MANAGE)?;
    let client_id = input.client_id.trim().to_owned();
    let valid_id = (3..=63).contains(&client_id.len())
        && client_id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        && !client_id.starts_with('-');
    if !valid_id {
        return Err(AppError::invalid("client_id", "fhir.client_id_invalid"));
    }
    let name = super::validate::required("name", &input.name, 100)?;
    let purpose = super::validate::required("purpose", &input.purpose, 500)?;
    let types = check_types(&input.resource_types)?;
    let secret = token::random_token(32);
    let id = Uuid::now_v7();
    let mut tx = app.facility_tx(facility).await?;
    let fresh = repo::insert_client(
        &mut tx,
        &NewClient {
            id,
            facility_id: facility,
            client_id: &client_id,
            name: &name,
            purpose: &purpose,
            secret_digest: &token::digest(&secret),
            resource_types: &types,
            include_contact: input.include_contact,
            created_by: p.user_id.0,
        },
    )
    .await;
    // The id may be taken in another facility, which this one cannot see.
    match fresh {
        Ok(true) => {}
        Ok(false) => return Err(AppError::invalid("client_id", "fhir.client_id_taken")),
        Err(e) => return Err(e.into()),
    }
    let mut r = audit(
        meta,
        Some(p.user_id.0),
        Some(facility),
        "fhir.client.create",
        "fhir_client",
    );
    r.resource_id = Some(id.to_string());
    r.details = json!({ "client_id": client_id, "resource_types": types, "purpose": purpose,
                        "include_contact": input.include_contact });
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    let row = repo::client(&mut tx, facility, id)
        .await?
        .ok_or_else(|| AppError::Internal(anyhow::anyhow!("client vanished")))?;
    tx.commit().await?;
    Ok(FhirClientSecret {
        client: client_dto(row),
        client_secret: secret,
    })
}

pub async fn update_client(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
    input: &FhirClientUpdate,
) -> AppResult<FhirClient> {
    p.require(FacilityId(facility), codes::FHIR_CLIENT_MANAGE)?;
    let name = super::validate::required("name", &input.name, 100)?;
    let purpose = super::validate::required("purpose", &input.purpose, 500)?;
    let types = check_types(&input.resource_types)?;
    let mut tx = app.facility_tx(facility).await?;
    if !repo::update_client(
        &mut tx,
        facility,
        id,
        &name,
        &purpose,
        &types,
        input.include_contact,
        input.is_active,
    )
    .await?
    {
        return Err(AppError::NotFound("fhir.client_not_found"));
    }
    let mut r = audit(
        meta,
        Some(p.user_id.0),
        Some(facility),
        "fhir.client.update",
        "fhir_client",
    );
    r.resource_id = Some(id.to_string());
    r.details = json!({ "resource_types": types, "is_active": input.is_active, "purpose": purpose,
                "include_contact": input.include_contact });
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    let row = repo::client(&mut tx, facility, id)
        .await?
        .ok_or(AppError::NotFound("fhir.client_not_found"))?;
    tx.commit().await?;
    Ok(client_dto(row))
}

pub async fn rotate_secret(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
) -> AppResult<FhirClientSecret> {
    p.require(FacilityId(facility), codes::FHIR_CLIENT_MANAGE)?;
    let secret = token::random_token(32);
    let mut tx = app.facility_tx(facility).await?;
    if !repo::set_secret(&mut tx, facility, id, &token::digest(&secret)).await? {
        return Err(AppError::NotFound("fhir.client_not_found"));
    }
    let mut r = audit(
        meta,
        Some(p.user_id.0),
        Some(facility),
        "fhir.client.rotate_secret",
        "fhir_client",
    );
    r.resource_id = Some(id.to_string());
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    let row = repo::client(&mut tx, facility, id)
        .await?
        .ok_or(AppError::NotFound("fhir.client_not_found"))?;
    tx.commit().await?;
    Ok(FhirClientSecret {
        client: client_dto(row),
        client_secret: secret,
    })
}

// ---- Tokens ---------------------------------------------------------------

/// A failure of the token endpoint: the HTTP status and the OAuth error.
#[derive(Debug)]
pub struct TokenFailure {
    pub status: u16,
    pub error: &'static str,
}

impl From<AppError> for TokenFailure {
    fn from(e: AppError) -> Self {
        match e {
            AppError::RateLimited => Self {
                status: 429,
                error: "slow_down",
            },
            _ => Self {
                status: 500,
                error: "server_error",
            },
        }
    }
}

impl From<rosela_db::sqlx::Error> for TokenFailure {
    fn from(e: rosela_db::sqlx::Error) -> Self {
        AppError::from(e).into()
    }
}

fn scope_of(types: &[String]) -> String {
    types
        .iter()
        .map(|t| format!("system/{t}.read"))
        .collect::<Vec<_>>()
        .join(" ")
}

pub async fn token(
    app: &App,
    meta: &RequestMeta,
    basic: Option<(String, String)>,
    req: &FhirTokenRequest,
) -> Result<FhirTokenResponse, TokenFailure> {
    if base_url(app).is_none() {
        return Err(TokenFailure {
            status: 404,
            error: "invalid_request",
        });
    }
    let ip_key = format!("fhir:token:ip:{}", meta.ip.as_deref().unwrap_or("unknown"));
    if !app
        .limiter
        .hit(&ip_key, 30, 60)
        .await
        .map_err(AppError::from)?
    {
        return Err(AppError::RateLimited.into());
    }
    if req.grant_type != "client_credentials" {
        return Err(TokenFailure {
            status: 400,
            error: "unsupported_grant_type",
        });
    }
    let unauthorized = TokenFailure {
        status: 401,
        error: "invalid_client",
    };
    let (client_id, secret) = match basic {
        Some(pair) => pair,
        None => match (&req.client_id, &req.client_secret) {
            (Some(i), Some(s)) => (i.clone(), s.clone()),
            _ => return Err(unauthorized),
        },
    };
    let mut tx = app.system_tx().await?;
    let client = repo::client_by_client_id(&mut tx, &client_id).await?;
    let Some(client) = client.filter(|c| {
        c.is_active && token::constant_time_eq(&c.secret_digest, &token::digest(&secret))
    }) else {
        drop(tx);
        let mut r = audit(meta, None, None, "fhir.token", "fhir_client");
        r.outcome = Outcome::Failure;
        r.details = json!({ "client_id": client_id });
        audit_alone(app, r).await?;
        return Err(unauthorized);
    };
    // A narrower scope may be asked for; the token still covers the
    // client's resource types, which the API checks on every request.
    let minutes = app.config.fhir.token_minutes.clamp(1, 60);
    let access = token::random_token(32);
    repo::insert_token(
        &mut tx,
        &token::digest(&access),
        client.facility_id,
        client.id,
        OffsetDateTime::now_utc() + Duration::minutes(minutes),
    )
    .await?;
    let mut r = audit(
        meta,
        None,
        Some(client.facility_id),
        "fhir.token",
        "fhir_client",
    );
    r.resource_id = Some(client.id.to_string());
    r.details = json!({ "client_id": client.client_id });
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    tx.commit().await?;
    Ok(FhirTokenResponse {
        access_token: access,
        token_type: "Bearer".into(),
        expires_in: minutes * 60,
        scope: scope_of(&client.resource_types),
    })
}

/// The client behind a bearer token, after the rate limit.
pub async fn authenticate(app: &App, bearer: Option<&str>) -> FhirResult<ClientRow> {
    base(app)?;
    let login = || FhirFailure::new(401, "login", "a valid bearer token is required");
    let bearer = bearer.filter(|b| !b.is_empty()).ok_or_else(login)?;
    let mut tx = app.system_tx().await?;
    let client = repo::token_client(&mut tx, &token::digest(bearer))
        .await?
        .ok_or_else(login)?;
    drop(tx);
    let key = format!("fhir:client:{}", client.id);
    if !app
        .limiter
        .hit(&key, app.config.fhir.requests_per_minute.max(1), 60)
        .await
        .map_err(AppError::from)?
    {
        return Err(AppError::RateLimited.into());
    }
    Ok(client)
}

// ---- Capability statement -------------------------------------------------

pub fn capability(app: &App) -> FhirResult<Value> {
    let base = base(app)?;
    let search = |params: &[(&str, &str)]| -> Vec<Value> {
        params
            .iter()
            .map(|(n, t)| json!({ "name": n, "type": t }))
            .collect()
    };
    let resources = [
        (
            "Patient",
            search(&[
                ("_id", "token"),
                ("identifier", "token"),
                ("name", "string"),
                ("birthdate", "date"),
            ]),
        ),
        (
            "Encounter",
            search(&[("_id", "token"), ("patient", "reference"), ("date", "date")]),
        ),
        (
            "Condition",
            search(&[
                ("_id", "token"),
                ("patient", "reference"),
                ("encounter", "reference"),
            ]),
        ),
        (
            "Observation",
            search(&[
                ("_id", "token"),
                ("patient", "reference"),
                ("encounter", "reference"),
                ("category", "token"),
            ]),
        ),
        (
            "DiagnosticReport",
            search(&[
                ("_id", "token"),
                ("patient", "reference"),
                ("encounter", "reference"),
                ("category", "token"),
            ]),
        ),
    ];
    Ok(json!({
        "resourceType": "CapabilityStatement",
        "status": "active",
        "date": OffsetDateTime::now_utc().date().to_string(),
        "kind": "instance",
        "software": { "name": "Rosela-SIMRS", "version": env!("CARGO_PKG_VERSION") },
        "implementation": { "description": "Rosela-SIMRS FHIR API", "url": base },
        "fhirVersion": "4.0.1",
        "format": ["json"],
        "rest": [{
            "mode": "server",
            "security": {
                "service": [{ "coding": [{
                    "system": "http://terminology.hl7.org/CodeSystem/restful-security-service",
                    "code": "SMART-on-FHIR"
                }] }],
                "extension": [{
                    "url": "http://fhir-registry.smarthealthit.org/StructureDefinition/oauth-uris",
                    "extension": [{ "url": "token", "valueUri": format!("{base}/auth/token") }]
                }],
                "description": "OAuth 2.0 client credentials; the facility registers each client."
            },
            "resource": resources.iter().map(|(t, params)| json!({
                "type": t,
                "interaction": [{ "code": "read" }, { "code": "search-type" }],
                "searchParam": params,
            })).collect::<Vec<_>>(),
        }],
    }))
}

// ---- Mapping --------------------------------------------------------------

fn at(t: OffsetDateTime) -> String {
    t.format(&Rfc3339).unwrap_or_default()
}

fn num(d: Decimal) -> Value {
    let d = d.normalize();
    d.to_string()
        .parse::<serde_json::Number>()
        .map(Value::Number)
        .unwrap_or_else(|_| Value::String(d.to_string()))
}

fn reference(kind: &str, id: Uuid) -> Value {
    json!({ "reference": format!("{kind}/{id}") })
}

/// A patient. Telephone and address are left out unless the party was
/// given them, since most parties only need to know who the patient is.
pub fn patient(base: &str, p: &PatientRow, contact: bool) -> Value {
    let mut identifier = vec![json!({
        "use": "usual",
        "type": { "coding": [{
            "system": "http://terminology.hl7.org/CodeSystem/v2-0203", "code": "MR"
        }] },
        "system": format!("{base}/sid/mrn"),
        "value": p.mrn,
    })];
    if let Some(nik) = &p.nik {
        identifier.push(json!({ "use": "official", "system": NIK_SYSTEM, "value": nik }));
    }
    if let Some(ihs) = &p.ihs_number {
        identifier.push(json!({ "use": "official", "system": IHS_SYSTEM, "value": ihs }));
    }
    let mut r = json!({
        "resourceType": "Patient",
        "id": p.id.to_string(),
        "meta": { "lastUpdated": at(p.updated_at) },
        "identifier": identifier,
        "active": true,
        "name": [{ "use": "official", "text": p.full_name }],
        "gender": match p.sex.as_str() { "male" => "male", "female" => "female", _ => "unknown" },
        "birthDate": p.birth_date.to_string(),
    });
    if let Some(phone) = p.phone.as_ref().filter(|_| contact) {
        r["telecom"] = json!([{ "system": "phone", "value": phone, "use": "mobile" }]);
    }
    if contact && (p.address.is_some() || p.regency.is_some() || p.province.is_some()) {
        let mut a = json!({ "use": "home", "country": "ID" });
        for (k, v) in [
            ("text", &p.address),
            ("district", &p.district),
            ("city", &p.regency),
            ("state", &p.province),
        ] {
            if let Some(v) = v {
                a[k] = json!(v);
            }
        }
        r["address"] = json!([a]);
    }
    let marital = match p.marital_status.as_deref() {
        Some("single") => Some(("S", "Never Married")),
        Some("married") => Some(("M", "Married")),
        Some("divorced") => Some(("D", "Divorced")),
        Some("widowed") => Some(("W", "Widowed")),
        _ => None,
    };
    if let Some((code, display)) = marital {
        r["maritalStatus"] = json!({ "coding": [{
            "system": "http://terminology.hl7.org/CodeSystem/v3-MaritalStatus",
            "code": code, "display": display
        }] });
    }
    r
}

pub fn encounter(e: &EncounterRow) -> Value {
    let inpatient = e.admitted_at.is_some();
    let (class, class_display) = match (inpatient, e.unit_kind.as_str()) {
        (true, _) | (_, "inpatient") => ("IMP", "inpatient encounter"),
        (_, "emergency") => ("EMER", "emergency"),
        _ => ("AMB", "ambulatory"),
    };
    let status = if inpatient {
        if e.discharged_at.is_some() {
            "finished"
        } else {
            "in-progress"
        }
    } else {
        match e.status.as_str() {
            "in_exam" => "in-progress",
            "finished" => "finished",
            "skipped" => "cancelled",
            _ => "arrived",
        }
    };
    let start = e.admitted_at.unwrap_or(e.registered_at);
    let end = if inpatient {
        e.discharged_at
    } else {
        e.finished_at
    };
    let mut period = json!({ "start": at(start) });
    if let Some(end) = end {
        period["end"] = json!(at(end));
    }
    let mut r = json!({
        "resourceType": "Encounter",
        "id": e.id.to_string(),
        "status": status,
        "class": {
            "system": "http://terminology.hl7.org/CodeSystem/v3-ActCode",
            "code": class, "display": class_display
        },
        "subject": reference("Patient", e.patient_id),
        "period": period,
        "location": [{ "location": { "display": e.unit_name } }],
    });
    if let Some(name) = &e.practitioner_name {
        r["participant"] = json!([{ "individual": { "display": name } }]);
    }
    if e.payer == "bpjs" {
        r["serviceType"] = json!({ "text": "JKN (BPJS Kesehatan)" });
    }
    if let Some(kind) = &e.discharge_kind {
        let (code, display) = match kind.as_str() {
            "on_advice" => ("home", "Home"),
            "against_advice" => ("aadvice", "Left against advice"),
            "referred" => ("other-hcf", "Other healthcare facility"),
            "died" => ("exp", "Expired"),
            _ => ("oth", "Other"),
        };
        r["hospitalization"] = json!({ "dischargeDisposition": { "coding": [{
            "system": "http://terminology.hl7.org/CodeSystem/discharge-disposition",
            "code": code, "display": display
        }] } });
    }
    r
}

pub fn condition(c: &ConditionRow) -> Value {
    json!({
        "resourceType": "Condition",
        "id": c.id.to_string(),
        "category": [{ "coding": [{
            "system": "http://terminology.hl7.org/CodeSystem/condition-category",
            "code": "encounter-diagnosis", "display": "Encounter Diagnosis"
        }] }],
        "code": {
            "coding": [{ "system": ICD10, "code": c.code, "display": c.display }],
            "text": c.display
        },
        "subject": reference("Patient", c.patient_id),
        "encounter": reference("Encounter", c.visit_id),
        "recordedDate": at(c.recorded_at),
        "note": [{ "text": if c.kind == "primary" { "Diagnosis utama" } else { "Diagnosis sekunder" } }],
    })
}

fn quantity(value: Decimal, unit: Option<&str>) -> Value {
    let mut q = json!({ "value": num(value) });
    if let Some(u) = unit {
        q["unit"] = json!(u);
    }
    q
}

pub fn observation(o: &LabResultRow) -> Value {
    let mut code = json!({ "text": o.test_name });
    if let Some(loinc) = &o.loinc_code {
        code["coding"] = json!([{ "system": LOINC, "code": loinc, "display": o.test_name }]);
    }
    let mut r = json!({
        "resourceType": "Observation",
        "id": o.id.to_string(),
        "status": "final",
        "category": [{ "coding": [{
            "system": "http://terminology.hl7.org/CodeSystem/observation-category",
            "code": "laboratory", "display": "Laboratory"
        }] }],
        "code": code,
        "subject": reference("Patient", o.patient_id),
        "encounter": reference("Encounter", o.visit_id),
        "effectiveDateTime": at(o.validated_at),
        "issued": at(o.validated_at),
    });
    match (o.value_numeric, &o.value_text) {
        (Some(v), _) => r["valueQuantity"] = quantity(v, o.unit.as_deref()),
        (None, Some(t)) => r["valueString"] = json!(t),
        (None, None) => {}
    }
    let interpretation = match o.flag.as_str() {
        "normal" => Some(("N", "Normal")),
        "low" => Some(("L", "Low")),
        "high" => Some(("H", "High")),
        "critical_low" => Some(("LL", "Critical low")),
        "critical_high" => Some(("HH", "Critical high")),
        "abnormal" => Some(("A", "Abnormal")),
        _ => None,
    };
    if let Some((code, display)) = interpretation {
        r["interpretation"] = json!([{ "coding": [{
            "system": "http://terminology.hl7.org/CodeSystem/v3-ObservationInterpretation",
            "code": code, "display": display
        }] }]);
    }
    let mut range = serde_json::Map::new();
    if let Some(l) = o.reference_low {
        range.insert("low".into(), quantity(l, o.unit.as_deref()));
    }
    if let Some(h) = o.reference_high {
        range.insert("high".into(), quantity(h, o.unit.as_deref()));
    }
    if let Some(t) = &o.reference_text {
        range.insert("text".into(), json!(t));
    }
    if !range.is_empty() {
        r["referenceRange"] = json!([Value::Object(range)]);
    }
    r
}

pub fn report(rep: &ReportRow) -> Value {
    let lab = rep.kind == "laboratory";
    let (category, display) = if lab {
        ("LAB", "Laboratory")
    } else {
        ("RAD", "Radiology")
    };
    let mut code = json!({ "text": rep.name });
    if let Some(loinc) = &rep.loinc_code {
        code["coding"] = json!([{ "system": LOINC, "code": loinc, "display": rep.name }]);
    }
    let mut r = json!({
        "resourceType": "DiagnosticReport",
        "id": rep.id.to_string(),
        "identifier": [{ "value": rep.number }],
        "status": "final",
        "category": [{ "coding": [{
            "system": "http://terminology.hl7.org/CodeSystem/v2-0074",
            "code": category, "display": display
        }] }],
        "code": code,
        "subject": reference("Patient", rep.patient_id),
        "encounter": reference("Encounter", rep.visit_id),
        "effectiveDateTime": at(rep.issued_at),
        "issued": at(rep.issued_at),
    });
    if lab {
        r["result"] = json!(
            rep.results
                .iter()
                .map(|i| reference("Observation", *i))
                .collect::<Vec<_>>()
        );
    }
    if let Some(c) = &rep.conclusion {
        r["conclusion"] = json!(c);
    }
    if let Some(f) = &rep.findings {
        r["presentedForm"] = json!([{
            "contentType": "text/plain; charset=utf-8",
            "title": "Temuan",
            "data": STANDARD.encode(f.as_bytes()),
        }]);
    }
    if let Some(uid) = &rep.study_instance_uid
        && let Some(ids) = r["identifier"].as_array_mut()
    {
        ids.push(json!({ "system": "urn:dicom:uid", "value": format!("urn:oid:{uid}") }));
    }
    r
}

// ---- Reading and searching ------------------------------------------------

/// The query of a search, as name and value pairs.
pub type Params = Vec<(String, String)>;

struct Search {
    params: BTreeMap<String, String>,
    count: i64,
    offset: i64,
}

impl Search {
    fn parse(params: &Params, allowed: &[&str]) -> FhirResult<Self> {
        let mut map = BTreeMap::new();
        for (k, v) in params {
            if k == "_format" {
                continue;
            }
            if !allowed.contains(&k.as_str()) && k != "_count" && k != "_offset" {
                return Err(FhirFailure::invalid(format!(
                    "unsupported search parameter: {k}"
                )));
            }
            if map.insert(k.clone(), v.clone()).is_some() {
                return Err(FhirFailure::invalid(format!("{k} given more than once")));
            }
        }
        let int = |k: &str, default: i64| -> FhirResult<i64> {
            map.get(k).map_or(Ok(default), |v| {
                v.parse::<i64>()
                    .ok()
                    .filter(|n| *n >= 0)
                    .ok_or_else(|| FhirFailure::invalid(format!("{k} must be a number")))
            })
        };
        let count = int("_count", DEFAULT_COUNT)?.clamp(1, MAX_COUNT);
        let offset = int("_offset", 0)?.min(10_000);
        Ok(Self {
            params: map,
            count,
            offset,
        })
    }

    fn get(&self, k: &str) -> Option<&str> {
        self.params.get(k).map(String::as_str)
    }

    fn id(&self, k: &str, kind: &str) -> FhirResult<Option<Uuid>> {
        self.get(k)
            .map(|v| {
                let v = v.strip_prefix(&format!("{kind}/")).unwrap_or(v);
                Uuid::parse_str(v).map_err(|_| FhirFailure::invalid(format!("{k} is not an id")))
            })
            .transpose()
    }

    fn query(&self, offset: i64) -> String {
        let mut q = url::form_urlencoded::Serializer::new(String::new());
        for (k, v) in &self.params {
            if k != "_offset" && k != "_count" {
                q.append_pair(k, v);
            }
        }
        q.append_pair("_count", &self.count.to_string());
        if offset > 0 {
            q.append_pair("_offset", &offset.to_string());
        }
        q.finish()
    }
}

fn bundle(base: &str, kind: &str, search: &Search, mut items: Vec<Value>) -> Value {
    let more = items.len() as i64 > search.count;
    items.truncate(search.count as usize);
    let mut links = vec![json!({
        "relation": "self",
        "url": format!("{base}/{kind}?{}", search.query(search.offset)),
    })];
    if more {
        links.push(json!({
            "relation": "next",
            "url": format!("{base}/{kind}?{}", search.query(search.offset + search.count)),
        }));
    }
    if search.offset > 0 {
        links.push(json!({
            "relation": "previous",
            "url": format!("{base}/{kind}?{}", search.query((search.offset - search.count).max(0))),
        }));
    }
    let mut b = json!({
        "resourceType": "Bundle",
        "type": "searchset",
        "timestamp": at(OffsetDateTime::now_utc()),
        "link": links,
        "entry": items.into_iter().map(|r| json!({
            "fullUrl": format!("{base}/{kind}/{}", r["id"].as_str().unwrap_or_default()),
            "resource": r,
            "search": { "mode": "match" },
        })).collect::<Vec<_>>(),
    });
    if !more && search.offset == 0 {
        b["total"] = json!(b["entry"].as_array().map_or(0, Vec::len));
    }
    b
}

fn allowed(client: &ClientRow, kind: &str) -> FhirResult<()> {
    if client.resource_types.iter().any(|t| t == kind) {
        Ok(())
    } else {
        Err(FhirFailure::new(
            403,
            "forbidden",
            format!("this client may not read {kind}"),
        ))
    }
}

/// Records what a client read; an answer is never sent unaudited.
async fn record(
    app: &App,
    meta: &RequestMeta,
    client: &ClientRow,
    kind: &str,
    patient: Option<Uuid>,
    query: Value,
    returned: usize,
) -> FhirResult<()> {
    let mut r = audit(meta, None, Some(client.facility_id), "fhir.read", kind);
    r.resource_id = patient.map(|p| p.to_string());
    r.details = json!({
        "client_id": client.client_id,
        "query": query,
        "returned": returned,
    });
    audit_alone(app, r).await?;
    Ok(())
}

fn patient_of(v: &Value) -> Option<Uuid> {
    if v["resourceType"] == "Patient" {
        return v["id"].as_str().and_then(|i| Uuid::parse_str(i).ok());
    }
    v["subject"]["reference"]
        .as_str()
        .and_then(|r| r.strip_prefix("Patient/"))
        .and_then(|i| Uuid::parse_str(i).ok())
}

/// Reads one resource by id.
pub async fn read(
    app: &App,
    meta: &RequestMeta,
    client: &ClientRow,
    kind: &str,
    id: &str,
) -> FhirResult<Value> {
    if !RESOURCE_TYPES.contains(&kind) {
        return Err(FhirFailure::new(
            404,
            "not-supported",
            format!("{kind} is not served"),
        ));
    }
    allowed(client, kind)?;
    let not_found = || FhirFailure::new(404, "not-found", format!("{kind}/{id} is not known"));
    let id = Uuid::parse_str(id).map_err(|_| not_found())?;
    let f = client.facility_id;
    let base = base(app)?;
    let mut tx = app.facility_tx(f).await?;
    let found = match kind {
        "Patient" => repo::patient(&mut tx, f, id)
            .await?
            .map(|p| patient(&base, &p, client.include_contact)),
        "Encounter" => repo::encounters(&mut tx, f, None, Some(id), None, 1, 0)
            .await?
            .first()
            .map(encounter),
        "Condition" => repo::conditions(&mut tx, f, None, None, Some(id), 1, 0)
            .await?
            .first()
            .map(condition),
        "Observation" => repo::lab_results(&mut tx, f, None, None, Some(id), 1, 0)
            .await?
            .first()
            .map(observation),
        _ => repo::reports(&mut tx, f, None, None, Some(id), None, 1, 0)
            .await?
            .first()
            .map(report),
    };
    drop(tx);
    let resource = found.ok_or_else(not_found)?;
    record(
        app,
        meta,
        client,
        kind,
        patient_of(&resource),
        json!({ "_id": id }),
        1,
    )
    .await?;
    Ok(resource)
}

fn identifier(value: &str) -> FhirResult<(Option<String>, Option<String>, Option<String>)> {
    let (system, value) = match value.split_once('|') {
        Some((s, v)) => (Some(s), v),
        None => (None, value),
    };
    if value.is_empty() {
        return Err(FhirFailure::invalid("identifier needs a value"));
    }
    let v = Some(value.to_owned());
    Ok(match system {
        Some(NIK_SYSTEM) => (v, None, None),
        Some(IHS_SYSTEM) => (None, None, v),
        Some(s) if s.ends_with("/sid/mrn") => (None, v, None),
        Some(_) => return Err(FhirFailure::invalid("unknown identifier system")),
        // Without a system, a NIK has 16 digits; anything else is taken as
        // the medical record number.
        None if value.len() == 16 && value.bytes().all(|b| b.is_ascii_digit()) => (v, None, None),
        None => (None, v, None),
    })
}

fn birth_date(v: &str) -> FhirResult<Date> {
    let v = v.strip_prefix("eq").unwrap_or(v);
    Date::parse(
        v,
        &time::macros::format_description!("[year]-[month]-[day]"),
    )
    .map_err(|_| FhirFailure::invalid("birthdate must be YYYY-MM-DD"))
}

/// Searches one resource type.
pub async fn search(
    app: &App,
    meta: &RequestMeta,
    client: &ClientRow,
    kind: &str,
    params: &Params,
) -> FhirResult<Value> {
    if !RESOURCE_TYPES.contains(&kind) {
        return Err(FhirFailure::new(
            404,
            "not-supported",
            format!("{kind} is not served"),
        ));
    }
    allowed(client, kind)?;
    let base = base(app)?;
    let f = client.facility_id;
    let mut tx = app.facility_tx(f).await?;
    let (search, items, patient_id): (Search, Vec<Value>, Option<Uuid>) = match kind {
        "Patient" => {
            let s = Search::parse(params, &["_id", "identifier", "name", "birthdate"])?;
            let rows = if let Some(id) = s.id("_id", "Patient")? {
                repo::patient(&mut tx, f, id).await?.into_iter().collect()
            } else if let Some(i) = s.get("identifier") {
                let (nik, mrn, ihs) = identifier(i)?;
                let birth = s.get("birthdate").map(birth_date).transpose()?;
                // Record numbers are given out in order, so a search by one
                // alone would let a party walk the whole register.
                if mrn.is_some() && birth.is_none() {
                    return Err(FhirFailure::invalid(
                        "a medical record number search also needs birthdate",
                    ));
                }
                repo::patients_by_identifier(
                    &mut tx,
                    f,
                    nik.as_deref(),
                    mrn.as_deref(),
                    ihs.as_deref(),
                )
                .await?
                .into_iter()
                .filter(|p| birth.is_none_or(|b| p.birth_date == b))
                .collect()
            } else {
                match (s.get("name"), s.get("birthdate")) {
                    (Some(n), Some(b)) if n.trim().chars().count() >= 3 => {
                        repo::patients_by_name(&mut tx, f, n.trim(), birth_date(b)?).await?
                    }
                    _ => {
                        return Err(FhirFailure::invalid(
                            "search patients by _id, identifier, or name with birthdate",
                        ));
                    }
                }
            };
            // Patient searches are not paged: they find a handful at most.
            let s = Search { offset: 0, ..s };
            let found = rows
                .iter()
                .map(|p| patient(&base, p, client.include_contact))
                .collect();
            let only = (rows.len() == 1).then(|| rows[0].id);
            (s, found, only)
        }
        "Encounter" => {
            let s = Search::parse(params, &["_id", "patient", "date"])?;
            let id = s.id("_id", "Encounter")?;
            let patient = s.id("patient", "Patient")?;
            if id.is_none() && patient.is_none() {
                return Err(FhirFailure::invalid("search encounters by patient or _id"));
            }
            let from = s
                .get("date")
                .map(|d| {
                    d.strip_prefix("ge")
                        .ok_or_else(|| FhirFailure::invalid("date supports only ge"))
                        .and_then(birth_date)
                })
                .transpose()?;
            let rows =
                repo::encounters(&mut tx, f, patient, id, from, s.count + 1, s.offset).await?;
            (s, rows.iter().map(encounter).collect(), patient)
        }
        "Condition" => {
            let s = Search::parse(params, &["_id", "patient", "encounter"])?;
            let (id, patient, visit) = (
                s.id("_id", "Condition")?,
                s.id("patient", "Patient")?,
                s.id("encounter", "Encounter")?,
            );
            if id.is_none() && patient.is_none() && visit.is_none() {
                return Err(FhirFailure::invalid(
                    "search conditions by patient or encounter",
                ));
            }
            let rows =
                repo::conditions(&mut tx, f, patient, visit, id, s.count + 1, s.offset).await?;
            (s, rows.iter().map(condition).collect(), patient)
        }
        "Observation" => {
            let s = Search::parse(params, &["_id", "patient", "encounter", "category"])?;
            let (id, patient, visit) = (
                s.id("_id", "Observation")?,
                s.id("patient", "Patient")?,
                s.id("encounter", "Encounter")?,
            );
            if id.is_none() && patient.is_none() && visit.is_none() {
                return Err(FhirFailure::invalid(
                    "search observations by patient or encounter",
                ));
            }
            let lab = s
                .get("category")
                .is_none_or(|c| c.rsplit('|').next() == Some("laboratory"));
            let rows = if lab {
                repo::lab_results(&mut tx, f, patient, visit, id, s.count + 1, s.offset).await?
            } else {
                Vec::new()
            };
            (s, rows.iter().map(observation).collect(), patient)
        }
        _ => {
            let s = Search::parse(params, &["_id", "patient", "encounter", "category"])?;
            let (id, patient, visit) = (
                s.id("_id", "DiagnosticReport")?,
                s.id("patient", "Patient")?,
                s.id("encounter", "Encounter")?,
            );
            if id.is_none() && patient.is_none() && visit.is_none() {
                return Err(FhirFailure::invalid(
                    "search reports by patient or encounter",
                ));
            }
            let category = match s.get("category").map(|c| c.rsplit('|').next().unwrap_or(c)) {
                None => None,
                Some("LAB") => Some("laboratory"),
                Some("RAD") => Some("radiology"),
                Some(_) => Some("none"),
            };
            let rows = repo::reports(
                &mut tx,
                f,
                patient,
                visit,
                id,
                category,
                s.count + 1,
                s.offset,
            )
            .await?;
            (s, rows.iter().map(report).collect(), patient)
        }
    };
    drop(tx);
    let returned = items.len().min(search.count as usize);
    record(
        app,
        meta,
        client,
        kind,
        patient_id,
        json!(search.params),
        returned,
    )
    .await?;
    Ok(bundle(&base, kind, &search, items))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identifiers_pick_their_column() {
        assert_eq!(
            identifier("3201010101900001").unwrap(),
            (Some("3201010101900001".into()), None, None)
        );
        assert_eq!(
            identifier("00-12-48-35").unwrap().1.as_deref(),
            Some("00-12-48-35")
        );
        assert_eq!(
            identifier(&format!("{IHS_SYSTEM}|P0001"))
                .unwrap()
                .2
                .as_deref(),
            Some("P0001")
        );
        assert!(identifier("http://other.example|1").is_err());
        assert!(identifier(&format!("{NIK_SYSTEM}|")).is_err());
    }

    #[test]
    fn numbers_lose_trailing_zeros() {
        assert_eq!(num(Decimal::new(13_5000, 4)), json!(13.5));
        assert_eq!(num(Decimal::new(140_0000, 4)), json!(140));
    }
}
