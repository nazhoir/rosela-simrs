// SPDX-License-Identifier: AGPL-3.0-or-later
//! The outpatient examination: the record of a visit, CPPT/SOAP notes,
//! ICD-10 diagnoses, ICD-9-CM procedures, allergies and the prescription.
//!
//! Permenkes 24/2022: opening a record is logged (article 33); a signed
//! entry is only corrected by a new one, by its author, within 2 x 24 hours
//! (article 30); nothing is deleted (article 39).

use super::{audit, audit_for, lookup, validate};
use crate::dto::{
    Allergy, AllergyInput, ClinicalRecord, Compound, Diagnosis, DiagnosisInput, HistoryVisit, Note,
    NoteCorrection, NoteInput, OverviewVisit, PatientOverview, PatientSummary, Prescription,
    PrescriptionInput, PrescriptionItem, Procedure, ProcedureInput, Visit,
};
use crate::events::{Event, Topic};
use crate::state::Tx;
use crate::usecase::patients::mask_nik;
use crate::usecase::queue::{Step, publish_step, vitals_dto};
use crate::usecase::visits::{close_visit, start_exam, visit_dto};
use crate::{App, AppError, AppResult, RequestMeta};
use rosela_auth::authz::Principal;
use rosela_db::repo::emr::{
    self, AllergyRow, CompoundRow, DiagnosisRow, NoteRow, PrescriptionItemRow, PrescriptionRow,
    ProcedureRow,
};
use rosela_db::repo::visit::{self as visits, VisitView};
use rosela_db::repo::{patient, pharmacy, terminology};
use rosela_domain::emr::{
    AllergyCategory, AllergySeverity, CORRECTION_WINDOW_HOURS, CaseStatus, DiagnosisKind,
    NoteStatus, PrescriptionStatus, Prognosis, Route,
};
use rosela_domain::ids::FacilityId;
use rosela_domain::medication::PrescriptionPurpose;
use rosela_domain::patient::Sex;
use rosela_domain::permission::codes;
use rosela_domain::visit::VisitStatus;
use rust_decimal::Decimal;
use time::{Duration, OffsetDateTime};
use uuid::Uuid;

/// True while entries of the visit may still be added or corrected: the
/// visit is open, or finished less than 2 x 24 hours ago.
pub(crate) fn editable(v: &VisitView) -> bool {
    let status = VisitStatus::parse(&v.status).unwrap_or(VisitStatus::Waiting);
    if status.is_open() {
        return true;
    }
    status == VisitStatus::Finished
        && v.finished_at.is_some_and(|t| {
            OffsetDateTime::now_utc() - t < Duration::hours(CORRECTION_WINDOW_HOURS)
        })
}

pub(crate) async fn visit_for_change(
    tx: &mut Tx,
    facility: Uuid,
    visit_id: Uuid,
) -> AppResult<VisitView> {
    let v = visits::get(tx, facility, visit_id)
        .await?
        .ok_or(AppError::NotFound("visit.not_found"))?;
    if !editable(&v) {
        return Err(AppError::Conflict("emr.record_closed"));
    }
    Ok(v)
}

fn note_dto(n: NoteRow, viewer: Uuid) -> Note {
    Note {
        id: n.id,
        visit_id: n.visit_id,
        author_name: n.author_name,
        author_profession: n.author_profession,
        is_mine: n.author_id == viewer,
        subjective: n.subjective,
        objective: n.objective,
        assessment: n.assessment,
        plan: n.plan,
        prognosis: n.prognosis.as_deref().and_then(Prognosis::parse),
        status: NoteStatus::parse(&n.status).unwrap_or(NoteStatus::Draft),
        created_at: n.created_at,
        updated_at: n.updated_at,
        signed_at: n.signed_at,
        replaces: n.replaces,
        replaced_by: n.replaced_by,
        correction_reason: n.correction_reason,
    }
}

pub(crate) fn diagnosis_dto(d: DiagnosisRow) -> Diagnosis {
    Diagnosis {
        id: d.id,
        code: d.code,
        display: d.display,
        code_version: d.code_version,
        kind: DiagnosisKind::parse(&d.kind).unwrap_or(DiagnosisKind::Secondary),
        case_status: CaseStatus::parse(&d.case_status).unwrap_or(CaseStatus::New),
        recorded_at: d.recorded_at,
        removed_at: d.removed_at,
        removed_reason: d.removed_reason,
    }
}

fn procedure_dto(p: ProcedureRow) -> Procedure {
    Procedure {
        id: p.id,
        code: p.code,
        display: p.display,
        code_version: p.code_version,
        tariff_id: p.tariff_id,
        doctor_id: p.doctor_id,
        nurse_id: p.nurse_id,
        quantity: p.quantity,
        note: p.note,
        recorded_at: p.recorded_at,
        removed_at: p.removed_at,
        removed_reason: p.removed_reason,
    }
}

