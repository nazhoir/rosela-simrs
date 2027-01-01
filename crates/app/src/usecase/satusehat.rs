// SPDX-License-Identifier: AGPL-3.0-or-later
//! Sends finished outpatient visits to SATUSEHAT.
//!
//! Finishing a visit queues it in the same transaction (outbox kind
//! `satusehat.encounter`) when the facility turned SATUSEHAT on. The worker
//! then resolves the patient and the practitioner to their SATUSEHAT ids by
//! NIK, keeps those ids, and posts one transaction bundle (see
//! [`crate::fhir`]). Each visit is sent once; entries corrected later are
//! not sent again. Reports and other follow-ups wait for the visit: see
//! [`queue_report`] and [`super::followup`].

use super::{audit_for, followup, lookup, secrets, validate};
use crate::dto::{
    ConnectionCheck, LocationInput, SatusehatLocation, SatusehatSettings, SatusehatSettingsInput,
    Submission,
};
use crate::fhir;
use crate::state::Tx;
use crate::usecase::outbox::Outcome;
use crate::{App, AppError, AppResult, RequestMeta};
use anyhow::Context as _;
use rosela_auth::authz::Principal;
use rosela_db::repo::satusehat::{self as repo, SettingRow};
use rosela_db::repo::visit as visits;
use rosela_db::repo::{core, emr, patient, pharmacy};
use rosela_domain::emr::PrescriptionStatus;
use rosela_domain::ids::FacilityId;
use rosela_domain::integration::{
    ReportKind, SatusehatEnvironment, SubmissionProblem, SubmissionStatus,
};
use rosela_domain::permission::codes;
use rosela_integrations::satusehat::{self as client, Client, Environment, SatusehatConfig};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};
use uuid::Uuid;

/// Outbox kind of a visit to send.
pub const KIND: &str = "satusehat.encounter";

/// Outbox kind of a laboratory or radiology report to send.
pub const REPORT_KIND: &str = "satusehat.diagnostic_report";

fn secret_aad(facility: Uuid) -> Vec<u8> {
    let mut aad = b"satusehat:".to_vec();
    aad.extend_from_slice(facility.as_bytes());
    aad
}

pub async fn settings(app: &App, p: &Principal, facility: Uuid) -> AppResult<SatusehatSettings> {
    p.require(FacilityId(facility), codes::SATUSEHAT_READ)?;
    let mut tx = app.facility_tx(facility).await?;
    let s = repo::get_setting(&mut tx, facility).await?;
    let locations = repo::list_locations(&mut tx, facility)
        .await?
        .into_iter()
        .map(|l| SatusehatLocation {
            unit_id: l.unit_id,
            unit_name: l.unit_name,
            location_id: l.location_id,
        })
        .collect();
    Ok(match s {
        Some(s) => SatusehatSettings {
            configured: true,
            enabled: s.enabled,
            environment: SatusehatEnvironment::parse(&s.environment),
            auth_url: s.auth_url,
            base_url: s.base_url,
            organization_id: s.organization_id,
            client_id: s.client_id,
            has_secret: !s.client_secret.is_empty(),
            extended: s.extended,
            updated_at: Some(s.updated_at),
            locations,
        },
        None => SatusehatSettings {
            configured: false,
            enabled: false,
            environment: None,
            auth_url: String::new(),
            base_url: String::new(),
            organization_id: String::new(),
            client_id: String::new(),
            has_secret: false,
            extended: false,
            updated_at: None,
            locations,
        },
    })
}

pub async fn save_settings(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    input: &SatusehatSettingsInput,
) -> AppResult<SatusehatSettings> {
    p.require(FacilityId(facility), codes::SATUSEHAT_MANAGE)?;
    let auth_url = validate::required("auth_url", &input.auth_url, 300)?;
    let base_url = validate::required("base_url", &input.base_url, 300)?;
    for (field, url) in [("auth_url", &auth_url), ("base_url", &base_url)] {
        client::check_url(url).map_err(|_| AppError::invalid(field, "satusehat.url_invalid"))?;
    }
    let organization_id = validate::required("organization_id", &input.organization_id, 100)?;
    let client_id = validate::required("client_id", &input.client_id, 200)?;
    let mut tx = app.facility_tx(facility).await?;
    let old = repo::get_setting(&mut tx, facility).await?;
    let client_secret = secrets::seal_or_keep(
        app,
        &secret_aad(facility),
        "client_secret",
        input.client_secret.as_deref(),
        secrets::MAX_LEN,
        old.as_ref().map(|o| &o.client_secret),
    )?;
    repo::save_setting(
        &mut tx,
        &SettingRow {
            facility_id: facility,
            enabled: input.enabled,
            environment: input.environment.as_str().into(),
            auth_url,
            base_url,
            organization_id,
            client_id,
            client_secret,
            extended: input.extended,
            updated_at: time::OffsetDateTime::now_utc(),
        },
        p.user_id.0,
    )
    .await?;
    let mut r = audit_for(
        meta,
        p,
        facility,
        "integration.satusehat.configure",
        "facility",
        facility,
    );
    r.details = serde_json::json!({
        "enabled": input.enabled,
        "extended": input.extended,
        "environment": input.environment.as_str(),
        "secret_changed": secrets::given(input.client_secret.as_deref()),
    });
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    tx.commit().await?;
    settings(app, p, facility).await
}

