// SPDX-License-Identifier: AGPL-3.0-or-later
//! Clinical forms: the catalogue, live scoring, the records of a visit and
//! of a patient, and the register.
//!
//! The rules follow the progress notes (Permenkes 24/2022): a draft belongs
//! to its author, a signed form is only corrected by a new one from its
//! author within 2 x 24 hours, and nothing is deleted. A form entered in
//! error is marked so and stays readable.

use super::clinical::{editable, patient_summary, visit_for_change};
use super::visits::{age_on, months_on};
use super::{audit_for, lookup, validate};
use crate::dto::{
    FormAnswerError, FormAnswers, FormCheck, FormCorrection, FormEntry, FormInput, FormRecap,
    FormRecord, FormRegister, FormRegisterEntry, FormRegisterQuery, FormSeries, FormSeriesEntry,
    FormSignature, FormSummary, FormUpdate, FormVoid,
};
use crate::state::Tx;
use crate::{App, AppError, AppResult, RequestMeta};
use anyhow::Context;
use rosela_auth::authz::Principal;
use rosela_clinical_forms::{
    self as catalogue, Answers, Author, Category, Checked, Definition, Evaluation, Facts, Level,
    Scope, Subject, day,
};
use rosela_db::repo::forms::{self as repo, RecordRow, RegisterFilter};
use rosela_db::repo::visit::{self as visits, VisitView};
use rosela_db::repo::{core, emr, patient};
use rosela_domain::emr::{CORRECTION_WINDOW_HOURS, FormStatus};
use rosela_domain::ids::FacilityId;
use rosela_domain::patient::Sex;
use rosela_domain::permission::codes;
use time::{Duration, OffsetDateTime};
use uuid::Uuid;

/// Longest period of the register, in days.
const MAX_DAYS: i64 = 366;
/// Most records the register lists.
const REGISTER_LIMIT: i64 = 2000;

pub fn catalogue() -> Vec<FormSummary> {
    catalogue::all()
        .iter()
        .map(|d| FormSummary {
            code: d.code.clone(),
            title: d.title.clone(),
            category: d.category,
            group: d.group.clone(),
            description: d.description.clone(),
            author: d.author,
            licensed: d.licensed,
            series: d.series,
            scope: d.scope,
            applies: d.applies.clone(),
        })
        .collect()
}

/// A form that belongs to a visit.
fn visit_form(code: &str) -> AppResult<&'static Definition> {
    let form = definition(code)?;
    if form.scope == Scope::Visit {
        Ok(form)
    } else {
        Err(AppError::NotFound("form.not_found"))
    }
}

pub fn definition(code: &str) -> AppResult<&'static Definition> {
    catalogue::find(code).ok_or(AppError::NotFound("form.not_found"))
}

fn title_of(code: &str) -> String {
    catalogue::find(code).map_or_else(|| code.to_owned(), |d| d.title.clone())
}

fn subject(v: &VisitView) -> Subject<'_> {
    Subject {
        age_months: months_on(v.birth_date, v.visit_date),
        sex: &v.sex,
    }
}

/// Doctors' forms take the right to set a diagnosis, which only doctors
/// have.
fn may_fill(p: &Principal, facility: Uuid, form: &Definition) -> AppResult<()> {
    let f = FacilityId(facility);
    if !(for_front_office(form.category) && p.can(f, codes::CONSENT_RECORD)) {
        p.require(f, codes::FORM_RECORD)?;
    }
    if form.author == Author::Doctor {
        p.require(FacilityId(facility), codes::DIAGNOSIS_WRITE)?;
    }
    Ok(())
}

/// Consents and letters: the front office works with these alone.
fn for_front_office(category: Category) -> bool {
    matches!(category, Category::Consent | Category::Letter)
}

/// Whether the viewer reads every form (true) or only those of the front
/// office (false).
fn may_read(p: &Principal, facility: Uuid) -> AppResult<bool> {
    let f = FacilityId(facility);
    if p.can(f, codes::EMR_READ) {
        return Ok(true);
    }
    p.require(f, codes::CONSENT_RECORD)?;
    Ok(false)
}