pub(crate) fn allergy_dto(a: AllergyRow) -> Allergy {
    Allergy {
        id: a.id,
        substance: a.substance,
        reaction: a.reaction,
        severity: a.severity.as_deref().and_then(AllergySeverity::parse),
        category: a.category.as_deref().and_then(AllergyCategory::parse),
        recorded_at: a.recorded_at,
    }
}

pub(crate) async fn prescription_in(
    tx: &mut Tx,
    facility: Uuid,
    rx: PrescriptionRow,
) -> AppResult<Prescription> {
    let items = emr::items_of(tx, facility, rx.id).await?;
    let compounds = emr::compounds_of(tx, facility, rx.id).await?;
    Ok(Prescription {
        id: rx.id,
        visit_id: rx.visit_id,
        purpose: PrescriptionPurpose::parse(&rx.purpose).unwrap_or(PrescriptionPurpose::Treatment),
        compounds: compounds.into_iter().map(compound_dto).collect(),
        status: PrescriptionStatus::parse(&rx.status).unwrap_or(PrescriptionStatus::Draft),
        note: rx.note,
        items: items.into_iter().map(item_dto).collect(),
        created_at: rx.created_at,
        submitted_at: rx.submitted_at,
    })
}

fn item_dto(i: PrescriptionItemRow) -> PrescriptionItem {
    PrescriptionItem {
        id: i.id,
        drug_id: i.drug_id,
        drug_name: i.drug_name,
        dose: i.dose,
        frequency: i.frequency,
        route: Route::parse(&i.route).unwrap_or(Route::Other),
        quantity: i.quantity,
        instructions: i.instructions,
        compound_id: i.compound_id,
        per_unit: i.per_unit,
    }
}

fn compound_dto(k: CompoundRow) -> Compound {
    Compound {
        id: k.id,
        name: k.name,
        method: k.method,
        quantity: k.quantity,
        unit: k.unit,
        dose: k.dose,
        frequency: k.frequency,
        route: Route::parse(&k.route).unwrap_or(Route::Other),
        instructions: k.instructions,
    }
}

pub(crate) fn patient_summary(p: patient::PatientRow) -> PatientSummary {
    PatientSummary {
        id: p.id,
        mrn: p.mrn,
        nik_masked: p.nik.as_deref().map(mask_nik),
        full_name: p.full_name,
        birth_date: p.birth_date,
        sex: Sex::parse(&p.sex).unwrap_or(Sex::Unknown),
        address: p.address,
    }
}

/// The record of a visit, as the examination screen shows it.
pub async fn record(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    visit_id: Uuid,
) -> AppResult<ClinicalRecord> {
    p.require(FacilityId(facility), codes::EMR_READ)?;
    let mut tx = app.facility_tx(facility).await?;
    let v = visits::get(&mut tx, facility, visit_id)
        .await?
        .ok_or(AppError::NotFound("visit.not_found"))?;
    let pat = patient::get(&mut tx, facility, v.patient_id)
        .await?
        .ok_or(AppError::NotFound("patient.not_found"))?;
    let allergies = emr::allergies_of(&mut tx, facility, v.patient_id).await?;
    let vitals = emr::vitals_of_visit(&mut tx, facility, visit_id).await?;
    let notes = emr::notes_of_visit(&mut tx, facility, visit_id, p.user_id.0).await?;
    let diagnoses = emr::diagnoses_of_visit(&mut tx, facility, visit_id).await?;
    let procedures = emr::procedures_of_visit(&mut tx, facility, visit_id).await?;
    let inpatient = rosela_db::repo::inpatient::admission_state(&mut tx, facility, visit_id)
        .await?
        .is_some();
    let mut prescriptions = Vec::new();
    for rx in emr::prescriptions_of_visit(&mut tx, facility, visit_id).await? {
        prescriptions.push(prescription_in(&mut tx, facility, rx).await?);
    }
    let mut prescriptions = prescriptions.into_iter();
    let prescription = prescriptions.next();
    let earlier_prescriptions: Vec<Prescription> = prescriptions.collect();
    let history = emr::history_of(&mut tx, facility, v.patient_id, visit_id, 10).await?;
    let r = audit_for(meta, p, facility, "emr.record.read", "visit", visit_id);
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    tx.commit().await?;
    let can_edit = editable(&v);
    Ok(ClinicalRecord {
        patient: patient_summary(pat),
        visit: visit_dto(v),
        allergies: allergies.into_iter().map(allergy_dto).collect(),
        vitals: vitals
            .into_iter()
            .enumerate()
            .map(|(i, x)| vitals_dto(x, i == 0))
            .collect(),
        notes: notes
            .into_iter()
            .map(|n| note_dto(n, p.user_id.0))
            .collect(),
        diagnoses: diagnoses.into_iter().map(diagnosis_dto).collect(),
        procedures: procedures.into_iter().map(procedure_dto).collect(),
        prescription,
        earlier_prescriptions,
        inpatient,
        history: history
            .into_iter()
            .map(|h| HistoryVisit {
                visit_id: h.visit_id,
                visit_date: h.visit_date,
                unit_name: h.unit_name,
                practitioner_name: h.practitioner_name,
                primary_code: h.primary_code,
                primary_display: h.primary_display,
            })
            .collect(),
        editable: can_edit,
    })
}