pub async fn set_location(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    unit_id: Uuid,
    input: &LocationInput,
) -> AppResult<SatusehatLocation> {
    p.require(FacilityId(facility), codes::SATUSEHAT_MANAGE)?;
    let location = validate::optional("location_id", input.location_id.as_deref(), 100)?;
    let mut tx = app.facility_tx(facility).await?;
    let unit = core::get_unit(&mut tx, facility, unit_id)
        .await?
        .filter(|u| matches!(u.kind.as_str(), "outpatient" | "emergency" | "inpatient"))
        .ok_or(AppError::NotFound("core.unit_not_found"))?;
    repo::set_location(&mut tx, facility, unit_id, location.as_deref()).await?;
    let r = audit_for(
        meta,
        p,
        facility,
        "integration.satusehat.location",
        "unit",
        unit_id,
    );
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    tx.commit().await?;
    Ok(SatusehatLocation {
        unit_id,
        unit_name: unit.name,
        location_id: location,
    })
}

fn config_of(app: &App, s: &SettingRow) -> AppResult<SatusehatConfig> {
    let secret = app
        .cipher
        .decrypt(&s.client_secret, &secret_aad(s.facility_id))
        .map_err(|_| AppError::Conflict("satusehat.secret_unreadable"))?;
    Ok(SatusehatConfig {
        environment: match SatusehatEnvironment::parse(&s.environment) {
            Some(SatusehatEnvironment::Production) => Environment::Production,
            Some(SatusehatEnvironment::Staging) => Environment::Staging,
            _ => Environment::Development,
        },
        auth_url: s.auth_url.clone(),
        base_url: s.base_url.clone(),
        organization_id: s.organization_id.clone(),
        client_id: s.client_id.clone(),
        client_secret: String::from_utf8(secret)
            .map_err(|_| AppError::Conflict("satusehat.secret_unreadable"))?,
    })
}

fn problem_of(e: &client::Error) -> SubmissionProblem {
    match e {
        client::Error::Unauthorized => SubmissionProblem::Unauthorized,
        client::Error::Network(_) => SubmissionProblem::Unreachable,
        client::Error::Status { status, .. } if *status == 429 || *status >= 500 => {
            SubmissionProblem::Unreachable
        }
        client::Error::Config(_) => SubmissionProblem::NotConfigured,
        client::Error::Status { .. } | client::Error::Decode(_) => SubmissionProblem::Rejected,
    }
}

/// One client per facility, kept between messages, so that its access token
/// and connections are used again.
#[derive(Clone, Default)]
pub struct Clients(Arc<Mutex<HashMap<Uuid, Connected>>>);

struct Connected {
    config: SatusehatConfig,
    client: Arc<Client>,
}

impl Clients {
    /// The facility's client; a new one when the settings changed.
    fn get(&self, facility: Uuid, config: &SatusehatConfig) -> Result<Arc<Client>, client::Error> {
        let mut clients = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(c) = clients.get(&facility)
            && c.config == *config
        {
            return Ok(c.client.clone());
        }
        let client = Arc::new(Client::new(config)?);
        let connected = Connected {
            config: config.clone(),
            client: client.clone(),
        };
        clients.insert(facility, connected);
        Ok(client)
    }
}

/// Asks SATUSEHAT for a token with the stored settings.
pub async fn check_connection(
    app: &App,
    p: &Principal,
    facility: Uuid,
) -> AppResult<ConnectionCheck> {
    p.require(FacilityId(facility), codes::SATUSEHAT_MANAGE)?;
    let mut tx = app.facility_tx(facility).await?;
    let s = repo::get_setting(&mut tx, facility)
        .await?
        .ok_or(AppError::Conflict("satusehat.not_configured"))?;
    tx.commit().await?;
    let config = config_of(app, &s)?;
    let result = match Client::new(&config) {
        Ok(c) => c.token().await.map(|_| ()),
        Err(e) => Err(e),
    };
    Ok(match result {
        Ok(()) => ConnectionCheck {
            ok: true,
            problem: None,
            detail: None,
        },
        Err(e) => ConnectionCheck {
            ok: false,
            problem: Some(problem_of(&e)),
            detail: Some(e.to_string()),
        },
    })
}