/// The signatures given, checked against the form. A signed form has every
/// signer that is not optional, by name; the drawing may follow on paper.
fn signatures(
    form: &Definition,
    given: &[FormSignature],
    sign: bool,
) -> AppResult<serde_json::Value> {
    let mut out: Vec<FormSignature> = Vec::new();
    for signer in &form.signers {
        let found = given.iter().find(|s| s.role == signer.id);
        let name = found.map_or("", |s| s.name.trim());
        if name.is_empty() {
            if sign && !signer.optional {
                return Err(AppError::invalid("signatures", "form.signer_missing"));
            }
            continue;
        }
        let drawing = found
            .and_then(|s| s.drawing.as_deref())
            .filter(|d| !d.is_empty());
        // Only move and line commands with numbers, so that a drawing is
        // never anything but a drawing.
        if drawing.is_some_and(|d| {
            d.len() > 40_000
                || !d.starts_with('M')
                || !d
                    .bytes()
                    .all(|b| b.is_ascii_digit() || matches!(b, b'M' | b'L' | b' ' | b'.'))
        }) {
            return Err(AppError::invalid("signatures", "form.signature_invalid"));
        }
        out.push(FormSignature {
            role: signer.id.clone(),
            name: validate::required("signatures", name, 200)?,
            drawing: drawing.map(str::to_owned),
        });
    }
    Ok(serde_json::to_value(out).context("signatures")?)
}

const ROMAN: [&str; 12] = [
    "I", "II", "III", "IV", "V", "VI", "VII", "VIII", "IX", "X", "XI", "XII",
];

/// Numbers a letter when it is signed: 0012/SKS/XII/2026.
async fn number(tx: &mut Tx, facility: Uuid, form: &Definition) -> AppResult<Option<String>> {
    let Some(code) = form.letter.as_ref().and_then(|l| l.number_code.as_deref()) else {
        return Ok(None);
    };
    let today = core::facility_today(tx, facility).await?.0;
    let n = repo::next_letter(tx, facility, code, today.year()).await?;
    let month = ROMAN[usize::from(u8::from(today.month())) - 1];
    Ok(Some(format!("{n:04}/{code}/{month}/{}", today.year())))
}

/// What the text of a letter can name.
fn facts(
    v: &VisitView,
    pat: &patient::PatientRow,
    facility: &core::FacilityRow,
    author: &str,
    written: time::Date,
) -> Facts {
    let months = months_on(v.birth_date, v.visit_date);
    let place: Vec<&str> = [&pat.address, &pat.village, &pat.district, &pat.regency]
        .into_iter()
        .filter_map(|x| x.as_deref())
        .collect();
    let sex = match pat.sex.as_str() {
        "male" => Some("Laki-laki".to_owned()),
        "female" => Some("Perempuan".to_owned()),
        _ => None,
    };
    let age = if months < 24 {
        format!("{months} bulan")
    } else {
        format!("{} tahun", months / 12)
    };
    let date = |d: time::Date| day(&d.to_string());
    [
        ("patient.name", Some(pat.full_name.clone())),
        ("patient.mrn", Some(pat.mrn.clone())),
        ("patient.sex", sex),
        ("patient.age", Some(age)),
        ("patient.birth_place", pat.birth_place.clone()),
        ("patient.birth_date", Some(date(pat.birth_date))),
        ("patient.occupation", pat.occupation.clone()),
        (
            "patient.address",
            Some(place.join(", ")).filter(|a| !a.is_empty()),
        ),
        ("visit.unit", Some(v.unit_name.clone())),
        ("visit.date", Some(date(v.visit_date))),
        ("author.name", Some(author.to_owned())),
        ("facility.name", Some(facility.name.clone())),
        ("today", Some(date(written))),
    ]
    .into_iter()
    .filter_map(|(k, v)| Some((k, v?)))
    .collect()
}