/// The visits of a patient with what was found, done and prescribed.
pub async fn patient_overview(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    patient_id: Uuid,
) -> AppResult<PatientOverview> {
    p.require(FacilityId(facility), codes::EMR_READ)?;
    let mut tx = app.facility_tx(facility).await?;
    let pat = patient::get(&mut tx, facility, patient_id)
        .await?
        .ok_or(AppError::NotFound("patient.not_found"))?;
    let allergies = emr::allergies_of(&mut tx, facility, patient_id).await?;
    let visits = emr::overview_of(&mut tx, facility, patient_id, 100).await?;
    let r = audit_for(
        meta,
        p,
        facility,
        "emr.overview.read",
        "patient",
        patient_id,
    );
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    tx.commit().await?;
    Ok(PatientOverview {
        patient: patient_summary(pat),
        allergies: allergies.into_iter().map(allergy_dto).collect(),
        visits: visits
            .into_iter()
            .map(|v| OverviewVisit {
                visit_id: v.visit_id,
                visit_date: v.visit_date,
                unit_name: v.unit_name,
                practitioner_name: v.practitioner_name,
                inpatient: v.inpatient,
                diagnoses: v.diagnoses,
                procedures: v.procedures,
                drugs: v.drugs,
            })
            .collect(),
    })
}

struct Soap {
    prognosis: Option<String>,
    subjective: Option<String>,
    objective: Option<String>,
    assessment: Option<String>,
    plan: Option<String>,
}

fn soap(input: &NoteInput) -> AppResult<Soap> {
    Ok(Soap {
        prognosis: input.prognosis.map(|p| p.as_str().to_owned()),
        subjective: validate::optional("subjective", input.subjective.as_deref(), 10_000)?,
        objective: validate::optional("objective", input.objective.as_deref(), 10_000)?,
        assessment: validate::optional("assessment", input.assessment.as_deref(), 10_000)?,
        plan: validate::optional("plan", input.plan.as_deref(), 10_000)?,
    })
}

impl Soap {
    fn is_empty(&self) -> bool {
        self.subjective.is_none()
            && self.objective.is_none()
            && self.assessment.is_none()
            && self.plan.is_none()
    }
}

/// Saves the user's draft note of a visit (created on first save).
pub async fn save_draft(
    app: &App,
    p: &Principal,
    facility: Uuid,
    visit_id: Uuid,
    input: &NoteInput,
) -> AppResult<Note> {
    p.require(FacilityId(facility), codes::NOTE_WRITE)?;
    let text = soap(input)?;
    let mut tx = app.facility_tx(facility).await?;
    let v = visit_for_change(&mut tx, facility, visit_id).await?;
    let me = p.user_id.0;
    let existing = emr::notes_of_visit(&mut tx, facility, visit_id, me)
        .await?
        .into_iter()
        .find(|n| n.author_id == me && n.status == "draft");
    let id = match existing {
        Some(mut n) => {
            n.subjective = text.subjective;
            n.objective = text.objective;
            n.assessment = text.assessment;
            n.plan = text.plan;
            n.prognosis = text.prognosis;
            emr::update_draft(&mut tx, &n).await?;
            n.id
        }
        None => {
            let (name, profession) = emr::author_of(&mut tx, facility, me).await?;
            let now = OffsetDateTime::now_utc();
            let n = NoteRow {
                id: Uuid::now_v7(),
                facility_id: facility,
                visit_id,
                patient_id: v.patient_id,
                author_id: me,
                author_name: name,
                author_profession: profession,
                subjective: text.subjective,
                objective: text.objective,
                assessment: text.assessment,
                plan: text.plan,
                prognosis: text.prognosis,
                status: NoteStatus::Draft.as_str().into(),
                created_at: now,
                updated_at: now,
                signed_at: None,
                replaces: None,
                replaced_by: None,
                correction_reason: None,
            };
            emr::insert_note(&mut tx, &n).await?;
            n.id
        }
    };
    let saved = emr::get_note(&mut tx, facility, id)
        .await?
        .ok_or(AppError::NotFound("emr.note_not_found"))?;
    tx.commit().await?;
    Ok(note_dto(saved, me))
}

