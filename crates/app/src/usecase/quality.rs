// SPDX-License-Identifier: AGPL-3.0-or-later
//! Quality and safety: incidents and accidents, audits, surveillance of
//! infections, and water and waste, on the engine of the clinical forms.
//!
//! Anyone may report; everyone sees their own records and the quality team
//! sees all. A record does not change: one entered in error is voided and
//! entered again. An incident stays open until the quality team closes it.

use super::forms::definition;
use super::{audit_for, lookup, validate};
use crate::dto::{
    FollowUp, FollowUpInput, FormAnswerError, FormAnswers, FormCheck, FormVoid, QualityEntry,
    QualityInput, QualityPeriod, QualityQuery, QualityRecord, QualityStatus, QualitySummary,
    QualitySummaryQuery, QualitySummaryRow, QualityTally,
};
use crate::state::Tx;
use crate::{App, AppError, AppResult, RequestMeta};
use anyhow::Context;
use rosela_auth::authz::Principal;
use rosela_clinical_forms::{
    self as catalogue, Answers, Category, Definition, Level, Scope, Subject,
};
use rosela_db::repo::quality::{self as repo, Filter, RecordRow};
use rosela_db::repo::{core, emr, forms, patient};
use rosela_domain::emr::CORRECTION_WINDOW_HOURS;
use rosela_domain::ids::FacilityId;
use rosela_domain::permission::codes;
use std::collections::{BTreeMap, BTreeSet};
use time::{Date, Duration, OffsetDateTime};
use uuid::Uuid;

const MAX_DAYS: i64 = 366;
const MAX_SUMMARY_DAYS: i64 = 5 * 366;
/// Most records a list shows.
const LIST_LIMIT: i64 = 2000;

/// These forms are about no patient in particular.
const NOBODY: Subject<'static> = Subject {
    age_months: 0,
    sex: "unknown",
};

fn form(code: &str) -> AppResult<&'static Definition> {
    definition(code).and_then(|d| match d.scope {
        Scope::Facility => Ok(d),
        Scope::Visit => Err(AppError::NotFound("form.not_found")),
    })
}

/// Whose records the viewer sees: everyone's (`None`), or only their own.
fn whose(p: &Principal, facility: Uuid) -> AppResult<Option<Uuid>> {
    let f = FacilityId(facility);
    if p.can(f, codes::QUALITY_READ) {
        return Ok(None);
    }
    p.require(f, codes::QUALITY_CREATE)?;
    Ok(Some(p.user_id.0))
}

/// What the answers come to, without saving anything.
pub fn evaluate(
    p: &Principal,
    facility: Uuid,
    code: &str,
    input: &FormAnswers,
) -> AppResult<FormCheck> {
    p.require(FacilityId(facility), codes::QUALITY_CREATE)?;
    let form = form(code)?;
    Ok(match catalogue::evaluate(form, &input.answers, NOBODY) {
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
    })
}

fn entry(r: &RecordRow) -> AppResult<QualityEntry> {
    Ok(QualityEntry {
        id: r.id,
        form: r.form_code.clone(),
        title: definition(&r.form_code).map_or_else(|_| r.form_code.clone(), |d| d.title.clone()),
        category: Category::parse(&r.category).unwrap_or(Category::Incident),
        occurred_on: r.occurred_on,
        unit_id: r.unit_id,
        unit_name: r.unit_name.clone(),
        mrn: r.mrn.clone(),
        patient_name: r.patient_name.clone(),
        outcome: r.outcome.clone(),
        level: r.level.as_deref().and_then(Level::parse),
        status: QualityStatus::parse(&r.status),
        author_name: r.author_name.clone(),
        project_id: r.project_id,
        project_name: r.project_name.clone(),
        created_at: r.created_at,
        answers: serde_json::from_value(r.answers.clone()).context("stored form answers")?,
    })
}

async fn one(tx: &mut Tx, p: &Principal, facility: Uuid, id: Uuid) -> AppResult<RecordRow> {
    let filter = Filter {
        id: Some(id),
        created_by: whose(p, facility)?,
        ..Filter::default()
    };
    repo::records(tx, facility, filter)
        .await?
        .pop()
        .ok_or(AppError::NotFound("form.record_not_found"))
}