/// What the answers come to, without saving anything.
pub async fn evaluate(
    app: &App,
    p: &Principal,
    facility: Uuid,
    visit_id: Uuid,
    code: &str,
    input: &FormAnswers,
) -> AppResult<FormCheck> {
    let form = visit_form(code)?;
    may_fill(p, facility, form)?;
    let mut tx = app.facility_tx(facility).await?;
    let v = visits::get(&mut tx, facility, visit_id)
        .await?
        .ok_or(AppError::NotFound("visit.not_found"))?;
    Ok(
        match catalogue::evaluate(form, &input.answers, subject(&v)) {
            Ok(c) => FormCheck {
                asked: c.asked.into_iter().map(str::to_owned).collect(),
                missing: c.missing.into_iter().map(str::to_owned).collect(),
                invalid: Vec::new(),
                answers: c.answers,
                result: Some(c.result),
            },
            Err(errors) => FormCheck {
                asked: Vec::new(),
                missing: Vec::new(),
                invalid: errors
                    .into_iter()
                    .map(|e| FormAnswerError {
                        item: e.item.to_owned(),
                        code: e.code.to_owned(),
                    })
                    .collect(),
                answers: Answers::new(),
                result: None,
            },
        },
    )
}

/// Checks answers to be saved. A signed form has no open question.
fn check<'d>(
    form: &'d Definition,
    answers: &Answers,
    v: &VisitView,
    sign: bool,
) -> AppResult<Checked<'d>> {
    let checked = catalogue::evaluate(form, answers, subject(v)).map_err(|errors| {
        AppError::invalid(
            "answers",
            errors.first().map_or("form.answer_invalid", |e| e.code),
        )
    })?;
    if sign && !checked.missing.is_empty() {
        return Err(AppError::invalid("answers", "form.incomplete"));
    }
    if checked.answers.is_empty() {
        return Err(AppError::invalid("answers", "form.empty"));
    }
    Ok(checked)
}

/// When it was observed: not in the future, nor before the visit. A clock
/// that runs a little fast is no reason to refuse.
fn observed(at: OffsetDateTime, v: &VisitView) -> AppResult<OffsetDateTime> {
    if at > OffsetDateTime::now_utc() + Duration::minutes(5) {
        return Err(AppError::invalid("observed_at", "form.observed_in_future"));
    }
    // A day of slack covers every time zone.
    if at.date() + Duration::DAY < v.visit_date {
        return Err(AppError::invalid(
            "observed_at",
            "form.observed_before_visit",
        ));
    }
    Ok(at)
}

fn fill(row: &mut RecordRow, checked: Checked<'_>, sign: bool) -> AppResult<()> {
    row.answers = serde_json::to_value(checked.answers).context("form answers")?;
    row.result = serde_json::to_value(&checked.result).context("form result")?;
    let conclusion = &checked.result.conclusion;
    // The most serious alert stands in for a missing conclusion, and lists
    // show its level when it is more serious than the conclusion.
    let alert = checked.result.alerts.iter().max_by_key(|a| a.level);
    let shown = conclusion
        .as_ref()
        .or(alert.filter(|_| checked.missing.is_empty()));
    row.level = shown.map(|c| {
        let level = alert.map_or(c.level, |a| a.level.max(c.level));
        level.as_str().to_owned()
    });
    row.outcome = shown.map(|c| c.label.clone());
    if sign {
        row.status = FormStatus::Signed.as_str().into();
        row.signed_at = Some(OffsetDateTime::now_utc());
    }
    Ok(())
}

/// The form a record was filled with.
async fn definition_of(tx: &mut Tx, row: &RecordRow) -> AppResult<Definition> {
    let stored = repo::definition(tx, &row.definition)
        .await?
        .context("a form record without its definition")?;
    Ok(serde_json::from_value(stored).context("a stored form definition")?)
}