/// Queues a finished visit in the caller's transaction, when the facility
/// turned SATUSEHAT on.
pub(crate) async fn queue_visit(tx: &mut Tx, facility: Uuid, visit_id: Uuid) -> AppResult<()> {
    let on = repo::get_setting(tx, facility)
        .await?
        .is_some_and(|s| s.enabled);
    if on {
        repo::queue(tx, facility, visit_id).await?;
        crate::usecase::outbox::enqueue(
            tx,
            Some(facility),
            KIND,
            &serde_json::json!({ "visit_id": visit_id }),
        )
        .await?;
    }
    Ok(())
}

/// Sends a visit again after a problem was fixed.
pub async fn resend(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    visit_id: Uuid,
) -> AppResult<()> {
    p.require(FacilityId(facility), codes::SATUSEHAT_MANAGE)?;
    let mut tx = app.facility_tx(facility).await?;
    let s = repo::get_submission(&mut tx, facility, visit_id)
        .await?
        .ok_or(AppError::NotFound("satusehat.submission_not_found"))?;
    if s.status == SubmissionStatus::Sent.as_str() {
        return Err(AppError::Conflict("satusehat.already_sent"));
    }
    repo::queue(&mut tx, facility, visit_id).await?;
    crate::usecase::outbox::enqueue(
        &mut tx,
        Some(facility),
        KIND,
        &serde_json::json!({ "visit_id": visit_id }),
    )
    .await?;
    let r = audit_for(
        meta,
        p,
        facility,
        "integration.satusehat.resend",
        "visit",
        visit_id,
    );
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    tx.commit().await?;
    Ok(())
}

pub async fn list_day(
    app: &App,
    p: &Principal,
    facility: Uuid,
    date: Option<time::Date>,
) -> AppResult<Vec<Submission>> {
    p.require(FacilityId(facility), codes::SATUSEHAT_READ)?;
    let mut tx = app.facility_tx(facility).await?;
    let day = lookup::day_or_today(&mut tx, facility, date).await?;
    Ok(repo::list_day(&mut tx, facility, day)
        .await?
        .into_iter()
        .map(|s| Submission {
            visit_id: s.visit_id,
            status: SubmissionStatus::parse(&s.status).unwrap_or(SubmissionStatus::Queued),
            attempts: s.attempts,
            encounter_id: s.encounter_id,
            problem: s.problem.as_deref().and_then(SubmissionProblem::parse),
            detail: s.detail,
            mrn: s.mrn,
            patient_name: s.patient_name,
            unit_name: s.unit_name,
            queue_code: s.queue_code,
            queued_at: s.queued_at,
            sent_at: s.sent_at,
        })
        .collect())
}

/// What the sender needs, read in one short transaction.
struct Loaded {
    config: SatusehatConfig,
    visit: fhir::Visit,
    patient_id: Uuid,
    patient_nik: Option<String>,
    employee_id: Uuid,
    employee_nik: Option<String>,
}