/// What happens when the examination finishes: the draft prescription goes
/// to the pharmacy, or is cancelled when it has no items.
/// Returns the prescription that went to the pharmacy, if any; the caller
/// tells the pharmacy after committing.
pub(crate) async fn on_finish(
    tx: &mut Tx,
    facility: Uuid,
    visit_id: Uuid,
) -> AppResult<Option<Uuid>> {
    crate::usecase::satusehat::queue_visit(tx, facility, visit_id).await?;
    crate::usecase::jkn::step(
        tx,
        facility,
        visit_id,
        rosela_domain::jkn::task::DOCTOR_DONE,
    )
    .await?;
    if let Some(rx) = emr::prescription_of_visit(tx, facility, visit_id).await?
        && rx.status == PrescriptionStatus::Draft.as_str()
    {
        let items = emr::items_of(tx, facility, rx.id).await?;
        let next = if items.is_empty() {
            PrescriptionStatus::Cancelled
        } else {
            PrescriptionStatus::Submitted
        };
        emr::set_prescription_status(tx, facility, rx.id, &rx.status, next.as_str()).await?;
        if next == PrescriptionStatus::Submitted {
            return Ok(Some(rx.id));
        }
    }
    Ok(None)
}

/// Tells the pharmacy about a prescription that arrived, and the cashier
/// that a visit finished.
pub(crate) async fn after_finish(
    app: &App,
    facility: Uuid,
    visit_id: Uuid,
    submitted: Option<Uuid>,
) {
    if let Some(id) = submitted {
        app.events
            .to_facility(
                facility,
                Topic::Pharmacy,
                Event::pharmacy_changed(id, PrescriptionStatus::Submitted.as_str()),
            )
            .await;
    }
    app.events.billing_changed(facility, visit_id).await;
}

/// Checks what a finished examination needs: a primary diagnosis. An
/// emergency visit ends only with its disposition, an inpatient stay only
/// with the discharge.
pub(crate) async fn check_can_finish(tx: &mut Tx, facility: Uuid, visit_id: Uuid) -> AppResult<()> {
    if rosela_db::repo::emergency::is_arrival(tx, facility, visit_id).await? {
        return Err(AppError::Conflict("emergency.disposition_required"));
    }
    if rosela_db::repo::inpatient::admission_state(tx, facility, visit_id)
        .await?
        .is_some()
    {
        return Err(AppError::Conflict("inpatient.discharge_required"));
    }
    check_diagnosis(tx, facility, visit_id).await
}

/// A primary diagnosis is recorded for the visit, and none of its
/// operations is still booked or in progress.
pub(crate) async fn check_diagnosis(tx: &mut Tx, facility: Uuid, visit_id: Uuid) -> AppResult<()> {
    crate::usecase::surgery::check_none_open(tx, facility, visit_id).await?;
    if emr::has_primary_diagnosis(tx, facility, visit_id).await? {
        Ok(())
    } else {
        Err(AppError::Conflict("emr.primary_diagnosis_required"))
    }
}

/// Signs the user's draft. With `finish`, the examination ends too (the
/// visit leaves the queue and the prescription goes to the pharmacy).
pub async fn sign(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    visit_id: Uuid,
    finish: bool,
) -> AppResult<Visit> {
    p.require(FacilityId(facility), codes::NOTE_WRITE)?;
    if finish {
        p.require(FacilityId(facility), codes::QUEUE_MANAGE)?;
    }
    let me = p.user_id.0;
    let mut tx = app.facility_tx(facility).await?;
    let v = visit_for_change(&mut tx, facility, visit_id).await?;
    let draft = emr::notes_of_visit(&mut tx, facility, visit_id, me)
        .await?
        .into_iter()
        .find(|n| n.author_id == me && n.status == "draft")
        .ok_or(AppError::NotFound("emr.note_not_found"))?;
    let empty = Soap {
        subjective: draft.subjective.clone(),
        objective: draft.objective.clone(),
        assessment: draft.assessment.clone(),
        plan: draft.plan.clone(),
        prognosis: None,
    }
    .is_empty();
    if empty {
        return Err(AppError::invalid("subjective", "emr.note_empty"));
    }
    emr::sign_note(&mut tx, facility, draft.id).await?;
    let mut r = audit(meta, Some(me), Some(facility), "emr.note.sign", "visit");
    r.resource_id = Some(visit_id.to_string());
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    let mut finished = false;
    let mut submitted = None;
    if finish {
        let status = VisitStatus::parse(&v.status).unwrap_or(VisitStatus::Waiting);
        if !status.is_open() {
            return Err(AppError::Conflict("visit.closed"));
        }
        check_can_finish(&mut tx, facility, visit_id).await?;
        if status != VisitStatus::InExam {
            status.check_move(VisitStatus::InExam)?;
            start_exam(&mut tx, facility, visit_id, status).await?;
        }
        close_visit(&mut tx, facility, visit_id, VisitStatus::InExam).await?;
        submitted = on_finish(&mut tx, facility, visit_id).await?;
        let mut r = audit(
            meta,
            Some(me),
            Some(facility),
            "visit.queue.finish",
            "visit",
        );
        r.resource_id = Some(visit_id.to_string());
        rosela_db::repo::audit::append(&mut tx, &r).await?;
        finished = true;
    }
    let v = visits::get(&mut tx, facility, visit_id)
        .await?
        .ok_or(AppError::NotFound("visit.not_found"))?;
    tx.commit().await?;
    if finished {
        publish_step(app, facility, &v, Step::Finish).await;
        after_finish(app, facility, visit_id, submitted).await;
    }
    Ok(visit_dto(v))
}