fn entry(r: &RecordRow, title: String, viewer: Uuid) -> FormEntry {
    FormEntry {
        id: r.id,
        visit_id: r.visit_id,
        old_reference: r.old_reference.clone(),
        form: r.form_code.clone(),
        title,
        category: Category::parse(&r.category).unwrap_or(Category::Screening),
        status: FormStatus::parse(&r.status).unwrap_or(FormStatus::Draft),
        outcome: r.outcome.clone(),
        level: r.level.as_deref().and_then(Level::parse),
        author_name: r.author_name.clone(),
        author_profession: r.author_profession.clone(),
        is_mine: r.author_id == viewer,
        series: catalogue::find(&r.form_code).is_some_and(|d| d.series),
        observed_at: r.observed_at,
        created_at: r.created_at,
        signed_at: r.signed_at,
        replaced_by: r.replaced_by,
    }
}

/// The visit of a record to be changed. One imported without its visit was
/// written elsewhere and stays as it came.
fn visit_of(r: &RecordRow) -> AppResult<Uuid> {
    r.visit_id.ok_or(AppError::Conflict("form.not_correctable"))
}

/// The author may still change a draft, or correct or void a signed form
/// within the correction window.
fn changeable(r: &RecordRow, me: Uuid) -> AppResult<()> {
    if r.author_id != me {
        return Err(AppError::Forbidden {
            permission: "emr.form.own".into(),
        });
    }
    if r.status == "voided" || r.replaced_by.is_some() {
        return Err(AppError::Conflict("form.not_correctable"));
    }
    let window = Duration::hours(CORRECTION_WINDOW_HOURS);
    if r.signed_at
        .is_some_and(|t| OffsetDateTime::now_utc() - t >= window)
    {
        return Err(AppError::Conflict("emr.correction_window_passed"));
    }
    Ok(())
}

async fn detail(tx: &mut Tx, p: &Principal, facility: Uuid, id: Uuid) -> AppResult<FormRecord> {
    let me = p.user_id.0;
    let r = repo::get(tx, facility, id)
        .await?
        .filter(|r| r.status != "draft" || r.author_id == me)
        .ok_or(AppError::NotFound("form.record_not_found"))?;
    let v = match r.visit_id {
        Some(id) => Some(
            visits::get(tx, facility, id)
                .await?
                .ok_or(AppError::NotFound("visit.not_found"))?,
        ),
        None => None,
    };
    let pat = patient::get(tx, facility, r.patient_id)
        .await?
        .ok_or(AppError::NotFound("patient.not_found"))?;
    let definition = definition_of(tx, &r).await?;
    if !may_read(p, facility)? && !for_front_office(definition.category) {
        return Err(AppError::NotFound("form.record_not_found"));
    }
    let result: Evaluation =
        serde_json::from_value(r.result.clone()).context("a stored form result")?;
    let answers: Answers =
        serde_json::from_value(r.answers.clone()).context("stored form answers")?;
    let on = match &v {
        Some(v) => v.visit_date,
        None => core::facility_date(tx, facility, r.observed_at).await?,
    };
    let seen = Subject {
        age_months: months_on(pat.birth_date, on),
        sex: &pat.sex,
    };
    let asked = catalogue::evaluate(&definition, &answers, seen)
        .map(|c| c.asked.into_iter().map(str::to_owned).collect())
        .unwrap_or_default();
    let letter = if let (Some(_), Some(v)) = (&definition.letter, &v) {
        let f = core::get_facility(tx, facility)
            .await?
            .ok_or(AppError::NotFound("core.facility_not_found"))?;
        let written = r.signed_at.unwrap_or(r.updated_at).date();
        let facts = facts(v, &pat, &f, &r.author_name, written);
        catalogue::render(&definition, &answers, seen, &facts)
    } else {
        Vec::new()
    };
    Ok(FormRecord {
        asked,
        number: r.number.clone(),
        letter,
        signatures: serde_json::from_value(r.signatures.clone()).context("stored signatures")?,
        entry: entry(&r, definition.title.clone(), me),
        age_months: seen.age_months,
        patient: patient_summary(pat),
        visit_date: on,
        editable: changeable(&r, me).is_ok()
            && may_fill(p, facility, &definition).is_ok()
            && v.as_ref()
                .is_some_and(|v| r.status == "signed" || editable(v)),
        unit_name: v.map(|v| v.unit_name),
        definition,
        answers,
        result,
        replaces: r.replaces,
        correction_reason: r.correction_reason,
        voided_at: r.voided_at,
        voided_by_name: r.voided_by_name,
        void_reason: r.void_reason,
    })
}

