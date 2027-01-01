// SPDX-License-Identifier: AGPL-3.0-or-later
//! What follows a visit to SATUSEHAT: allergies, assessment, plan, coverage,
//! summary, medicines handed over, immunisations and diets.
//!
//! The parts of a visit are queued once its Encounter is known there; a
//! dispense and an immunisation are also queued when they happen later. Each
//! is a message of its own, so a refusal of one holds back nothing else.

use super::{audit_for, lookup, validate};
use crate::dto::{
    DietTermOption, SatusehatFollowUp, SatusehatTerm, SatusehatTermInput, SatusehatTerms,
};
use crate::fhir::{self, EncounterClass};
use crate::fhir_followup as shape;
use crate::state::Tx;
use crate::usecase::satusehat;
use crate::{App, AppError, AppResult, RequestMeta};
use rosela_auth::authz::Principal;
use rosela_db::repo::satusehat as repo;
use rosela_db::repo::visit::VisitView;
use rosela_db::repo::{bpjs, core, emr, life_event, nutrition, pharmacy};
use rosela_domain::emr::{AllergyCategory, AllergySeverity, PrescriptionStatus, Prognosis};
use rosela_domain::ids::FacilityId;
use rosela_domain::integration::{
    DIET_TERMS, DietTerm, ReportKind, SubmissionProblem, SubmissionStatus, TermKind, diet_term,
};
use rosela_domain::life_event::VaccineProgramme;
use rosela_domain::permission::codes;
use rosela_domain::visit::Payer;
use uuid::Uuid;

/// Practitioner kinds whose notes sum up a visit.
const DOCTORS: [&str; 3] = ["doctor", "specialist", "dentist"];

/// The parts of a visit that go once each.
const OF_THE_VISIT: [ReportKind; 7] = [
    ReportKind::Allergies,
    ReportKind::Impression,
    ReportKind::CarePlan,
    ReportKind::Coverage,
    ReportKind::Summary,
    ReportKind::Diets,
    ReportKind::Statement,
];

/// What became of the content of a follow-up.
pub(crate) enum Content {
    Bundle(serde_json::Value),
    /// A person has to fill something in first.
    Missing(SubmissionProblem),
    /// Nothing (left) to send.
    Nothing,
}

/// Whether the facility sends more than the visit itself.
async fn extended(tx: &mut Tx, facility: Uuid) -> AppResult<bool> {
    Ok(repo::get_setting(tx, facility)
        .await?
        .is_some_and(|s| s.enabled && s.extended))
}

/// Queues everything that belongs to a visit whose Encounter was just sent:
/// what waited for it, and the parts of the visit that have something to
/// say.
pub(crate) async fn after_visit(tx: &mut Tx, facility: Uuid, v: &VisitView) -> AppResult<()> {
    if extended(tx, facility).await? {
        for kind in OF_THE_VISIT {
            if has_content(tx, facility, v, kind).await? {
                repo::queue_report(tx, facility, kind.as_str(), v.id, v.id).await?;
            }
        }
        for i in given_here(tx, facility, v).await? {
            let kind = ReportKind::Immunization.as_str();
            repo::queue_report(tx, facility, kind, i.id, v.id).await?;
        }
    }
    for (kind, order_id) in repo::queued_reports(tx, facility, v.id).await? {
        satusehat::enqueue_report(tx, facility, &kind, order_id, false).await?;
    }
    Ok(())
}

/// Queues the drugs just handed over, with the review before it and how the
/// patient takes them.
pub(crate) async fn dispensed(
    tx: &mut Tx,
    facility: Uuid,
    prescription_id: Uuid,
    visit_id: Uuid,
) -> AppResult<()> {
    if extended(tx, facility).await? {
        for kind in [
            ReportKind::Review,
            ReportKind::Dispense,
            ReportKind::Statement,
        ] {
            let kind = kind.as_str();
            satusehat::queue_report(tx, facility, kind, prescription_id, visit_id, false).await?;
        }
    }
    Ok(())
}

/// Queues an immunisation given during a visit of that day.
pub(crate) async fn immunized(
    tx: &mut Tx,
    facility: Uuid,
    patient_id: Uuid,
    day: time::Date,
    id: Uuid,
) -> AppResult<()> {
    if extended(tx, facility).await?
        && let Some(visit_id) = repo::sent_visit_of_day(tx, facility, patient_id, day).await?
    {
        let kind = ReportKind::Immunization.as_str();
        satusehat::queue_report(tx, facility, kind, id, visit_id, false).await?;
    }
    Ok(())
}