/// Corrects a signed note with a new signed note, by its author, within
/// 2 x 24 hours of signing.
pub async fn correct(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    note_id: Uuid,
    input: &NoteCorrection,
) -> AppResult<Note> {
    p.require(FacilityId(facility), codes::NOTE_WRITE)?;
    let reason = validate::required("reason", &input.reason, 500)?;
    let text = soap(&input.text)?;
    if text.is_empty() {
        return Err(AppError::invalid("subjective", "emr.note_empty"));
    }
    let me = p.user_id.0;
    let mut tx = app.facility_tx(facility).await?;
    let old = emr::get_note(&mut tx, facility, note_id)
        .await?
        .ok_or(AppError::NotFound("emr.note_not_found"))?;
    if old.author_id != me {
        return Err(AppError::Forbidden {
            permission: "emr.note.own".into(),
        });
    }
    if old.status != "signed" || old.replaced_by.is_some() {
        return Err(AppError::Conflict("emr.note_not_correctable"));
    }
    if old
        .signed_at
        .is_none_or(|t| OffsetDateTime::now_utc() - t >= Duration::hours(CORRECTION_WINDOW_HOURS))
    {
        return Err(AppError::Conflict("emr.correction_window_passed"));
    }
    let now = OffsetDateTime::now_utc();
    let new = NoteRow {
        id: Uuid::now_v7(),
        status: NoteStatus::Signed.as_str().into(),
        subjective: text.subjective,
        objective: text.objective,
        assessment: text.assessment,
        plan: text.plan,
        prognosis: text.prognosis,
        created_at: now,
        updated_at: now,
        signed_at: Some(now),
        replaces: Some(old.id),
        replaced_by: None,
        correction_reason: Some(reason.clone()),
        ..old.clone()
    };
    emr::insert_note(&mut tx, &new).await?;
    if !emr::mark_replaced(&mut tx, facility, old.id, new.id).await? {
        return Err(AppError::Conflict("emr.note_not_correctable"));
    }
    let mut r = audit(meta, Some(me), Some(facility), "emr.note.correct", "visit");
    r.resource_id = Some(old.visit_id.to_string());
    r.reason = Some(reason);
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    let saved = emr::get_note(&mut tx, facility, new.id)
        .await?
        .ok_or(AppError::NotFound("emr.note_not_found"))?;
    tx.commit().await?;
    Ok(note_dto(saved, me))
}

pub async fn add_diagnosis(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    visit_id: Uuid,
    input: &DiagnosisInput,
) -> AppResult<Diagnosis> {
    p.require(FacilityId(facility), codes::DIAGNOSIS_WRITE)?;
    let code = input.code.trim().replace(' ', "").to_ascii_uppercase();
    let mut tx = app.facility_tx(facility).await?;
    let v = visit_for_change(&mut tx, facility, visit_id).await?;
    let found = terminology::find_icd10(&mut tx, &code)
        .await?
        .ok_or(AppError::invalid("code", "emr.code_unknown"))?;
    let existing = emr::diagnoses_of_visit(&mut tx, facility, visit_id).await?;
    let active = || existing.iter().filter(|d| d.removed_at.is_none());
    if active().any(|d| d.code == code) {
        return Err(AppError::Conflict("emr.diagnosis_exists"));
    }
    if input.kind == DiagnosisKind::Primary && active().any(|d| d.kind == "primary") {
        return Err(AppError::Conflict("emr.primary_exists"));
    }
    let row = DiagnosisRow {
        id: Uuid::now_v7(),
        facility_id: facility,
        visit_id,
        patient_id: v.patient_id,
        code_version: found.version,
        code,
        display: found.display,
        kind: input.kind.as_str().into(),
        case_status: input.case_status.as_str().into(),
        recorded_at: OffsetDateTime::now_utc(),
        recorded_by: p.user_id.0,
        removed_at: None,
        removed_reason: None,
    };
    emr::insert_diagnosis(&mut tx, &row).await?;
    let mut r = audit_for(meta, p, facility, "emr.diagnosis.add", "visit", visit_id);
    r.details = serde_json::json!({ "code": row.code, "kind": row.kind });
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    tx.commit().await?;
    Ok(diagnosis_dto(row))
}