async fn log(
    tx: &mut Tx,
    meta: &RequestMeta,
    p: &Principal,
    r: &RecordRow,
    action: &str,
    reason: Option<String>,
) -> AppResult<()> {
    let mut a = audit_for(meta, p, r.facility_id, action, "form_record", r.id);
    a.reason = reason;
    a.details = serde_json::json!({ "form": r.form_code, "visit_id": r.visit_id });
    rosela_db::repo::audit::append(tx, &a).await?;
    Ok(())
}

pub async fn create(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    visit_id: Uuid,
    input: &FormInput,
) -> AppResult<FormRecord> {
    let form = visit_form(&input.form)?;
    may_fill(p, facility, form)?;
    let mut tx = app.facility_tx(facility).await?;
    let v = visit_for_change(&mut tx, facility, visit_id).await?;
    let checked = check(form, &input.answers, &v, input.sign)?;
    let digest = catalogue::digest(form);
    let stored = serde_json::to_value(form).context("form definition")?;
    repo::keep_definition(&mut tx, &digest, &form.code, &stored).await?;
    let me = p.user_id.0;
    let (author_name, author_profession) = emr::author_of(&mut tx, facility, me).await?;
    let now = OffsetDateTime::now_utc();
    let mut row = RecordRow {
        id: Uuid::now_v7(),
        facility_id: facility,
        visit_id: Some(visit_id),
        old_reference: None,
        patient_id: v.patient_id,
        form_code: form.code.clone(),
        category: form.category.as_str().into(),
        definition: digest,
        answers: serde_json::Value::Null,
        result: serde_json::Value::Null,
        outcome: None,
        level: None,
        status: FormStatus::Draft.as_str().into(),
        author_id: me,
        author_name,
        author_profession,
        observed_at: observed(input.observed_at.unwrap_or(now), &v)?,
        created_at: now,
        updated_at: now,
        signed_at: None,
        replaces: None,
        replaced_by: None,
        correction_reason: None,
        voided_at: None,
        voided_by_name: None,
        void_reason: None,
        number: None,
        signatures: signatures(form, &input.signatures, input.sign)?,
    };
    if input.sign {
        row.number = number(&mut tx, facility, form).await?;
    }
    fill(&mut row, checked, input.sign)?;
    repo::insert(&mut tx, &row).await?;
    if input.sign {
        log(&mut tx, meta, p, &row, "emr.form.sign", None).await?;
    }
    let saved = detail(&mut tx, p, facility, row.id).await?;
    tx.commit().await?;
    Ok(saved)
}

/// Saves the author's draft, and signs it when asked to.
pub async fn update(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
    input: &FormUpdate,
) -> AppResult<FormRecord> {
    let mut tx = app.facility_tx(facility).await?;
    let mut row = own_record(&mut tx, p, facility, id).await?;
    if row.status != "draft" {
        return Err(AppError::Conflict("form.already_signed"));
    }
    let v = visit_for_change(&mut tx, facility, visit_of(&row)?).await?;
    let form = definition_of(&mut tx, &row).await?;
    may_fill(p, facility, &form)?;
    fill(
        &mut row,
        check(&form, &input.answers, &v, input.sign)?,
        input.sign,
    )?;
    if let Some(at) = input.observed_at {
        row.observed_at = observed(at, &v)?;
    }
    row.signatures = signatures(&form, &input.signatures, input.sign)?;
    if input.sign {
        row.number = number(&mut tx, facility, &form).await?;
    }
    if !repo::update_draft(&mut tx, &row).await? {
        return Err(AppError::Conflict("form.already_signed"));
    }
    if input.sign {
        log(&mut tx, meta, p, &row, "emr.form.sign", None).await?;
    }
    let saved = detail(&mut tx, p, facility, id).await?;
    tx.commit().await?;
    Ok(saved)
}