fn voidable(p: &Principal, r: &RecordRow) -> bool {
    let recent =
        OffsetDateTime::now_utc() - r.created_at < Duration::hours(CORRECTION_WINDOW_HOURS);
    r.status != "voided"
        && (p.can(FacilityId(r.facility_id), codes::QUALITY_MANAGE)
            || (r.created_by == p.user_id.0 && recent))
}

async fn detail(tx: &mut Tx, p: &Principal, r: &RecordRow) -> AppResult<QualityRecord> {
    let stored = forms::definition(tx, &r.definition)
        .await?
        .context("a quality record without its definition")?;
    let follow_ups = repo::follow_ups(tx, r.facility_id, r.id)
        .await?
        .into_iter()
        .map(|f| FollowUp {
            note: f.note,
            author_name: f.author_name,
            created_at: f.created_at,
        })
        .collect();
    Ok(QualityRecord {
        entry: entry(r)?,
        definition: serde_json::from_value(stored).context("a stored form definition")?,
        result: serde_json::from_value(r.result.clone()).context("a stored form result")?,
        follow_ups,
        voided_at: r.voided_at,
        voided_by_name: r.voided_by_name.clone(),
        void_reason: r.void_reason.clone(),
        voidable: voidable(p, r),
    })
}

async fn log(
    tx: &mut Tx,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    action: &str,
    id: Uuid,
    reason: Option<String>,
) -> AppResult<()> {
    let mut a = audit_for(meta, p, facility, action, "quality_record", id);
    a.reason = reason;
    rosela_db::repo::audit::append(tx, &a).await?;
    Ok(())
}

pub async fn create(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    input: &QualityInput,
) -> AppResult<QualityRecord> {
    p.require(FacilityId(facility), codes::QUALITY_CREATE)?;
    let form = form(&input.form)?;
    let checked = catalogue::evaluate(form, &input.answers, NOBODY).map_err(|errors| {
        AppError::invalid(
            "answers",
            errors.first().map_or("form.answer_invalid", |e| e.code),
        )
    })?;
    if !checked.missing.is_empty() {
        return Err(AppError::invalid("answers", "form.incomplete"));
    }
    let mut tx = app.facility_tx(facility).await?;
    if input.occurred_on > core::facility_today(&mut tx, facility).await?.0 {
        return Err(AppError::invalid("occurred_on", "form.observed_in_future"));
    }
    if let Some(unit) = input.unit_id {
        core::get_unit(&mut tx, facility, unit)
            .await?
            .ok_or(AppError::NotFound("core.unit_not_found"))?;
    }
    if let Some(id) = input.patient_id {
        patient::get(&mut tx, facility, id)
            .await?
            .ok_or(AppError::NotFound("patient.not_found"))?;
    }
    let building = form.category == Category::Construction;
    match input.project_id {
        Some(id) if building => {
            repo::projects(&mut tx, facility)
                .await?
                .iter()
                .find(|x| x.id == id)
                .ok_or(AppError::NotFound("quality.project_not_found"))?;
        }
        None if !building => {}
        _ => return Err(AppError::invalid("project_id", "quality.project_mismatch")),
    }
    let digest = catalogue::digest(form);
    let stored = serde_json::to_value(form).context("form definition")?;
    forms::keep_definition(&mut tx, &digest, &form.code, &stored).await?;
    let (author_name, _) = emr::author_of(&mut tx, facility, p.user_id.0).await?;
    let alert = checked.result.alerts.iter().max_by_key(|a| a.level);
    let shown = checked.result.conclusion.as_ref().or(alert);
    let status = if form.category == Category::Incident {
        QualityStatus::Open
    } else {
        QualityStatus::Closed
    };
    let id = Uuid::now_v7();
    let row = RecordRow {
        id,
        facility_id: facility,
        form_code: form.code.clone(),
        category: form.category.as_str().into(),
        definition: digest,
        occurred_on: input.occurred_on,
        unit_id: input.unit_id,
        unit_name: None,
        patient_id: input.patient_id,
        mrn: None,
        patient_name: None,
        outcome: shown.map(|o| o.label.clone()),
        level: shown.map(|o| o.level.as_str().to_owned()),
        result: serde_json::to_value(&checked.result).context("form result")?,
        answers: serde_json::to_value(checked.answers).context("form answers")?,
        status: status.as_str().into(),
        created_at: OffsetDateTime::now_utc(),
        created_by: p.user_id.0,
        author_name,
        voided_at: None,
        voided_by_name: None,
        void_reason: None,
        project_id: input.project_id,
        project_name: None,
    };
    repo::insert(&mut tx, &row).await?;
    log(
        &mut tx,
        meta,
        p,
        facility,
        "quality.record.create",
        id,
        None,
    )
    .await?;
    let row = one(&mut tx, p, facility, id).await?;
    let saved = detail(&mut tx, p, &row).await?;
    tx.commit().await?;
    Ok(saved)
}