enum Prep {
    Ready(Box<Loaded>),
    Stop(&'static str, SubmissionProblem),
    Nothing,
}

/// The diagnoses of a visit, the primary one first.
async fn diagnoses_of(
    tx: &mut Tx,
    facility: Uuid,
    visit_id: Uuid,
) -> AppResult<Vec<fhir::Diagnosis>> {
    let mut diagnoses: Vec<fhir::Diagnosis> = emr::diagnoses_of_visit(tx, facility, visit_id)
        .await?
        .into_iter()
        .filter(|d| d.removed_at.is_none())
        .map(|d| fhir::Diagnosis {
            primary: d.kind == "primary",
            code: d.code,
            display: d.display,
        })
        .collect();
    diagnoses.sort_by_key(|d| !d.primary);
    Ok(diagnoses)
}

fn vitals_of(x: emr::VitalSignRow) -> fhir::Vitals {
    fhir::Vitals {
        recorded_at: Some(x.recorded_at),
        systolic: x.systolic,
        diastolic: x.diastolic,
        pulse: x.pulse,
        respiratory_rate: x.respiratory_rate,
        temperature: x.temperature,
        oxygen_saturation: x.oxygen_saturation,
        weight: x.weight,
        height: x.height,
    }
}

/// The prescribed drugs that have a KFA code.
async fn medications_of(
    tx: &mut Tx,
    facility: Uuid,
    visit_id: Uuid,
) -> AppResult<Vec<fhir::Medication>> {
    let mut medications = Vec::new();
    let Some(rx) = emr::prescription_of_visit(tx, facility, visit_id)
        .await?
        .filter(|rx| {
            rx.status != PrescriptionStatus::Draft.as_str()
                && rx.status != PrescriptionStatus::Cancelled.as_str()
        })
    else {
        return Ok(medications);
    };
    for item in emr::items_of(tx, facility, rx.id).await? {
        if let Some(d) = pharmacy::get_drug(tx, facility, item.drug_id).await?
            && let Some(kfa) = d.kfa_code
        {
            medications.push(fhir::Medication {
                kfa_code: kfa,
                name: item.drug_name,
                dose: item.dose,
                frequency: item.frequency,
                quantity: item.quantity,
                unit: d.unit,
            });
        }
    }
    Ok(medications)
}

/// The Encounter class of a visit and how it ended.
async fn class_of(
    tx: &mut Tx,
    facility: Uuid,
    visit_id: Uuid,
) -> AppResult<(fhir::EncounterClass, Option<(&'static str, &'static str)>)> {
    let emergency = rosela_db::repo::emergency::get_arrival(tx, facility, visit_id).await?;
    let admission = rosela_db::repo::inpatient::get_admission(tx, facility, visit_id).await?;
    Ok(match (emergency, admission) {
        (_, Some(a)) => (
            fhir::EncounterClass::Inpatient,
            a.discharge_kind
                .as_deref()
                .and_then(rosela_domain::inpatient::DischargeKind::parse)
                .map(|k| k.hl7()),
        ),
        (Some(e), None) => (
            fhir::EncounterClass::Emergency,
            e.disposition
                .as_deref()
                .and_then(rosela_domain::emergency::Disposition::parse)
                .map(|d| d.hl7()),
        ),
        (None, None) => (fhir::EncounterClass::Ambulatory, None),
    })
}

async fn load(app: &App, tx: &mut Tx, facility: Uuid, visit_id: Uuid) -> AppResult<Prep> {
    let Some(setting) = repo::get_setting(tx, facility).await?.filter(|s| s.enabled) else {
        return Ok(Prep::Stop("skipped", SubmissionProblem::NotConfigured));
    };
    match repo::get_submission(tx, facility, visit_id).await? {
        Some(s) if s.status == SubmissionStatus::Sent.as_str() => return Ok(Prep::Nothing),
        None => return Ok(Prep::Nothing),
        Some(_) => {}
    }
    let config = config_of(app, &setting)?;
    let v = visits::get(tx, facility, visit_id)
        .await?
        .ok_or(AppError::NotFound("visit.not_found"))?;
    let pat = patient::get(tx, facility, v.patient_id)
        .await?
        .ok_or(AppError::NotFound("patient.not_found"))?;
    if pat.nik.is_none() && pat.ihs_number.is_none() {
        return Ok(Prep::Stop("skipped", SubmissionProblem::PatientWithoutNik));
    }
    let Some(employee) = (match v.practitioner_id {
        Some(id) => core::get_employee(tx, facility, id).await?,
        None => None,
    }) else {
        return Ok(Prep::Stop("failed", SubmissionProblem::PractitionerMissing));
    };
    if employee.nik.is_none() && employee.ihs_number.is_none() {
        return Ok(Prep::Stop("failed", SubmissionProblem::PractitionerMissing));
    }
    let Some(location_id) = repo::location_of(tx, facility, v.unit_id).await? else {
        return Ok(Prep::Stop("failed", SubmissionProblem::LocationMissing));
    };
    let diagnoses = diagnoses_of(tx, facility, visit_id).await?;
    let procedures = emr::procedures_of_visit(tx, facility, visit_id)
        .await?
        .into_iter()
        .filter(|p| p.removed_at.is_none())
        .map(|p| fhir::Procedure {
            code: p.code,
            display: p.display,
        })
        .collect();
    let vitals = emr::vitals_of_visit(tx, facility, visit_id)
        .await?
        .into_iter()
        .next()
        .map(vitals_of);
    let medications = medications_of(tx, facility, visit_id).await?;
    let (class, discharge_disposition) = class_of(tx, facility, visit_id).await?;
    let finished_at = v.finished_at.unwrap_or_else(time::OffsetDateTime::now_utc);
    let started_at = v.exam_started_at.unwrap_or(finished_at);
    Ok(Prep::Ready(Box::new(Loaded {
        visit: fhir::Visit {
            visit_id,
            organization_id: config.organization_id.clone(),
            patient_ihs: pat.ihs_number.clone().unwrap_or_default(),
            patient_name: pat.full_name,
            practitioner_ihs: employee.ihs_number.clone().unwrap_or_default(),
            practitioner_name: employee.full_name,
            location_id,
            unit_name: v.unit_name,
            arrived_at: v.registered_at,
            started_at,
            finished_at,
            diagnoses,
            procedures,
            vitals,
            medications,
            class,
            discharge_disposition,
        },
        config,
        patient_id: pat.id,
        patient_nik: pat.nik,
        employee_id: employee.id,
        employee_nik: employee.nik,
    })))
}

async fn record_problem(
    app: &App,
    facility: Uuid,
    visit_id: Uuid,
    status: &str,
    problem: SubmissionProblem,
    detail: Option<&str>,
) -> AppResult<()> {
    let mut tx = app.facility_tx(facility).await?;
    repo::mark_problem(
        &mut tx,
        facility,
        visit_id,
        status,
        problem.as_str(),
        detail,
    )
    .await?;
    tx.commit().await?;
    Ok(())
}

/// Whether a failed message is tried again.
fn after_failure(e: &client::Error, detail: String) -> Outcome {
    if e.is_retryable() {
        Outcome::Retry(detail)
    } else {
        Outcome::Done
    }
}

/// The id SATUSEHAT gave to the resource of this type in a bundle.
fn created_id(created: &[client::Created], resource_type: &str) -> Result<String, client::Error> {
    created
        .iter()
        .find(|r| r.resource_type == resource_type)
        .map(|r| r.id.clone())
        .filter(|id| !id.is_empty())
        .ok_or_else(|| client::Error::Decode(format!("no {resource_type} id in the answer")))
}

/// Sends one visit. Called by the worker for each outbox message; safe to
/// run twice, as a visit already sent is left alone.
pub async fn send(app: &App, facility: Uuid, visit_id: Uuid) -> AppResult<Outcome> {
    let mut tx = app.facility_tx(facility).await?;
    let prep = load(app, &mut tx, facility, visit_id).await?;
    tx.commit().await?;
    let mut loaded = match prep {
        Prep::Nothing => return Ok(Outcome::Done),
        Prep::Stop(status, problem) => {
            record_problem(app, facility, visit_id, status, problem, None).await?;
            return Ok(Outcome::Done);
        }
        Prep::Ready(l) => l,
    };
    let fail = |e: client::Error| async move {
        let problem = problem_of(&e);
        let detail = e.to_string();
        record_problem(app, facility, visit_id, "failed", problem, Some(&detail)).await?;
        Ok::<_, AppError>(after_failure(&e, detail))
    };
    let not_found = |problem| async move {
        record_problem(app, facility, visit_id, "failed", problem, None).await?;
        Ok(Outcome::Done)
    };
    let c = match app.satusehat.get(facility, &loaded.config) {
        Ok(c) => c,
        Err(e) => return fail(e).await,
    };
    // Resolve and keep the SATUSEHAT ids of the patient and practitioner.
    if loaded.visit.patient_ihs.is_empty() {
        let nik = loaded.patient_nik.clone().unwrap_or_default();
        match c.find_patient_by_nik(&nik).await {
            Ok(Some(id)) => {
                let mut tx = app.facility_tx(facility).await?;
                patient::set_ihs_number(&mut tx, facility, loaded.patient_id, &id).await?;
                tx.commit().await?;
                loaded.visit.patient_ihs = id;
            }
            Ok(None) => {
                return not_found(SubmissionProblem::PatientNotFound).await;
            }
            Err(e) => return fail(e).await,
        }
    }
    if loaded.visit.practitioner_ihs.is_empty() {
        let nik = loaded.employee_nik.clone().unwrap_or_default();
        match c.find_practitioner_by_nik(&nik).await {
            Ok(Some(id)) => {
                let mut tx = app.facility_tx(facility).await?;
                repo::set_employee_ihs(&mut tx, facility, loaded.employee_id, &id).await?;
                tx.commit().await?;
                loaded.visit.practitioner_ihs = id;
            }
            Ok(None) => {
                return not_found(SubmissionProblem::PractitionerNotFound).await;
            }
            Err(e) => return fail(e).await,
        }
    }
    let bundle = fhir::bundle(&loaded.visit);
    let created = match c.post_bundle(&bundle).await {
        Ok(created) => created,
        Err(e) => return fail(e).await,
    };
    let encounter = match created_id(&created, "Encounter") {
        Ok(id) => id,
        Err(e) => return fail(e).await,
    };
    let mut tx = app.facility_tx(facility).await?;
    repo::mark_sent(
        &mut tx,
        facility,
        visit_id,
        &encounter,
        &serde_json::to_value(&created).unwrap_or_default(),
    )
    .await?;
    let v = visits::get(&mut tx, facility, visit_id)
        .await?
        .ok_or(AppError::NotFound("visit.not_found"))?;
    followup::after_visit(&mut tx, facility, &v).await?;
    tx.commit().await?;
    Ok(Outcome::Done)
}

// ----- diagnostic reports ------------------------------------------------------------

/// Queues a report or another follow-up of a visit in the caller's
/// transaction, when the facility turned SATUSEHAT on. A correction queues
/// it again as a corrected report. It is sent right away when the visit's
/// Encounter is known there, else as soon as the visit is sent: a stay may
/// end weeks after its first laboratory report.
pub(crate) async fn queue_report(
    tx: &mut Tx,
    facility: Uuid,
    kind: &str,
    order_id: Uuid,
    visit_id: Uuid,
    corrected: bool,
) -> AppResult<()> {
    let on = repo::get_setting(tx, facility)
        .await?
        .is_some_and(|s| s.enabled);
    if on {
        repo::queue_report(tx, facility, kind, order_id, visit_id).await?;
        if repo::visit_was_sent(tx, facility, visit_id).await? {
            enqueue_report(tx, facility, kind, order_id, corrected).await?;
        }
    }
    Ok(())
}

pub(crate) async fn enqueue_report(
    tx: &mut Tx,
    facility: Uuid,
    kind: &str,
    order_id: Uuid,
    corrected: bool,
) -> AppResult<()> {
    crate::usecase::outbox::enqueue(
        tx,
        Some(facility),
        REPORT_KIND,
        &serde_json::json!({ "kind": kind, "order_id": order_id, "corrected": corrected }),
    )
    .await?;
    Ok(())
}

/// The SNOMED CT specimen type of a laboratory specimen.
fn specimen_code(s: rosela_domain::lab::Specimen) -> (&'static str, &'static str) {
    use rosela_domain::lab::Specimen;
    match s {
        Specimen::WholeBlood => ("119297000", "Blood specimen"),
        Specimen::Serum => ("119364003", "Serum specimen"),
        Specimen::Plasma => ("119361006", "Plasma specimen"),
        Specimen::Urine => ("122575003", "Urine specimen"),
        Specimen::Stool => ("119339001", "Stool specimen"),
        Specimen::Sputum => ("119334006", "Sputum specimen"),
        Specimen::Swab => ("257261003", "Swab"),
        Specimen::Csf => ("258450006", "Cerebrospinal fluid sample"),
        Specimen::Other => ("123038009", "Specimen"),
    }
}

/// What a report carries, besides the ids resolved through the visit.
pub(crate) struct ReportContent {
    pub category: &'static str,
    pub order_number: String,
    pub ordered_at: time::OffsetDateTime,
    pub collected_at: Option<time::OffsetDateTime>,
    pub issued_at: time::OffsetDateTime,
    pub specimen: Option<(&'static str, &'static str)>,
    pub items: Vec<fhir::ReportItem>,
    pub conclusion: Option<String>,
}

async fn lab_content(
    tx: &mut Tx,
    facility: Uuid,
    order_id: Uuid,
) -> AppResult<Option<ReportContent>> {
    use rosela_db::repo::lab;
    use rosela_domain::lab::{ResultFlag, Specimen};
    let Some(o) = lab::orders(tx, facility, None, None, Some(order_id), None)
        .await?
        .into_iter()
        .next()
        .filter(|o| o.status == "validated")
    else {
        return Ok(None);
    };
    let items = lab::items_of(tx, facility, order_id).await?;
    let results = lab::results_of(tx, facility, order_id).await?;
    let specimen = items
        .first()
        .and_then(|i| Specimen::parse(&i.specimen))
        .map(specimen_code);
    let mut out = Vec::new();
    for i in &items {
        let Some(r) = results.iter().find(|r| r.order_item_id == i.id) else {
            continue;
        };
        out.push(fhir::ReportItem {
            loinc: i.loinc_code.clone(),
            name: i.test_name.clone(),
            value: match (&r.value_numeric, &r.value_text) {
                (Some(v), _) => fhir::ReportValue::Quantity(*v, i.unit.clone()),
                (None, t) => fhir::ReportValue::Text(t.clone().unwrap_or_default()),
            },
            interpretation: ResultFlag::parse(&r.flag).map(ResultFlag::hl7),
            reference: crate::usecase::lab::reference_of(i),
        });
    }
    Ok(Some(ReportContent {
        category: "LAB",
        order_number: o.number,
        ordered_at: o.ordered_at,
        collected_at: o.collected_at,
        issued_at: o.validated_at.unwrap_or_else(time::OffsetDateTime::now_utc),
        specimen,
        items: out,
        conclusion: o.conclusion,
    }))
}

async fn radiology_content(
    tx: &mut Tx,
    facility: Uuid,
    order_id: Uuid,
) -> AppResult<Option<ReportContent>> {
    use rosela_db::repo::radiology;
    let Some(o) = radiology::orders(tx, facility, None, None, Some(order_id), None)
        .await?
        .into_iter()
        .next()
        .filter(|o| o.status == "reported")
    else {
        return Ok(None);
    };
    let Some(r) = radiology::reports_of(tx, facility, &[order_id])
        .await?
        .into_iter()
        .next()
    else {
        return Ok(None);
    };
    Ok(Some(ReportContent {
        category: "RAD",
        order_number: o.number,
        ordered_at: o.ordered_at,
        collected_at: o.performed_at,
        issued_at: r.reported_at,
        specimen: None,
        items: vec![fhir::ReportItem {
            loinc: o.loinc_code,
            name: o.exam_name,
            value: fhir::ReportValue::Text(r.findings),
            interpretation: None,
            reference: None,
        }],
        conclusion: Some(r.impression),
    }))
}

/// A released report of anatomical pathology or microbiology, in words.
async fn study_content(
    tx: &mut Tx,
    facility: Uuid,
    order_id: Uuid,
) -> AppResult<Option<ReportContent>> {
    use rosela_db::repo::lab_study;
    use rosela_domain::lab_study::{Findings, Growth, Susceptibility};
    let filter = lab_study::StudyFilter {
        id: Some(order_id),
        ..Default::default()
    };
    let Some(s) = lab_study::studies(tx, facility, filter)
        .await?
        .into_iter()
        .next()
        .filter(|s| s.status == "reported")
    else {
        return Ok(None);
    };
    let Some(r) = lab_study::reports_of(tx, facility, &[order_id])
        .await?
        .into_iter()
        .find(|r| r.released_at.is_some())
    else {
        return Ok(None);
    };
    let findings: Findings =
        serde_json::from_value(r.findings).context("findings of a stored study")?;
    let item = |name: &str, text: String| fhir::ReportItem {
        loinc: None,
        name: format!("{}: {name}", s.exam_name),
        value: fhir::ReportValue::Text(text),
        interpretation: None,
        reference: None,
    };
    let mut items = Vec::new();
    let category = match findings {
        Findings::Pathology {
            macroscopic,
            microscopic,
            stains,
        } => {
            items.push(item("Makroskopik", macroscopic));
            items.push(item("Mikroskopik", microscopic));
            items.extend(stains.map(|t| item("Pewarnaan khusus", t)));
            "SP"
        }
        Findings::Microbiology {
            microscopy,
            growth,
            isolates,
        } => {
            items.extend(microscopy.map(|t| item("Mikroskopis", t)));
            let growth = match growth {
                Growth::Pending => "Masih dalam pengeraman",
                Growth::NoGrowth => "Tidak ada pertumbuhan",
                Growth::Growth => "Ada pertumbuhan",
                Growth::Contaminated => "Flora normal atau kontaminasi",
            };
            items.push(item("Biakan", growth.into()));
            for i in isolates {
                let mut text = i.organism;
                for extra in [i.quantity, i.resistance].into_iter().flatten() {
                    text.push_str(&format!(", {extra}"));
                }
                let tested: Vec<String> = i
                    .antibiotics
                    .iter()
                    .map(|a| {
                        let letter = match a.result {
                            Susceptibility::Susceptible => "S",
                            Susceptibility::Intermediate => "I",
                            Susceptibility::Resistant => "R",
                        };
                        format!("{} {letter}", a.antibiotic)
                    })
                    .collect();
                if !tested.is_empty() {
                    text.push_str(&format!(". Uji kepekaan: {}", tested.join(", ")));
                }
                items.push(item("Isolat", text));
            }
            "MB"
        }
    };
    Ok(Some(ReportContent {
        category,
        order_number: s.number,
        ordered_at: s.ordered_at,
        collected_at: s.received_at,
        issued_at: r.released_at.unwrap_or(r.written_at),
        specimen: Some(("123038009", "Specimen")),
        items,
        conclusion: r.conclusion,
    }))
}

/// Loads the content of a report by kind.
pub(crate) async fn report_content(
    tx: &mut Tx,
    facility: Uuid,
    kind: &str,
    order_id: Uuid,
) -> AppResult<Option<ReportContent>> {
    match kind {
        "laboratory" => lab_content(tx, facility, order_id).await,
        "radiology" => radiology_content(tx, facility, order_id).await,
        "microbiology" | "pathology" => study_content(tx, facility, order_id).await,
        _ => Ok(None),
    }
}

async fn report_problem(
    app: &App,
    facility: Uuid,
    (kind, order_id): (&str, Uuid),
    status: &str,
    problem: SubmissionProblem,
    detail: Option<&str>,
) -> AppResult<()> {
    let mut tx = app.facility_tx(facility).await?;
    repo::mark_report_problem(
        &mut tx,
        facility,
        kind,
        order_id,
        status,
        problem.as_str(),
        detail,
    )
    .await?;
    tx.commit().await?;
    Ok(())
}

/// Sends one report or follow-up. Left alone while the visit's Encounter is
/// not in SATUSEHAT yet: sending the visit queues it again; safe to run twice, as a report already sent is left alone.
pub async fn send_report(
    app: &App,
    facility: Uuid,
    kind: &str,
    order_id: Uuid,
    corrected: bool,
) -> AppResult<Outcome> {
    let Some(kind) = ReportKind::parse(kind) else {
        return Ok(Outcome::Done);
    };
    let key = (kind.as_str(), order_id);
    let stop = |status, problem| async move {
        report_problem(app, facility, key, status, problem, None).await?;
        Ok(Outcome::Done)
    };
    let mut tx = app.facility_tx(facility).await?;
    let Some(report) = repo::get_report(&mut tx, facility, key.0, order_id).await? else {
        return Ok(Outcome::Done);
    };
    if report.status == SubmissionStatus::Sent.as_str() {
        return Ok(Outcome::Done);
    }
    let Some(setting) = repo::get_setting(&mut tx, facility)
        .await?
        .filter(|s| s.enabled)
    else {
        drop(tx);
        return stop("skipped", SubmissionProblem::NotConfigured).await;
    };
    let encounter = repo::get_submission(&mut tx, facility, report.visit_id)
        .await?
        .and_then(|s| s.encounter_id);
    let Some(encounter_id) = encounter else {
        return Ok(Outcome::Done);
    };
    let config = config_of(app, &setting)?;
    let v = visits::get(&mut tx, facility, report.visit_id)
        .await?
        .ok_or(AppError::NotFound("visit.not_found"))?;
    let pat = patient::get(&mut tx, facility, v.patient_id)
        .await?
        .ok_or(AppError::NotFound("patient.not_found"))?;
    let practitioner = match v.practitioner_id {
        Some(id) => core::get_employee(&mut tx, facility, id)
            .await?
            .and_then(|e| e.ihs_number),
        None => None,
    };
    let (Some(patient_ihs), Some(practitioner_ihs)) = (pat.ihs_number, practitioner) else {
        drop(tx);
        // The Encounter was sent, so both were resolved then; a gap here
        // means the ids were cleared since.
        return stop("failed", SubmissionProblem::PatientNotFound).await;
    };
    let bundle = if let Some(content) = report_content(&mut tx, facility, key.0, order_id).await? {
        fhir::report_bundle(&fhir::Report {
            category: content.category,
            order_number: content.order_number,
            encounter_id,
            organization_id: config.organization_id.clone(),
            patient_ihs,
            practitioner_ihs,
            ordered_at: content.ordered_at,
            collected_at: content.collected_at,
            issued_at: content.issued_at,
            specimen: content.specimen,
            items: content.items,
            conclusion: content.conclusion,
            corrected,
        })
    } else {
        let (class, _) = class_of(&mut tx, facility, v.id).await?;
        let context = followup::context(
            &v,
            class,
            encounter_id,
            config.organization_id.clone(),
            (patient_ihs, practitioner_ihs),
        );
        match followup::content(&mut tx, facility, &v, kind, order_id, &context).await? {
            followup::Content::Bundle(b) => b,
            followup::Content::Nothing => {
                repo::drop_report(&mut tx, facility, key.0, order_id).await?;
                tx.commit().await?;
                return Ok(Outcome::Done);
            }
            followup::Content::Missing(problem) => {
                drop(tx);
                return stop("failed", problem).await;
            }
        }
    };
    tx.commit().await?;
    let fail = |e: client::Error| async move {
        let problem = problem_of(&e);
        let detail = e.to_string();
        report_problem(app, facility, key, "failed", problem, Some(&detail)).await?;
        Ok::<_, AppError>(after_failure(&e, detail))
    };
    let c = match app.satusehat.get(facility, &config) {
        Ok(c) => c,
        Err(e) => return fail(e).await,
    };
    let created = match c.post_bundle(&bundle).await {
        Ok(created) => created,
        Err(e) => return fail(e).await,
    };
    let report_id = match created_id(&created, kind.resource()) {
        Ok(id) => id,
        Err(e) => return fail(e).await,
    };
    let mut tx = app.facility_tx(facility).await?;
    repo::mark_report_sent(
        &mut tx,
        facility,
        key.0,
        order_id,
        &report_id,
        &serde_json::to_value(&created).unwrap_or_default(),
    )
    .await?;
    tx.commit().await?;
    Ok(Outcome::Done)
}