/// A record the user wrote and may still change.
async fn own_record(tx: &mut Tx, p: &Principal, facility: Uuid, id: Uuid) -> AppResult<RecordRow> {
    let row = repo::get(tx, facility, id)
        .await?
        // Someone else's draft is not shown to exist.
        .filter(|r| r.status != "draft" || r.author_id == p.user_id.0)
        .ok_or(AppError::NotFound("form.record_not_found"))?;
    changeable(&row, p.user_id.0)?;
    Ok(row)
}

/// Corrects a signed form with a new signed one.
pub async fn correct(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
    input: &FormCorrection,
) -> AppResult<FormRecord> {
    let reason = validate::required("reason", &input.reason, 500)?;
    let mut tx = app.facility_tx(facility).await?;
    let old = own_record(&mut tx, p, facility, id).await?;
    if old.status != "signed" {
        return Err(AppError::Conflict("form.not_correctable"));
    }
    let v = visits::get(&mut tx, facility, visit_of(&old)?)
        .await?
        .ok_or(AppError::NotFound("visit.not_found"))?;
    let form = definition_of(&mut tx, &old).await?;
    may_fill(p, facility, &form)?;
    let mut row = RecordRow {
        id: Uuid::now_v7(),
        replaces: Some(old.id),
        correction_reason: Some(reason.clone()),
        ..old.clone()
    };
    if let Some(at) = input.observed_at {
        row.observed_at = observed(at, &v)?;
    }
    // The number stays, but what changed is signed again.
    row.signatures = signatures(&form, &input.signatures, true)?;
    fill(&mut row, check(&form, &input.answers, &v, true)?, true)?;
    repo::insert(&mut tx, &row).await?;
    if !repo::mark_replaced(&mut tx, facility, old.id, row.id).await? {
        return Err(AppError::Conflict("form.not_correctable"));
    }
    log(&mut tx, meta, p, &row, "emr.form.correct", Some(reason)).await?;
    let saved = detail(&mut tx, p, facility, row.id).await?;
    tx.commit().await?;
    Ok(saved)
}

/// Marks a form as entered in error, or drops a draft.
pub async fn void(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
    input: &FormVoid,
) -> AppResult<FormRecord> {
    let reason = validate::required("reason", &input.reason, 500)?;
    let mut tx = app.facility_tx(facility).await?;
    let row = own_record(&mut tx, p, facility, id).await?;
    let form = definition_of(&mut tx, &row).await?;
    may_fill(p, facility, &form)?;
    let (name, _) = emr::author_of(&mut tx, facility, p.user_id.0).await?;
    if !repo::void(&mut tx, facility, id, &name, &reason).await? {
        return Err(AppError::Conflict("form.not_correctable"));
    }
    log(&mut tx, meta, p, &row, "emr.form.void", Some(reason)).await?;
    let saved = detail(&mut tx, p, facility, id).await?;
    tx.commit().await?;
    Ok(saved)
}

pub async fn get(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
) -> AppResult<FormRecord> {
    may_read(p, facility)?;
    let mut tx = app.facility_tx(facility).await?;
    let found = detail(&mut tx, p, facility, id).await?;
    let r = audit_for(meta, p, facility, "emr.form.read", "form_record", id);
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    tx.commit().await?;
    Ok(found)
}

pub async fn of_visit(
    app: &App,
    p: &Principal,
    facility: Uuid,
    visit_id: Uuid,
) -> AppResult<Vec<FormEntry>> {
    let all = may_read(p, facility)?;
    let mut tx = app.facility_tx(facility).await?;
    if visits::get(&mut tx, facility, visit_id).await?.is_none() {
        return Err(AppError::NotFound("visit.not_found"));
    }
    let me = p.user_id.0;
    Ok(repo::of_visit(&mut tx, facility, visit_id, me)
        .await?
        .iter()
        .map(|r| entry(r, title_of(&r.form_code), me))
        .filter(|e| all || for_front_office(e.category))
        .collect())
}

