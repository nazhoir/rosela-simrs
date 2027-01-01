// SPDX-License-Identifier: AGPL-3.0-or-later
//! Building work in the facility. Its risk assessments (PCRA, ICRA), rounds
//! and closing checks are quality records; here they come together per
//! project: which class holds, how well the rules are kept, and when the
//! next round is due.

use super::{audit_for, validate};
use crate::dto::{Project, ProjectInput, ProjectRounds};
use crate::state::Tx;
use crate::{App, AppError, AppResult, RequestMeta};
use rosela_auth::authz::Principal;
use rosela_clinical_forms::{Answers, Category, Level, find, tally};
use rosela_db::repo::quality::{self as repo, Filter, ProjectRow, RecordRow};
use rosela_db::repo::{audit, core};
use rosela_domain::ids::FacilityId;
use rosela_domain::permission::codes;
use rosela_domain::quality::ProjectStatus;
use time::{Date, Duration};
use uuid::Uuid;

/// The rounds of one kind: how often they are due and what they found.
fn rounds(
    form: &str,
    records: &[&RecordRow],
    every: Option<i16>,
    p: &ProjectRow,
    today: Date,
) -> ProjectRounds {
    let mine: Vec<&&RecordRow> = records.iter().filter(|r| r.form_code == form).collect();
    let answers: Vec<Answers> = mine
        .iter()
        .filter_map(|r| serde_json::from_value(r.answers.clone()).ok())
        .collect();
    let compliance = find(form)
        .map(|d| tally(d, &answers))
        .and_then(|t| t.rates.first().and_then(|r| r.value));
    let last = mine.iter().map(|r| r.occurred_on).max();
    let next = every
        .filter(|_| p.status == ProjectStatus::Running.as_str())
        .map(|days| match last {
            Some(d) => d + Duration::days(i64::from(days)),
            // The first round is due on the first day.
            None => p.starts_on,
        });
    ProjectRounds {
        count: mine.len(),
        last_on: last,
        next_on: next,
        overdue: next.is_some_and(|d| d < today),
        compliance,
    }
}

fn dto(p: ProjectRow, all: &[RecordRow], today: Date) -> Project {
    // Newest first, as the list of records is.
    let records: Vec<&RecordRow> = all.iter().filter(|r| r.project_id == Some(p.id)).collect();
    let latest = |form: &str| records.iter().find(|r| r.form_code == form);
    let outcome = |form| latest(form).and_then(|r| r.outcome.clone());
    let level = |form| {
        latest(form)
            .and_then(|r| r.level.as_deref())
            .and_then(Level::parse)
    };
    Project {
        icra: outcome("icra"),
        icra_level: level("icra"),
        pcra: outcome("pcra"),
        pcra_level: level("pcra"),
        icra_rounds: rounds("icra_monitoring", &records, p.icra_every_days, &p, today),
        pcra_rounds: rounds("pcra_monitoring", &records, p.pcra_every_days, &p, today),
        icra_closing: outcome("icra_closing"),
        pcra_closing: outcome("pcra_closing"),
        status: ProjectStatus::parse(&p.status).unwrap_or(ProjectStatus::Planned),
        id: p.id,
        name: p.name,
        location: p.location,
        unit_id: p.unit_id,
        unit_name: p.unit_name,
        contractor: p.contractor,
        starts_on: p.starts_on,
        ends_on: p.ends_on,
        icra_every_days: p.icra_every_days,
        pcra_every_days: p.pcra_every_days,
        note: p.note,
    }
}

async fn all(tx: &mut Tx, facility: Uuid) -> AppResult<Vec<Project>> {
    let today = core::facility_today(tx, facility).await?.0;
    let rows = repo::projects(tx, facility).await?;
    let filter = Filter {
        category: Some(Category::Construction.as_str()),
        in_force: true,
        ..Filter::default()
    };
    let records = repo::records(tx, facility, filter).await?;
    Ok(rows.into_iter().map(|p| dto(p, &records, today)).collect())
}

/// Every project with where it stands. Whoever records quality may see
/// them, because a round is recorded for one.
pub async fn projects(app: &App, p: &Principal, facility: Uuid) -> AppResult<Vec<Project>> {
    let f = FacilityId(facility);
    if !p.can(f, codes::QUALITY_READ) {
        p.require(f, codes::QUALITY_CREATE)?;
    }
    let mut tx = app.facility_tx(facility).await?;
    all(&mut tx, facility).await
}

async fn save(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Option<Uuid>,
    input: &ProjectInput,
) -> AppResult<Project> {
    p.require(FacilityId(facility), codes::QUALITY_MANAGE)?;
    if input.ends_on.is_some_and(|d| d < input.starts_on) {
        return Err(AppError::invalid("ends_on", "stats.range_reversed"));
    }
    let every = |field, days: Option<i16>| match days {
        Some(d) if !(1..=90).contains(&d) => {
            Err(AppError::invalid(field, "quality.interval_invalid"))
        }
        d => Ok(d),
    };
    let row = ProjectRow {
        id: id.unwrap_or_else(Uuid::now_v7),
        name: validate::required("name", &input.name, 200)?,
        location: validate::required("location", &input.location, 200)?,
        unit_id: input.unit_id,
        unit_name: None,
        contractor: validate::optional("contractor", input.contractor.as_deref(), 200)?,
        starts_on: input.starts_on,
        ends_on: input.ends_on,
        status: input.status.as_str().to_owned(),
        icra_every_days: every("icra_every_days", input.icra_every_days)?,
        pcra_every_days: every("pcra_every_days", input.pcra_every_days)?,
        note: validate::optional("note", input.note.as_deref(), 1000)?,
    };
    let mut tx = app.facility_tx(facility).await?;
    if let Some(unit) = input.unit_id {
        core::get_unit(&mut tx, facility, unit)
            .await?
            .ok_or(AppError::invalid("unit_id", "core.unit_not_found"))?;
    }
    if id.is_none() {
        repo::insert_project(&mut tx, facility, &row, p.user_id.0).await?;
    } else if !repo::update_project(&mut tx, facility, &row).await? {
        return Err(AppError::NotFound("quality.project_not_found"));
    }
    let mut r = audit_for(
        meta,
        p,
        facility,
        "quality.project.save",
        "quality_project",
        row.id,
    );
    r.details = serde_json::json!({ "name": row.name, "status": row.status });
    audit::append(&mut tx, &r).await?;
    let saved = all(&mut tx, facility)
        .await?
        .into_iter()
        .find(|x| x.id == row.id)
        .ok_or(AppError::NotFound("quality.project_not_found"))?;
    tx.commit().await?;
    Ok(saved)
}

pub async fn create_project(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    input: &ProjectInput,
) -> AppResult<Project> {
    save(app, meta, p, facility, None, input).await
}

pub async fn update_project(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
    input: &ProjectInput,
) -> AppResult<Project> {
    save(app, meta, p, facility, Some(id), input).await
}