pub async fn remove_diagnosis(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    visit_id: Uuid,
    id: Uuid,
    reason: &str,
) -> AppResult<()> {
    p.require(FacilityId(facility), codes::DIAGNOSIS_WRITE)?;
    let reason = validate::required("reason", reason, 500)?;
    let mut tx = app.facility_tx(facility).await?;
    visit_for_change(&mut tx, facility, visit_id).await?;
    if !emr::remove_diagnosis(&mut tx, facility, visit_id, id, p.user_id.0, &reason).await? {
        return Err(AppError::NotFound("emr.entry_not_found"));
    }
    let mut r = audit_for(meta, p, facility, "emr.diagnosis.remove", "visit", visit_id);
    r.reason = Some(reason);
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    tx.commit().await?;
    Ok(())
}

/// Who did a procedure: those named, or else whoever records it in the role
/// they have.
async fn performers(
    tx: &mut Tx,
    facility: Uuid,
    user: Uuid,
    input: &ProcedureInput,
) -> AppResult<(Option<Uuid>, Option<Uuid>)> {
    if let Some(d) = input.doctor_id {
        lookup::check_doctor(tx, facility, d, "doctor_id", "emergency.doctor_invalid").await?;
    }
    if let Some(n) = input.nurse_id {
        rosela_db::repo::core::get_employee(tx, facility, n)
            .await?
            .filter(|e| e.is_active)
            .ok_or(AppError::invalid("nurse_id", "core.employee_not_found"))?;
    }
    let (mut doctor, mut nurse) = (input.doctor_id, input.nurse_id);
    if let Some((id, _, kind)) = emr::employee_of_user(tx, facility, user).await? {
        match kind.as_deref() {
            Some("doctor" | "specialist" | "dentist") => doctor = doctor.or(Some(id)),
            Some(_) => nurse = nurse.or(Some(id)),
            None => {}
        }
    }
    Ok((doctor, nurse))
}

pub async fn add_procedure(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    visit_id: Uuid,
    input: &ProcedureInput,
) -> AppResult<Procedure> {
    p.require(FacilityId(facility), codes::PROCEDURE_WRITE)?;
    if !(1..=100).contains(&input.quantity) {
        return Err(AppError::invalid("quantity", "emr.quantity_invalid"));
    }
    let code = input.code.trim().replace(' ', "");
    let mut tx = app.facility_tx(facility).await?;
    let v = visit_for_change(&mut tx, facility, visit_id).await?;
    let found = terminology::find_icd9cm(&mut tx, &code)
        .await?
        .ok_or(AppError::invalid("code", "emr.code_unknown"))?;
    lookup::check_tariff(&mut tx, facility, input.tariff_id).await?;
    let (doctor_id, nurse_id) = performers(&mut tx, facility, p.user_id.0, input).await?;
    let row = ProcedureRow {
        id: Uuid::now_v7(),
        facility_id: facility,
        visit_id,
        patient_id: v.patient_id,
        code_version: found.version,
        code,
        display: found.display,
        tariff_id: input.tariff_id,
        doctor_id,
        nurse_id,
        quantity: input.quantity,
        note: validate::optional("note", input.note.as_deref(), 500)?,
        recorded_at: OffsetDateTime::now_utc(),
        recorded_by: p.user_id.0,
        removed_at: None,
        removed_reason: None,
    };
    emr::insert_procedure(&mut tx, &row).await?;
    let mut r = audit_for(meta, p, facility, "emr.procedure.add", "visit", visit_id);
    r.details = serde_json::json!({ "code": row.code });
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    tx.commit().await?;
    Ok(procedure_dto(row))
}

pub async fn remove_procedure(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    visit_id: Uuid,
    id: Uuid,
    reason: &str,
) -> AppResult<()> {
    p.require(FacilityId(facility), codes::PROCEDURE_WRITE)?;
    let reason = validate::required("reason", reason, 500)?;
    let mut tx = app.facility_tx(facility).await?;
    visit_for_change(&mut tx, facility, visit_id).await?;
    if !emr::remove_procedure(&mut tx, facility, visit_id, id, p.user_id.0, &reason).await? {
        return Err(AppError::NotFound("emr.entry_not_found"));
    }
    let mut r = audit_for(meta, p, facility, "emr.procedure.remove", "visit", visit_id);
    r.reason = Some(reason);
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    tx.commit().await?;
    Ok(())
}

// ----- allergies ---------------------------------------------------------------

pub async fn list_allergies(
    app: &App,
    p: &Principal,
    facility: Uuid,
    patient_id: Uuid,
) -> AppResult<Vec<Allergy>> {
    p.require(FacilityId(facility), codes::EMR_READ)?;
    let mut tx = app.facility_tx(facility).await?;
    Ok(emr::allergies_of(&mut tx, facility, patient_id)
        .await?
        .into_iter()
        .map(allergy_dto)
        .collect())
}