pub async fn list(
    app: &App,
    p: &Principal,
    facility: Uuid,
    q: &QualityQuery,
) -> AppResult<Vec<QualityEntry>> {
    let created_by = whose(p, facility)?;
    let mut tx = app.facility_tx(facility).await?;
    let (from, to) = period(&mut tx, facility, q.from, q.to, MAX_DAYS).await?;
    let filter = Filter {
        category: q.category.map(Category::as_str),
        form_code: q.form.as_deref().filter(|f| !f.is_empty()),
        unit_id: q.unit_id,
        level: q.level.map(Level::as_str),
        project_id: q.project_id,
        from: Some(from),
        to: Some(to),
        created_by,
        limit: Some(LIST_LIMIT),
        ..Filter::default()
    };
    repo::records(&mut tx, facility, filter)
        .await?
        .iter()
        .map(entry)
        .collect()
}

async fn period(
    tx: &mut Tx,
    facility: Uuid,
    from: Option<Date>,
    to: Option<Date>,
    days: i64,
) -> AppResult<(Date, Date)> {
    let (from, to) = lookup::period(tx, facility, from, to, "stats.range_reversed").await?;
    if (to - from).whole_days() >= days {
        return Err(AppError::invalid("from", "stats.range_too_long"));
    }
    Ok((from, to))
}

/// One record. Opening it is logged, as it may name a patient.
pub async fn get(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
) -> AppResult<QualityRecord> {
    let mut tx = app.facility_tx(facility).await?;
    let row = one(&mut tx, p, facility, id).await?;
    let found = detail(&mut tx, p, &row).await?;
    log(&mut tx, meta, p, facility, "quality.record.read", id, None).await?;
    tx.commit().await?;
    Ok(found)
}

pub async fn follow_up(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
    input: &FollowUpInput,
) -> AppResult<QualityRecord> {
    p.require(FacilityId(facility), codes::QUALITY_MANAGE)?;
    let note = validate::required("note", &input.note, 4000)?;
    let mut tx = app.facility_tx(facility).await?;
    let row = one(&mut tx, p, facility, id).await?;
    if row.status != "open" {
        return Err(AppError::Conflict("quality.not_open"));
    }
    let (name, _) = emr::author_of(&mut tx, facility, p.user_id.0).await?;
    repo::insert_follow_up(&mut tx, facility, id, &note, (p.user_id.0, &name)).await?;
    let action = if input.close {
        repo::close(&mut tx, facility, id).await?;
        "quality.record.close"
    } else {
        "quality.record.follow_up"
    };
    log(&mut tx, meta, p, facility, action, id, None).await?;
    let row = one(&mut tx, p, facility, id).await?;
    let saved = detail(&mut tx, p, &row).await?;
    tx.commit().await?;
    Ok(saved)
}

/// Marks a record as entered in error: its author within 2 x 24 hours, the
/// quality team at any time.
pub async fn void(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
    input: &FormVoid,
) -> AppResult<QualityRecord> {
    let reason = validate::required("reason", &input.reason, 500)?;
    let mut tx = app.facility_tx(facility).await?;
    let row = one(&mut tx, p, facility, id).await?;
    if !voidable(p, &row) {
        return Err(AppError::Conflict("quality.not_voidable"));
    }
    let (name, _) = emr::author_of(&mut tx, facility, p.user_id.0).await?;
    if !repo::void(&mut tx, facility, id, &name, &reason).await? {
        return Err(AppError::Conflict("quality.not_voidable"));
    }
    let done = Some(reason);
    log(&mut tx, meta, p, facility, "quality.record.void", id, done).await?;
    let row = one(&mut tx, p, facility, id).await?;
    let saved = detail(&mut tx, p, &row).await?;
    tx.commit().await?;
    Ok(saved)
}