/// The immunisations given here on the day of the visit.
async fn given_here(
    tx: &mut Tx,
    facility: Uuid,
    v: &VisitView,
) -> AppResult<Vec<life_event::ImmunizationRow>> {
    Ok(life_event::immunizations(tx, facility, v.patient_id)
        .await?
        .into_iter()
        .filter(|i| !i.elsewhere && i.given_on == v.visit_date)
        .collect())
}

/// The allergies recorded during the visit whose kind is known.
async fn allergies(tx: &mut Tx, facility: Uuid, v: &VisitView) -> AppResult<Vec<shape::Allergy>> {
    Ok(emr::allergies_of(tx, facility, v.patient_id)
        .await?
        .into_iter()
        .filter(|a| {
            a.recorded_at >= v.registered_at && v.finished_at.is_none_or(|t| a.recorded_at <= t)
        })
        .filter_map(|a| {
            Some(shape::Allergy {
                id: a.id,
                category: a.category.as_deref().and_then(AllergyCategory::parse)?,
                substance: a.substance,
                reaction: a.reaction,
                severity: a.severity.as_deref().and_then(AllergySeverity::parse),
                recorded_at: a.recorded_at,
            })
        })
        .collect())
}

/// The last note a doctor signed on the visit that was not corrected since.
async fn doctors_note(
    tx: &mut Tx,
    facility: Uuid,
    visit_id: Uuid,
) -> AppResult<Option<shape::Note>> {
    // No viewer: only signed notes are wanted.
    Ok(emr::notes_of_visit(tx, facility, visit_id, Uuid::nil())
        .await?
        .into_iter()
        .rev()
        .find(|n| {
            n.replaced_by.is_none()
                && n.author_profession
                    .as_deref()
                    .is_some_and(|p| DOCTORS.contains(&p))
        })
        .and_then(|n| {
            Some(shape::Note {
                id: n.id,
                signed_at: n.signed_at?,
                subjective: n.subjective,
                objective: n.objective,
                assessment: n.assessment,
                plan: n.plan,
                prognosis: n.prognosis.as_deref().and_then(Prognosis::parse),
            })
        }))
}

/// The diets ordered during a stay that SATUSEHAT has a name for.
async fn diets(tx: &mut Tx, facility: Uuid, visit_id: Uuid) -> AppResult<Vec<shape::Diet>> {
    let terms = repo::terms(tx, facility, TermKind::Diet.as_str()).await?;
    let of = |diet: Uuid| -> Option<&'static DietTerm> {
        let local = diet.to_string();
        terms
            .iter()
            .find(|t| t.local == local)
            .and_then(|t| diet_term(&t.code))
    };
    Ok(nutrition::orders_of(tx, facility, visit_id)
        .await?
        .into_iter()
        .filter_map(|o| {
            Some(shape::Diet {
                id: o.id,
                term: of(o.diet_id)?,
                ordered_at: o.ordered_at,
                restrictions: o.restrictions,
            })
        })
        .collect())
}

async fn has_content(
    tx: &mut Tx,
    facility: Uuid,
    v: &VisitView,
    kind: ReportKind,
) -> AppResult<bool> {
    Ok(match kind {
        ReportKind::Allergies => !allergies(tx, facility, v).await?.is_empty(),
        ReportKind::Impression => doctors_note(tx, facility, v.id)
            .await?
            .is_some_and(|n| n.prognosis.is_some()),
        ReportKind::CarePlan => doctors_note(tx, facility, v.id)
            .await?
            .is_some_and(|n| n.plan.is_some()),
        ReportKind::Summary => doctors_note(tx, facility, v.id).await?.is_some(),
        ReportKind::Coverage => true,
        ReportKind::Diets => !diets(tx, facility, v.id).await?.is_empty(),
        ReportKind::Statement => !repo::drugs_given(tx, facility, v.id).await?.is_empty(),
        _ => false,
    })
}