/// The signed records of one form at a visit, to read side by side.
pub async fn series(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    visit_id: Uuid,
    code: &str,
) -> AppResult<FormSeries> {
    p.require(FacilityId(facility), codes::EMR_READ)?;
    let form = visit_form(code)?;
    let mut tx = app.facility_tx(facility).await?;
    if visits::get(&mut tx, facility, visit_id).await?.is_none() {
        return Err(AppError::NotFound("visit.not_found"));
    }
    let entries = repo::series(&mut tx, facility, visit_id, code)
        .await?
        .into_iter()
        .map(|r| {
            Ok(FormSeriesEntry {
                id: r.id,
                observed_at: r.observed_at,
                author_name: r.author_name,
                answers: serde_json::from_value(r.answers).context("stored form answers")?,
                result: serde_json::from_value(r.result).context("a stored form result")?,
            })
        })
        .collect::<AppResult<_>>()?;
    let mut r = audit_for(meta, p, facility, "emr.form.series", "visit", visit_id);
    r.details = serde_json::json!({ "form": code });
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    tx.commit().await?;
    Ok(FormSeries {
        definition: form.clone(),
        entries,
    })
}

/// The signed forms of a patient over all visits.
pub async fn of_patient(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    patient_id: Uuid,
    form: Option<&str>,
) -> AppResult<Vec<FormEntry>> {
    p.require(FacilityId(facility), codes::EMR_READ)?;
    let mut tx = app.facility_tx(facility).await?;
    if patient::get(&mut tx, facility, patient_id).await?.is_none() {
        return Err(AppError::NotFound("patient.not_found"));
    }
    let rows = repo::of_patient(&mut tx, facility, patient_id, form).await?;
    let r = audit_for(meta, p, facility, "emr.form.history", "patient", patient_id);
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    tx.commit().await?;
    Ok(rows
        .iter()
        .map(|r| entry(r, title_of(&r.form_code), p.user_id.0))
        .collect())
}

pub async fn register(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    q: &FormRegisterQuery,
) -> AppResult<FormRegister> {
    p.require(FacilityId(facility), codes::EMR_READ)?;
    let mut tx = app.facility_tx(facility).await?;
    let (from, to) =
        lookup::period(&mut tx, facility, q.from, q.to, "stats.range_reversed").await?;
    if (to - from).whole_days() >= MAX_DAYS {
        return Err(AppError::invalid("from", "stats.range_too_long"));
    }
    let filter = RegisterFilter {
        facility_id: facility,
        category: q.category.as_str(),
        form_code: q.form.as_deref().filter(|f| !f.is_empty()),
        level: q.level.map(Level::as_str),
        from,
        to,
    };
    let recap: Vec<FormRecap> = repo::recap(&mut tx, filter)
        .await?
        .into_iter()
        .map(|r| FormRecap {
            title: title_of(&r.form_code),
            form: r.form_code,
            level: r.level.as_deref().and_then(Level::parse),
            records: r.records,
            patients: r.patients,
        })
        .collect();
    let items = repo::register(&mut tx, filter, REGISTER_LIMIT)
        .await?
        .into_iter()
        .map(|r| FormRegisterEntry {
            id: r.id,
            visit_id: r.visit_id,
            old_reference: r.old_reference,
            patient_id: r.patient_id,
            mrn: r.mrn,
            patient_name: r.patient_name,
            sex: Sex::parse(&r.sex).unwrap_or(Sex::Unknown),
            age_years: age_on(r.birth_date, r.visit_date),
            visit_date: r.visit_date,
            unit_name: r.unit_name,
            title: title_of(&r.form_code),
            form: r.form_code,
            outcome: r.outcome,
            level: r.level.as_deref().and_then(Level::parse),
            author_name: r.author_name,
            signed_at: r.signed_at,
        })
        .collect();
    let mut r = audit_for(meta, p, facility, "emr.form.register", "facility", facility);
    r.details = serde_json::json!({ "from": from.to_string(), "to": to.to_string() });
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    tx.commit().await?;
    Ok(FormRegister {
        from,
        to,
        total: recap.iter().map(|r| r.records).sum(),
        recap,
        items,
    })
}