// ----- summary --------------------------------------------------------------------

struct Counted {
    period: String,
    label: Option<String>,
    answers: Answers,
}

fn tally<'a>(form: &Definition, records: impl Iterator<Item = &'a Counted>) -> QualityTally {
    let answers: Vec<Answers> = records.map(|r| r.answers.clone()).collect();
    let t = catalogue::tally(form, &answers);
    QualityTally {
        records: i64::try_from(t.records).unwrap_or(i64::MAX),
        totals: t.totals.into_iter().collect(),
        rates: t
            .rates
            .into_iter()
            .filter_map(|r| Some((r.measure, r.value?)))
            .collect(),
    }
}

/// Records of a form counted per day, month or year, by unit, level or the
/// answers to a question. A question with several answers counts a record
/// under each of them, so its rows can add up to more than the total.
pub async fn summary(
    app: &App,
    p: &Principal,
    facility: Uuid,
    q: &QualitySummaryQuery,
) -> AppResult<QualitySummary> {
    p.require(FacilityId(facility), codes::QUALITY_READ)?;
    let form = form(&q.form)?;
    let by = q.by.as_deref().filter(|b| !b.is_empty());
    if by.is_some_and(|b| b != "unit" && b != "level" && !form.items().any(|i| i.id == b)) {
        return Err(AppError::invalid("by", "quality.unknown_question"));
    }
    let mut tx = app.facility_tx(facility).await?;
    let (from, to) = period(&mut tx, facility, q.from, q.to, MAX_SUMMARY_DAYS).await?;
    let filter = Filter {
        form_code: Some(&form.code),
        unit_id: q.unit_id,
        from: Some(from),
        to: Some(to),
        in_force: true,
        ..Filter::default()
    };
    let mut records: Vec<Counted> = Vec::new();
    let mut counted: Vec<Counted> = Vec::new();
    for r in repo::records(&mut tx, facility, filter).await? {
        let answers: Answers = serde_json::from_value(r.answers).context("stored form answers")?;
        let day = r.occurred_on.to_string();
        let length = match q.period {
            QualityPeriod::Day => 10,
            QualityPeriod::Month => 7,
            QualityPeriod::Year => 4,
        };
        let period = day.get(..length).unwrap_or(&day).to_owned();
        let labels: Vec<Option<String>> = match by {
            None => vec![None],
            Some("unit") => vec![r.unit_name],
            Some("level") => vec![r.outcome],
            Some(item) => match answers.get(item) {
                None => vec![None],
                Some(serde_json::Value::Array(list)) => list
                    .iter()
                    .filter_map(|v| v.as_str())
                    .map(|v| Some(catalogue::label_of(form, item, v)))
                    .collect(),
                Some(serde_json::Value::Bool(b)) => {
                    vec![Some(if *b { "Ya" } else { "Tidak" }.to_owned())]
                }
                Some(serde_json::Value::String(s)) => {
                    vec![Some(catalogue::label_of(form, item, s))]
                }
                Some(other) => vec![Some(other.to_string())],
            },
        };
        for label in labels {
            counted.push(Counted {
                period: period.clone(),
                label,
                answers: answers.clone(),
            });
        }
        records.push(Counted {
            period,
            label: None,
            answers,
        });
    }
    let periods: Vec<String> = records
        .iter()
        .map(|r| r.period.clone())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    let mut groups: BTreeMap<Option<String>, Vec<&Counted>> = BTreeMap::new();
    for r in &counted {
        groups.entry(r.label.clone()).or_default().push(r);
    }
    let rows = groups
        .into_iter()
        .map(|(label, mine)| QualitySummaryRow {
            label,
            cells: periods
                .iter()
                .map(|p| tally(form, mine.iter().copied().filter(|r| &r.period == p)))
                .collect(),
            total: tally(form, mine.iter().copied()),
        })
        .collect();
    Ok(QualitySummary {
        from,
        to,
        periods,
        rows,
        total: tally(form, records.iter()),
    })
}