pub async fn add_allergy(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    patient_id: Uuid,
    input: &AllergyInput,
) -> AppResult<Allergy> {
    p.require(FacilityId(facility), codes::ALLERGY_WRITE)?;
    let mut tx = app.facility_tx(facility).await?;
    patient::get(&mut tx, facility, patient_id)
        .await?
        .ok_or(AppError::NotFound("patient.not_found"))?;
    let row = AllergyRow {
        id: Uuid::now_v7(),
        facility_id: facility,
        patient_id,
        substance: validate::required("substance", &input.substance, 200)?,
        reaction: validate::optional("reaction", input.reaction.as_deref(), 300)?,
        severity: input.severity.map(|s| s.as_str().to_owned()),
        category: input.category.map(|c| c.as_str().to_owned()),
        recorded_at: OffsetDateTime::now_utc(),
        recorded_by: p.user_id.0,
    };
    emr::insert_allergy(&mut tx, &row).await?;
    let r = audit_for(meta, p, facility, "emr.allergy.add", "patient", patient_id);
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    tx.commit().await?;
    Ok(allergy_dto(row))
}

pub async fn remove_allergy(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    patient_id: Uuid,
    id: Uuid,
    reason: &str,
) -> AppResult<()> {
    p.require(FacilityId(facility), codes::ALLERGY_WRITE)?;
    let reason = validate::required("reason", reason, 500)?;
    let mut tx = app.facility_tx(facility).await?;
    if !emr::allergies_of(&mut tx, facility, patient_id)
        .await?
        .iter()
        .any(|a| a.id == id)
        || !emr::remove_allergy(&mut tx, facility, id, p.user_id.0, &reason).await?
    {
        return Err(AppError::NotFound("emr.entry_not_found"));
    }
    let mut r = audit_for(
        meta,
        p,
        facility,
        "emr.allergy.remove",
        "patient",
        patient_id,
    );
    r.reason = Some(reason);
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    tx.commit().await?;
    Ok(())
}

// ----- prescription --------------------------------------------------------------

/// The name of a drug that may be prescribed to a patient of this payer.
async fn prescribable(tx: &mut Tx, facility: Uuid, id: Uuid, payer: &str) -> AppResult<String> {
    let drug = pharmacy::get_drug(tx, facility, id)
        .await?
        .filter(|d| d.is_active)
        .ok_or(AppError::invalid("drug_id", "pharmacy.drug_not_found"))?;
    if !drug.payers.is_empty() && !drug.payers.iter().any(|x| x == payer) {
        return Err(AppError::invalid("drug_id", "pharmacy.drug_not_for_payer"));
    }
    Ok(match &drug.strength {
        Some(s) => format!("{} {s}", drug.name),
        None => drug.name,
    })
}

fn amount(quantity: Decimal) -> AppResult<()> {
    if quantity <= Decimal::ZERO || quantity.scale() > 2 {
        return Err(AppError::invalid("quantity", "emr.quantity_invalid"));
    }
    Ok(())
}