/// The drugs with a KFA code that were handed over for a prescription.
async fn dispense(
    tx: &mut Tx,
    facility: Uuid,
    v: &VisitView,
    prescription_id: Uuid,
) -> AppResult<Option<shape::Dispense>> {
    let Some(d) = pharmacy::dispense_of(tx, facility, prescription_id).await? else {
        return Ok(None);
    };
    let prescribed = emr::items_of(tx, facility, prescription_id).await?;
    let requests = requests_of(tx, facility, v.id, prescription_id, &prescribed).await?;
    let mut items = Vec::new();
    for i in pharmacy::dispense_items_of(tx, facility, d.id).await? {
        if i.quantity.is_zero() {
            continue;
        }
        let Some(drug) = pharmacy::get_drug(tx, facility, i.drug_id).await? else {
            continue;
        };
        let (Some(kfa_code), Some(p)) = (
            drug.kfa_code,
            prescribed.iter().find(|p| p.id == i.prescription_item_id),
        ) else {
            continue;
        };
        items.push(shape::Dispensed {
            id: i.id,
            medication: fhir::Medication {
                kfa_code,
                name: i.drug_name,
                dose: p.dose.clone(),
                frequency: p.frequency.clone(),
                quantity: i.quantity,
                unit: i.unit,
            },
            substituted: p.drug_id != i.drug_id,
            request_id: requests
                .iter()
                .find(|(item, _)| *item == i.prescription_item_id)
                .map(|(_, id)| id.clone()),
        });
    }
    if items.is_empty() {
        return Ok(None);
    }
    Ok(Some(shape::Dispense {
        handed_over_at: d.dispensed_at,
        pharmacist_ihs: ihs_of(tx, facility, d.dispensed_by).await?,
        items,
    }))
}

/// The SATUSEHAT id of the employee behind an account, when it is known.
async fn ihs_of(tx: &mut Tx, facility: Uuid, user: Uuid) -> AppResult<Option<String>> {
    Ok(match emr::employee_of_user(tx, facility, user).await? {
        Some((id, ..)) => core::get_employee(tx, facility, id)
            .await?
            .and_then(|e| e.ihs_number),
        None => None,
    })
}

async fn review(
    tx: &mut Tx,
    facility: Uuid,
    prescription_id: Uuid,
) -> AppResult<Option<shape::Review>> {
    let Some(r) = pharmacy::review_of(tx, facility, prescription_id).await? else {
        return Ok(None);
    };
    Ok(Some(shape::Review {
        id: r.id,
        reviewed_at: r.reviewed_at,
        pharmacist_ihs: ihs_of(tx, facility, r.reviewed_by).await?,
        note: r.note,
    }))
}

/// What the patient takes: the drugs given during a stay, or those handed
/// over to an outpatient, who takes them at home.
async fn taken(
    tx: &mut Tx,
    facility: Uuid,
    v: &VisitView,
    order_id: Uuid,
    class: EncounterClass,
) -> AppResult<Vec<shape::Taken>> {
    if order_id == v.id {
        return Ok(repo::drugs_given(tx, facility, v.id)
            .await?
            .into_iter()
            .map(|g| shape::Taken {
                id: format!("{}-{}", v.id, g.drug_id),
                medication: fhir::Medication {
                    kfa_code: g.kfa_code,
                    name: g.name,
                    dose: g.dose,
                    frequency: g.route,
                    quantity: g.quantity,
                    unit: g.unit,
                },
                from: g.first_at,
                until: Some(g.last_at),
            })
            .collect());
    }
    if class == EncounterClass::Inpatient {
        // Each dose is recorded, so the stay itself says what was taken.
        return Ok(Vec::new());
    }
    Ok(dispense(tx, facility, v, order_id)
        .await?
        .map(|d| {
            d.items
                .into_iter()
                .map(|i| shape::Taken {
                    id: i.id.to_string(),
                    medication: i.medication,
                    from: d.handed_over_at,
                    until: None,
                })
                .collect()
        })
        .unwrap_or_default())
}

/// The MedicationRequest SATUSEHAT made for each prescribed item. They were
/// sent with the visit in the order of the items that have a KFA code; when
/// the counts differ, the list changed since and none is named.
async fn requests_of(
    tx: &mut Tx,
    facility: Uuid,
    visit_id: Uuid,
    prescription_id: Uuid,
    prescribed: &[emr::PrescriptionItemRow],
) -> AppResult<Vec<(Uuid, String)>> {
    let sent = emr::prescription_of_visit(tx, facility, visit_id)
        .await?
        .is_some_and(|rx| {
            rx.id == prescription_id && rx.status != PrescriptionStatus::Cancelled.as_str()
        });
    let Some(submission) = repo::get_submission(tx, facility, visit_id)
        .await?
        .filter(|_| sent)
    else {
        return Ok(Vec::new());
    };
    let ids: Vec<String> = submission
        .resources
        .as_array()
        .into_iter()
        .flatten()
        .filter(|r| r["resource_type"] == "MedicationRequest")
        .filter_map(|r| r["id"].as_str().map(str::to_owned))
        .collect();
    let mut coded = Vec::new();
    for p in prescribed {
        if pharmacy::get_drug(tx, facility, p.drug_id)
            .await?
            .is_some_and(|d| d.kfa_code.is_some())
        {
            coded.push(p.id);
        }
    }
    Ok(if coded.len() == ids.len() {
        coded.into_iter().zip(ids).collect()
    } else {
        Vec::new()
    })
}