/// Replaces the draft prescription of a visit.
pub async fn save_prescription(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    visit_id: Uuid,
    input: &PrescriptionInput,
) -> AppResult<Prescription> {
    p.require(FacilityId(facility), codes::PRESCRIPTION_WRITE)?;
    let ingredients: usize = input.compounds.iter().map(|k| k.items.len()).sum();
    if input.items.len() + ingredients > 30 {
        return Err(AppError::invalid("items", "emr.prescription_too_long"));
    }
    let note = validate::optional("note", input.note.as_deref(), 500)?;
    let mut tx = app.facility_tx(facility).await?;
    let v = visits::get(&mut tx, facility, visit_id)
        .await?
        .ok_or(AppError::NotFound("visit.not_found"))?;
    if !VisitStatus::parse(&v.status).is_some_and(VisitStatus::is_open) {
        return Err(AppError::Conflict("visit.closed"));
    }
    // An inpatient gets a new prescription once the last one went to the
    // pharmacy; an outpatient visit has only one.
    let admitted = rosela_db::repo::inpatient::admission_state(&mut tx, facility, visit_id).await?
        == Some(true);
    let purpose = input.purpose.unwrap_or(PrescriptionPurpose::Treatment);
    if purpose != PrescriptionPurpose::Treatment && !admitted {
        return Err(AppError::invalid("purpose", "inpatient.not_admitted"));
    }
    let rx = match emr::prescription_of_visit(&mut tx, facility, visit_id).await? {
        Some(rx) if rx.status != PrescriptionStatus::Draft.as_str() && !admitted => {
            return Err(AppError::Conflict("emr.prescription_not_draft"));
        }
        Some(rx) if rx.status == PrescriptionStatus::Draft.as_str() => {
            emr::set_prescription_note(&mut tx, facility, rx.id, note.as_deref(), purpose.as_str())
                .await?;
            rx
        }
        _ => {
            let rx = PrescriptionRow {
                id: Uuid::now_v7(),
                facility_id: facility,
                visit_id,
                patient_id: v.patient_id,
                prescriber_id: p.user_id.0,
                status: PrescriptionStatus::Draft.as_str().into(),
                purpose: purpose.as_str().into(),
                note: note.clone(),
                created_at: OffsetDateTime::now_utc(),
                submitted_at: None,
            };
            emr::insert_prescription(&mut tx, &rx).await?;
            rx
        }
    };
    let mut items = Vec::with_capacity(input.items.len());
    for (i, item) in input.items.iter().enumerate() {
        let drug_name = prescribable(&mut tx, facility, item.drug_id, &v.payer).await?;
        amount(item.quantity)?;
        items.push(PrescriptionItemRow {
            id: Uuid::now_v7(),
            position: i16::try_from(i + 1).unwrap_or(i16::MAX),
            drug_id: item.drug_id,
            drug_name,
            dose: validate::required("dose", &item.dose, 100)?,
            frequency: validate::required("frequency", &item.frequency, 100)?,
            route: item.route.as_str().into(),
            quantity: item.quantity,
            instructions: validate::optional("instructions", item.instructions.as_deref(), 300)?,
            compound_id: None,
            per_unit: None,
        });
    }
    let mut compounds = Vec::with_capacity(input.compounds.len());
    for (n, k) in input.compounds.iter().enumerate() {
        if k.items.is_empty() {
            return Err(AppError::invalid("compounds", "emr.compound_empty"));
        }
        amount(k.quantity)?;
        let row = CompoundRow {
            id: Uuid::now_v7(),
            position: i16::try_from(n + 1).unwrap_or(i16::MAX),
            name: validate::required("name", &k.name, 200)?,
            method: validate::required("method", &k.method, 100)?,
            quantity: k.quantity,
            unit: validate::required("unit", &k.unit, 40)?,
            dose: validate::required("dose", &k.dose, 100)?,
            frequency: validate::required("frequency", &k.frequency, 100)?,
            route: k.route.as_str().into(),
            instructions: validate::optional("instructions", k.instructions.as_deref(), 300)?,
        };
        for i in &k.items {
            let drug_name = prescribable(&mut tx, facility, i.drug_id, &v.payer).await?;
            amount(i.quantity)?;
            items.push(PrescriptionItemRow {
                id: Uuid::now_v7(),
                position: i16::try_from(items.len() + 1).unwrap_or(i16::MAX),
                drug_id: i.drug_id,
                drug_name,
                dose: row.dose.clone(),
                frequency: row.frequency.clone(),
                route: row.route.clone(),
                quantity: i.quantity,
                instructions: None,
                compound_id: Some(row.id),
                per_unit: Some(validate::required("per_unit", &i.per_unit, 60)?),
            });
        }
        compounds.push(row);
    }
    emr::replace_items(&mut tx, facility, rx.id, &compounds, &items).await?;
    let mut r = audit_for(
        meta,
        p,
        facility,
        "emr.prescription.save",
        "visit",
        visit_id,
    );
    r.details = serde_json::json!({ "items": items.len() });
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    let rx = emr::prescription_of_visit(&mut tx, facility, visit_id)
        .await?
        .ok_or(AppError::NotFound("visit.not_found"))?;
    let out = prescription_in(&mut tx, facility, rx).await?;
    tx.commit().await?;
    Ok(out)
}

/// Sends the draft prescription of an inpatient to the pharmacy now. During
/// a stay prescriptions go one after another; the next one starts as a new
/// draft.
pub async fn submit_prescription(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    visit_id: Uuid,
) -> AppResult<Prescription> {
    p.require(FacilityId(facility), codes::PRESCRIPTION_WRITE)?;
    let mut tx = app.facility_tx(facility).await?;
    if !visits::lock(&mut tx, facility, visit_id).await? {
        return Err(AppError::NotFound("visit.not_found"));
    }
    if rosela_db::repo::inpatient::admission_state(&mut tx, facility, visit_id).await? != Some(true)
    {
        return Err(AppError::Conflict("inpatient.not_admitted"));
    }
    let rx = emr::prescription_of_visit(&mut tx, facility, visit_id)
        .await?
        .filter(|rx| rx.status == PrescriptionStatus::Draft.as_str())
        .ok_or(AppError::Conflict("emr.prescription_not_draft"))?;
    if emr::items_of(&mut tx, facility, rx.id).await?.is_empty() {
        return Err(AppError::invalid("items", "emr.prescription_empty"));
    }
    emr::set_prescription_status(
        &mut tx,
        facility,
        rx.id,
        PrescriptionStatus::Draft.as_str(),
        PrescriptionStatus::Submitted.as_str(),
    )
    .await?;
    let r = audit_for(
        meta,
        p,
        facility,
        "emr.prescription.submit",
        "visit",
        visit_id,
    );
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    let rx = emr::get_prescription(&mut tx, facility, rx.id)
        .await?
        .ok_or(AppError::NotFound("emr.prescription_not_found"))?;
    let out = prescription_in(&mut tx, facility, rx).await?;
    tx.commit().await?;
    app.events
        .to_facility(
            facility,
            Topic::Pharmacy,
            Event::pharmacy_changed(out.id, PrescriptionStatus::Submitted.as_str()),
        )
        .await;
    Ok(out)
}