async fn immunization(
    tx: &mut Tx,
    facility: Uuid,
    v: &VisitView,
    id: Uuid,
    c: &shape::Context,
) -> AppResult<Content> {
    let Some(i) = life_event::immunizations(tx, facility, v.patient_id)
        .await?
        .into_iter()
        .find(|i| i.id == id && !i.elsewhere)
    else {
        return Ok(Content::Nothing);
    };
    let terms = repo::terms(tx, facility, TermKind::Vaccine.as_str()).await?;
    let Some(term) = terms.into_iter().find(|t| t.local == i.vaccine) else {
        return Ok(Content::Missing(SubmissionProblem::CodeMissing));
    };
    Ok(Content::Bundle(shape::immunization(
        c,
        &shape::Immunization {
            id: i.id,
            vaccine: i.vaccine,
            kfa_code: term.code,
            given_on: i.given_on,
            dose_number: i.dose_number,
            batch_no: i.batch_no,
            expires_on: i.expires_on,
            programme: i.programme.as_deref().and_then(VaccineProgramme::parse),
        },
    )))
}

/// The bundle of a follow-up.
pub(crate) async fn content(
    tx: &mut Tx,
    facility: Uuid,
    v: &VisitView,
    kind: ReportKind,
    order_id: Uuid,
    c: &shape::Context,
) -> AppResult<Content> {
    let bundle = match kind {
        ReportKind::Allergies => {
            let list = allergies(tx, facility, v).await?;
            (!list.is_empty()).then(|| shape::allergies(c, &list))
        }
        ReportKind::Impression => doctors_note(tx, facility, v.id)
            .await?
            .and_then(|n| n.prognosis.map(|p| shape::impression(c, &n, p))),
        ReportKind::CarePlan => doctors_note(tx, facility, v.id)
            .await?
            .and_then(|n| n.plan.as_ref().map(|plan| shape::care_plan(c, &n, plan))),
        ReportKind::Summary => doctors_note(tx, facility, v.id)
            .await?
            .map(|n| shape::summary(c, &n)),
        ReportKind::Coverage => {
            let card = if v.payer == Payer::Bpjs.as_str() {
                match bpjs::active_sep(tx, facility, v.id).await? {
                    Some(sep) => Some(sep.card_number),
                    None => return Ok(Content::Missing(SubmissionProblem::SepMissing)),
                }
            } else {
                None
            };
            Some(shape::coverage(c, card.as_deref()))
        }
        ReportKind::Diets => {
            let list = diets(tx, facility, v.id).await?;
            (!list.is_empty()).then(|| shape::diets(c, &list))
        }
        ReportKind::Dispense => dispense(tx, facility, v, order_id)
            .await?
            .map(|d| shape::dispense(c, &d)),
        ReportKind::Review => review(tx, facility, order_id)
            .await?
            .map(|r| shape::review(c, &r)),
        ReportKind::Statement => {
            let list = taken(tx, facility, v, order_id, c.class).await?;
            (!list.is_empty()).then(|| shape::statements(c, &list))
        }
        ReportKind::Immunization => {
            return immunization(tx, facility, v, order_id, c).await;
        }
        ReportKind::Laboratory
        | ReportKind::Radiology
        | ReportKind::Microbiology
        | ReportKind::Pathology => None,
    };
    Ok(bundle.map_or(Content::Nothing, Content::Bundle))
}

/// Facts about the visit that every follow-up repeats.
pub(crate) fn context(
    v: &VisitView,
    class: EncounterClass,
    encounter_id: String,
    organization_id: String,
    (patient_ihs, practitioner_ihs): (String, String),
) -> shape::Context {
    let finished_at = v.finished_at.unwrap_or_else(time::OffsetDateTime::now_utc);
    shape::Context {
        visit_id: v.id,
        encounter_id,
        organization_id,
        patient_ihs,
        patient_name: v.patient_name.clone(),
        practitioner_ihs,
        practitioner_name: v.practitioner_name.clone().unwrap_or_default(),
        class,
        started_at: v.registered_at,
        finished_at,
    }
}

// ----- what the screen shows ---------------------------------------------------------

/// What followed the visits of a day.
pub async fn list_day(
    app: &App,
    p: &Principal,
    facility: Uuid,
    date: Option<time::Date>,
) -> AppResult<Vec<SatusehatFollowUp>> {
    p.require(FacilityId(facility), codes::SATUSEHAT_READ)?;
    let mut tx = app.facility_tx(facility).await?;
    let day = lookup::day_or_today(&mut tx, facility, date).await?;
    Ok(repo::reports_of_day(&mut tx, facility, day)
        .await?
        .into_iter()
        .filter_map(|r| {
            Some(SatusehatFollowUp {
                order_id: r.order_id,
                kind: ReportKind::parse(&r.kind)?,
                status: SubmissionStatus::parse(&r.status).unwrap_or(SubmissionStatus::Queued),
                attempts: r.attempts,
                problem: r.problem.as_deref().and_then(SubmissionProblem::parse),
                detail: r.detail,
                mrn: r.mrn,
                patient_name: r.patient_name,
                queue_code: r.queue_code,
                visit_sent: r.visit_sent,
                sent_at: r.sent_at,
            })
        })
        .collect())
}

/// Sends a follow-up again after a problem was fixed.
pub async fn resend(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    kind: &str,
    order_id: Uuid,
) -> AppResult<()> {
    p.require(FacilityId(facility), codes::SATUSEHAT_MANAGE)?;
    let mut tx = app.facility_tx(facility).await?;
    let r = repo::get_report(&mut tx, facility, kind, order_id)
        .await?
        .ok_or(AppError::NotFound("satusehat.submission_not_found"))?;
    if r.status == SubmissionStatus::Sent.as_str() {
        return Err(AppError::Conflict("satusehat.already_sent"));
    }
    satusehat::queue_report(&mut tx, facility, kind, order_id, r.visit_id, false).await?;
    let mut a = audit_for(
        meta,
        p,
        facility,
        "integration.satusehat.resend",
        "visit",
        r.visit_id,
    );
    a.details = serde_json::json!({ "kind": kind });
    rosela_db::repo::audit::append(&mut tx, &a).await?;
    tx.commit().await?;
    Ok(())
}

// ----- names here and there ----------------------------------------------------------

/// The vaccines and diets in use here with what SATUSEHAT calls them.
pub async fn terms(app: &App, p: &Principal, facility: Uuid) -> AppResult<SatusehatTerms> {
    p.require(FacilityId(facility), codes::SATUSEHAT_READ)?;
    let mut tx = app.facility_tx(facility).await?;
    let vaccines = repo::terms(&mut tx, facility, TermKind::Vaccine.as_str()).await?;
    let diets = repo::terms(&mut tx, facility, TermKind::Diet.as_str()).await?;
    let code_in = |terms: &[repo::TermRow], local: &str| {
        terms
            .iter()
            .find(|t| t.local == local)
            .map(|t| t.code.clone())
    };
    let mut items: Vec<SatusehatTerm> = life_event::vaccines(&mut tx, facility)
        .await?
        .into_iter()
        .map(|name| SatusehatTerm {
            kind: TermKind::Vaccine,
            code: code_in(&vaccines, &name),
            local: name.clone(),
            name,
        })
        .collect();
    items.extend(
        nutrition::list_diets(&mut tx, facility)
            .await?
            .into_iter()
            .filter(|d| d.is_active)
            .map(|d| {
                let local = d.id.to_string();
                SatusehatTerm {
                    kind: TermKind::Diet,
                    code: code_in(&diets, &local),
                    local,
                    name: d.name,
                }
            }),
    );
    Ok(SatusehatTerms {
        items,
        diets: DIET_TERMS
            .iter()
            .map(|t| DietTermOption {
                code: t.code.into(),
                name: t.name.into(),
            })
            .collect(),
    })
}

pub async fn set_term(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    input: &SatusehatTermInput,
) -> AppResult<()> {
    p.require(FacilityId(facility), codes::SATUSEHAT_MANAGE)?;
    let local = validate::required("local", &input.local, 100)?;
    let code = validate::optional("code", input.code.as_deref(), 30)?;
    if let Some(code) = &code {
        let known = match input.kind {
            TermKind::Diet => diet_term(code).is_some(),
            TermKind::Vaccine => code.len() == 8 && code.bytes().all(|b| b.is_ascii_digit()),
        };
        if !known {
            return Err(AppError::invalid("code", "satusehat.code_unknown"));
        }
    }
    let kind = input.kind.as_str();
    let mut tx = app.facility_tx(facility).await?;
    repo::set_term(
        &mut tx,
        facility,
        kind,
        &local,
        code.as_deref(),
        p.user_id.0,
    )
    .await?;
    let mut r = audit_for(
        meta,
        p,
        facility,
        "integration.satusehat.term",
        "facility",
        facility,
    );
    r.details = serde_json::json!({ "kind": kind, "local": local, "code": code });
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    tx.commit().await?;
    Ok(())
}
