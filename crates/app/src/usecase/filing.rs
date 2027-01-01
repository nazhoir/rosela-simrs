// SPDX-License-Identifier: AGPL-3.0-or-later
//! Paper medical record folders: where they are, who has them, and how long
//! they are kept.
//!
//! Nothing here deletes or hides an electronic record. What is recorded as
//! destroyed is paper.

use super::{audit_for, lookup, validate};
use crate::dto::{
    DisposedFolder, FilingPeriod, FolderDisposal, FolderDisposalInput, FolderLoan, FolderLoanInput,
    FolderLoanReturn, FolderMoveInput, FolderSummary, FoldersChanged, RecordCompleteness,
    RecordCompletenessQuery, RecordFolder, RecordFolderInput, RecordFolderQuery, RegisterFolders,
    RetentionSetting, RetireFolders, VisitFolder, VisitFolderQuery,
};
use crate::state::Tx;
use crate::{App, AppError, AppResult, RequestMeta};
use rosela_auth::authz::Principal;
use rosela_db::repo::filing::{
    self as repo, CompletenessFilter, DisposalRow, FolderFilter, FolderRow, LoanRow, NewLoan,
    VisitFilter, VisitFolderRow,
};
use rosela_db::repo::{audit, core};
use rosela_domain::filing::{
    ELECTRONIC_KEEP_YEARS, FolderMove, FolderState, FolderStatus, RetentionGroup, still_since,
};
use rosela_domain::ids::FacilityId;
use rosela_domain::permission::codes;
use rosela_domain::visit::Payer;
use serde_json::{Value, json};
use time::{Date, OffsetDateTime};
use uuid::Uuid;

const REVERSED: &str = "stats.range_reversed";
/// How many folders one request may name.
const MANY: usize = 500;

async fn log(
    tx: &mut Tx,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    action: &str,
    on: (&str, Uuid),
    details: Value,
) -> AppResult<()> {
    let mut r = audit_for(meta, p, facility, action, on.0, on.1);
    r.details = details;
    audit::append(tx, &r).await?;
    Ok(())
}

fn search(q: Option<&String>) -> Option<&str> {
    q.map(|s| s.trim()).filter(|s| !s.is_empty())
}

/// The days asked for; without dates, today alone.
async fn days(
    tx: &mut Tx,
    facility: Uuid,
    from: Option<Date>,
    to: Option<Date>,
) -> AppResult<(Date, Date)> {
    let to = lookup::day_or_today(tx, facility, to).await?;
    lookup::period(tx, facility, from.or(Some(to)), Some(to), REVERSED).await
}

fn payer(v: &str) -> Payer {
    Payer::parse(v).unwrap_or(Payer::SelfPay)
}

// ----- folders ----------------------------------------------------------------

fn folder_dto(r: FolderRow) -> RecordFolder {
    let out = r
        .last_move
        .as_deref()
        .and_then(FolderMove::parse)
        .is_some_and(FolderMove::is_out);
    RecordFolder {
        patient_id: r.patient_id,
        mrn: r.mrn,
        full_name: r.full_name,
        birth_date: r.birth_date,
        status: r.status.as_deref().and_then(FolderStatus::parse),
        place: r.place,
        hold_reason: r.hold_reason,
        last_visit: r.last_visit,
        scans: r.scans,
        away_to: r.moved_to.filter(|_| out),
        borrower: r.borrower,
    }
}

async fn years(tx: &mut Tx, facility: Uuid) -> AppResult<RetentionSetting> {
    let (active_years, keep_years) = repo::setting(tx, facility)
        .await?
        .unwrap_or((5, ELECTRONIC_KEEP_YEARS));
    Ok(RetentionSetting {
        active_years,
        keep_years,
    })
}

pub async fn folders(
    app: &App,
    p: &Principal,
    facility: Uuid,
    q: &RecordFolderQuery,
) -> AppResult<Vec<RecordFolder>> {
    p.require(FacilityId(facility), codes::FOLDER_READ)?;
    let mut tx = app.facility_tx(facility).await?;
    let filter = FolderFilter {
        id: None,
        search: search(q.q.as_ref()),
        group: q.group.map(RetentionGroup::as_str),
        still_since: due(&mut tx, facility, q.group).await?,
    };
    if filter.search.is_none() && filter.group.is_none() {
        return Err(AppError::invalid("q", "common.required"));
    }
    let rows = repo::folders(&mut tx, facility, filter).await?;
    Ok(rows.into_iter().map(folder_dto).collect())
}

/// The day a group's last visit may not be after.
async fn due(
    tx: &mut Tx,
    facility: Uuid,
    group: Option<RetentionGroup>,
) -> AppResult<Option<Date>> {
    let today = core::facility_today(tx, facility).await?.0;
    let years = years(tx, facility).await?;
    Ok(match group {
        Some(RetentionGroup::ToInactive) => Some(still_since(today, years.active_years)),
        Some(RetentionGroup::ToDestroy) => Some(still_since(today, years.keep_years)),
        _ => None,
    })
}

async fn folder_row(tx: &mut Tx, facility: Uuid, patient_id: Uuid) -> AppResult<FolderRow> {
    let filter = FolderFilter {
        id: Some(patient_id),
        ..FolderFilter::default()
    };
    repo::folders(tx, facility, filter)
        .await?
        .pop()
        .ok_or(AppError::NotFound("patient.not_found"))
}

pub async fn save_folder(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    patient_id: Uuid,
    i: &RecordFolderInput,
) -> AppResult<RecordFolder> {
    p.require(FacilityId(facility), codes::FOLDER_MANAGE)?;
    let place = validate::optional("place", i.place.as_deref(), 200)?;
    let hold = validate::optional("hold_reason", i.hold_reason.as_deref(), 500)?;
    let status = if i.is_active {
        FolderStatus::Active
    } else {
        FolderStatus::Inactive
    };
    let mut tx = app.facility_tx(facility).await?;
    repo::lock_folders(&mut tx, facility, &[patient_id]).await?;
    let old = folder_row(&mut tx, facility, patient_id).await?;
    let retired = !i.is_active && old.status.as_deref() != Some(FolderStatus::Inactive.as_str());
    if retired || hold != old.hold_reason {
        p.require(FacilityId(facility), codes::RETENTION_MANAGE)?;
    }
    if retired && old.status.as_deref() == Some(FolderStatus::Destroyed.as_str()) {
        return Err(AppError::Conflict("filing.folder_destroyed"));
    }
    let now = (status.as_str(), place.as_deref(), hold.as_deref());
    repo::save_folder(&mut tx, facility, patient_id, now, p.user_id.0).await?;
    log(
        &mut tx,
        meta,
        p,
        facility,
        "filing.folder.save",
        ("patient", patient_id),
        json!({ "status": status, "held": hold.is_some(), "was": old.status }),
    )
    .await?;
    let row = folder_row(&mut tx, facility, patient_id).await?;
    tx.commit().await?;
    Ok(folder_dto(row))
}

pub async fn register_folders(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    i: &RegisterFolders,
) -> AppResult<FoldersChanged> {
    p.require(FacilityId(facility), codes::RETENTION_MANAGE)?;
    let mut tx = app.facility_tx(facility).await?;
    let folders = repo::register_all(&mut tx, facility, i.until, p.user_id.0).await?;
    log(
        &mut tx,
        meta,
        p,
        facility,
        "filing.folder.register",
        ("facility", facility),
        json!({ "until": i.until.to_string(), "folders": folders }),
    )
    .await?;
    tx.commit().await?;
    Ok(FoldersChanged { folders })
}

fn named(ids: &[Uuid]) -> AppResult<Vec<Uuid>> {
    let mut ids = ids.to_vec();
    ids.sort_unstable();
    ids.dedup();
    if ids.is_empty() {
        return Err(AppError::invalid("patient_ids", "common.required"));
    }
    if ids.len() > MANY {
        return Err(AppError::invalid("patient_ids", "filing.too_many"));
    }
    Ok(ids)
}

pub async fn retire_folders(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    i: &RetireFolders,
) -> AppResult<FoldersChanged> {
    p.require(FacilityId(facility), codes::RETENTION_MANAGE)?;
    let ids = named(&i.patient_ids)?;
    let place = validate::optional("place", i.place.as_deref(), 200)?;
    let mut tx = app.facility_tx(facility).await?;
    let folders = repo::retire(&mut tx, facility, &ids, place.as_deref(), p.user_id.0).await?;
    log(
        &mut tx,
        meta,
        p,
        facility,
        "filing.folder.retire",
        ("facility", facility),
        json!({ "patients": ids, "folders": folders }),
    )
    .await?;
    tx.commit().await?;
    Ok(FoldersChanged { folders })
}

// ----- the way of a folder for a visit --------------------------------------------

fn visit_dto(r: VisitFolderRow) -> VisitFolder {
    let last = r.last_move.as_deref().and_then(FolderMove::parse);
    VisitFolder {
        visit_id: r.visit_id,
        patient_id: r.patient_id,
        mrn: r.mrn,
        full_name: r.full_name,
        unit: r.unit,
        payer: payer(&r.payer),
        registered_at: r.registered_at,
        is_inpatient: r.is_inpatient,
        folder_status: r.folder_status.as_deref().and_then(FolderStatus::parse),
        place: r.place,
        sent_at: r.sent_at,
        received_at: r.received_at,
        to_ward_at: r.to_ward_at,
        returned_at: r.returned_at,
        prepare_minutes: r
            .sent_at
            .map(|at| (at - r.registered_at).whole_minutes().max(0)),
        last_move: last,
        last_at: r.last_at,
        last_by: r.last_by,
        last_note: r.last_note,
        next: FolderMove::ALL
            .iter()
            .copied()
            .filter(|m| m.may_follow(last) && (r.borrower.is_none() || *m != FolderMove::Sent))
            .collect(),
        borrower: r.borrower,
    }
}

pub async fn visits(
    app: &App,
    p: &Principal,
    facility: Uuid,
    q: &VisitFolderQuery,
) -> AppResult<Vec<VisitFolder>> {
    p.require(FacilityId(facility), codes::FOLDER_READ)?;
    let mut tx = app.facility_tx(facility).await?;
    let filter = VisitFilter {
        id: None,
        period: Some(days(&mut tx, facility, q.from, q.to).await?),
        unit_id: q.unit_id,
        search: search(q.q.as_ref()),
        state: q.state.map(FolderState::as_str),
    };
    let rows = repo::visits(&mut tx, facility, filter).await?;
    Ok(rows.into_iter().map(visit_dto).collect())
}

async fn visit_row(tx: &mut Tx, facility: Uuid, visit_id: Uuid) -> AppResult<VisitFolderRow> {
    let filter = VisitFilter {
        id: Some(visit_id),
        ..VisitFilter::default()
    };
    repo::visits(tx, facility, filter)
        .await?
        .pop()
        .ok_or(AppError::NotFound("visit.not_found"))
}

pub async fn move_folder(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    visit_id: Uuid,
    i: &FolderMoveInput,
) -> AppResult<VisitFolder> {
    p.require(FacilityId(facility), codes::FOLDER_MANAGE)?;
    let note = validate::optional("note", i.note.as_deref(), 300)?;
    let by = p.user_id.0;
    let mut tx = app.facility_tx(facility).await?;
    let patient_id = visit_row(&mut tx, facility, visit_id).await?.patient_id;
    repo::use_folder(&mut tx, facility, patient_id, by).await?;
    repo::lock_folders(&mut tx, facility, &[patient_id]).await?;
    let old = visit_row(&mut tx, facility, visit_id).await?;
    if i.kind == FolderMove::Sent && old.borrower.is_some() {
        return Err(AppError::Conflict("filing.on_loan"));
    }
    if !i
        .kind
        .may_follow(old.last_move.as_deref().and_then(FolderMove::parse))
    {
        return Err(AppError::Conflict("filing.move_not_possible"));
    }
    let at = OffsetDateTime::now_utc();
    let moved = (by, at, note.as_deref());
    repo::add_movement(&mut tx, facility, visit_id, i.kind.as_str(), moved).await?;
    // There is one folder: back on its shelf, it is back from everywhere.
    if i.kind == FolderMove::Returned {
        for other in repo::others_out(&mut tx, facility, patient_id, visit_id).await? {
            repo::add_movement(&mut tx, facility, other, i.kind.as_str(), moved).await?;
        }
    }
    log(
        &mut tx,
        meta,
        p,
        facility,
        "filing.folder.move",
        ("visit", visit_id),
        json!({ "kind": i.kind }),
    )
    .await?;
    let row = visit_row(&mut tx, facility, visit_id).await?;
    tx.commit().await?;
    Ok(visit_dto(row))
}

/// Takes back the latest move of a visit, when the wrong button was pressed.
pub async fn undo_move(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    visit_id: Uuid,
) -> AppResult<VisitFolder> {
    p.require(FacilityId(facility), codes::FOLDER_MANAGE)?;
    let mut tx = app.facility_tx(facility).await?;
    let patient_id = visit_row(&mut tx, facility, visit_id).await?.patient_id;
    repo::lock_folders(&mut tx, facility, &[patient_id]).await?;
    let kind = repo::undo_movement(&mut tx, facility, visit_id, p.user_id.0)
        .await?
        .ok_or(AppError::Conflict("filing.move_not_possible"))?;
    log(
        &mut tx,
        meta,
        p,
        facility,
        "filing.folder.undo",
        ("visit", visit_id),
        json!({ "kind": kind }),
    )
    .await?;
    let row = visit_row(&mut tx, facility, visit_id).await?;
    tx.commit().await?;
    Ok(visit_dto(row))
}

pub async fn summary(
    app: &App,
    p: &Principal,
    facility: Uuid,
    q: &FilingPeriod,
) -> AppResult<Vec<FolderSummary>> {
    p.require(FacilityId(facility), codes::FOLDER_READ)?;
    let mut tx = app.facility_tx(facility).await?;
    let period = lookup::period(&mut tx, facility, q.from, q.to, REVERSED).await?;
    let rows = repo::summary(&mut tx, facility, period).await?;
    Ok(rows
        .into_iter()
        .map(|r| FolderSummary {
            unit: r.unit,
            visits: r.visits,
            sent: r.sent,
            received: r.received,
            to_ward: r.to_ward,
            returned: r.returned,
            missing: r.missing,
            out: r.out,
            prepare_average: r.prepare_average,
            prepare_median: r.prepare_median,
            away_average: r.away_average,
        })
        .collect())
}

// ----- loans ----------------------------------------------------------------------

fn loan_dto(r: LoanRow, today: Date) -> FolderLoan {
    FolderLoan {
        id: r.id,
        patient_id: r.patient_id,
        mrn: r.mrn,
        full_name: r.full_name,
        borrower: r.borrower,
        unit: r.unit,
        purpose: r.purpose,
        lent_at: r.lent_at,
        lent_by: r.lent_by,
        due_on: r.due_on,
        is_late: r.returned_at.is_none() && r.due_on < today,
        returned_at: r.returned_at,
        returned_by: r.returned_by,
        return_note: r.return_note,
    }
}

/// With dates, the loans that began then; without, those still open.
pub async fn loans(
    app: &App,
    p: &Principal,
    facility: Uuid,
    q: &FilingPeriod,
) -> AppResult<Vec<FolderLoan>> {
    p.require(FacilityId(facility), codes::FOLDER_READ)?;
    let mut tx = app.facility_tx(facility).await?;
    let period = if q.from.is_none() && q.to.is_none() {
        None
    } else {
        Some(lookup::period(&mut tx, facility, q.from, q.to, REVERSED).await?)
    };
    let today = core::facility_today(&mut tx, facility).await?.0;
    let rows = repo::loans(&mut tx, facility, None, period).await?;
    Ok(rows.into_iter().map(|r| loan_dto(r, today)).collect())
}

async fn one_loan(tx: &mut Tx, facility: Uuid, id: Uuid) -> AppResult<FolderLoan> {
    let today = core::facility_today(tx, facility).await?.0;
    repo::loans(tx, facility, Some(id), None)
        .await?
        .pop()
        .map(|r| loan_dto(r, today))
        .ok_or(AppError::NotFound("filing.loan_not_found"))
}

pub async fn lend(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    i: &FolderLoanInput,
) -> AppResult<FolderLoan> {
    p.require(FacilityId(facility), codes::FOLDER_MANAGE)?;
    let borrower = validate::required("borrower", &i.borrower, 200)?;
    let purpose = validate::required("purpose", &i.purpose, 300)?;
    let by = p.user_id.0;
    let mut tx = app.facility_tx(facility).await?;
    if i.due_on < core::facility_today(&mut tx, facility).await?.0 {
        return Err(AppError::invalid("due_on", "filing.due_in_past"));
    }
    if let Some(unit) = i.unit_id {
        core::get_unit(&mut tx, facility, unit)
            .await?
            .ok_or(AppError::invalid("unit_id", "core.unit_not_found"))?;
    }
    let status = folder_row(&mut tx, facility, i.patient_id).await?.status;
    if status.as_deref() == Some(FolderStatus::Destroyed.as_str()) {
        return Err(AppError::Conflict("filing.folder_destroyed"));
    }
    if status.is_none() {
        repo::use_folder(&mut tx, facility, i.patient_id, by).await?;
    }
    repo::lock_folders(&mut tx, facility, &[i.patient_id]).await?;
    let now = folder_dto(folder_row(&mut tx, facility, i.patient_id).await?);
    if now.borrower.is_some() {
        return Err(AppError::Conflict("filing.on_loan"));
    }
    if now.away_to.is_some() {
        return Err(AppError::Conflict("filing.folder_out"));
    }
    if now.status == Some(FolderStatus::Destroyed) {
        return Err(AppError::Conflict("filing.folder_destroyed"));
    }
    let id = Uuid::now_v7();
    let loan = NewLoan {
        id,
        patient_id: i.patient_id,
        borrower: &borrower,
        unit_id: i.unit_id,
        purpose: &purpose,
        due_on: i.due_on,
        by,
    };
    repo::lend(&mut tx, facility, &loan).await?;
    log(
        &mut tx,
        meta,
        p,
        facility,
        "filing.folder.lend",
        ("patient", i.patient_id),
        json!({ "loan": id, "due_on": i.due_on.to_string() }),
    )
    .await?;
    let out = one_loan(&mut tx, facility, id).await?;
    tx.commit().await?;
    Ok(out)
}

pub async fn take_back(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
    i: &FolderLoanReturn,
) -> AppResult<FolderLoan> {
    p.require(FacilityId(facility), codes::FOLDER_MANAGE)?;
    let note = validate::optional("note", i.note.as_deref(), 300)?;
    let mut tx = app.facility_tx(facility).await?;
    let loan = one_loan(&mut tx, facility, id).await?;
    if !repo::take_back(&mut tx, facility, id, note.as_deref(), p.user_id.0).await? {
        return Err(AppError::Conflict("filing.returned_already"));
    }
    log(
        &mut tx,
        meta,
        p,
        facility,
        "filing.folder.take_back",
        ("patient", loan.patient_id),
        json!({ "loan": id }),
    )
    .await?;
    let out = one_loan(&mut tx, facility, id).await?;
    tx.commit().await?;
    Ok(out)
}

// ----- retention --------------------------------------------------------------------

pub async fn retention(app: &App, p: &Principal, facility: Uuid) -> AppResult<RetentionSetting> {
    p.require(FacilityId(facility), codes::FOLDER_READ)?;
    let mut tx = app.facility_tx(facility).await?;
    years(&mut tx, facility).await
}

pub async fn save_retention(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    i: &RetentionSetting,
) -> AppResult<RetentionSetting> {
    p.require(FacilityId(facility), codes::RETENTION_MANAGE)?;
    for (field, years) in [
        ("active_years", i.active_years),
        ("keep_years", i.keep_years),
    ] {
        if !(1..=100).contains(&years) {
            return Err(AppError::invalid(field, "filing.years_range"));
        }
    }
    if i.keep_years < i.active_years {
        return Err(AppError::invalid("keep_years", "filing.keep_too_short"));
    }
    let mut tx = app.facility_tx(facility).await?;
    let old = years(&mut tx, facility).await?;
    let now = (i.active_years, i.keep_years);
    repo::save_setting(&mut tx, facility, now, p.user_id.0).await?;
    log(
        &mut tx,
        meta,
        p,
        facility,
        "filing.retention.save",
        ("facility", facility),
        json!({ "was": old, "now": i }),
    )
    .await?;
    tx.commit().await?;
    Ok(*i)
}

fn disposal_dto(r: DisposalRow) -> FolderDisposal {
    FolderDisposal {
        id: r.id,
        number: r.number,
        destroyed_on: r.destroyed_on,
        method: r.method,
        team: r.team,
        kept: r.kept,
        keep_years: r.keep_years,
        recorded_by: r.recorded_by,
        folders: r.folders,
    }
}

pub async fn disposals(app: &App, p: &Principal, facility: Uuid) -> AppResult<Vec<FolderDisposal>> {
    p.require(FacilityId(facility), codes::FOLDER_READ)?;
    let mut tx = app.facility_tx(facility).await?;
    let rows = repo::disposals(&mut tx, facility, None).await?;
    Ok(rows.into_iter().map(disposal_dto).collect())
}

pub async fn disposed(
    app: &App,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
) -> AppResult<Vec<DisposedFolder>> {
    p.require(FacilityId(facility), codes::FOLDER_READ)?;
    let mut tx = app.facility_tx(facility).await?;
    let rows = repo::disposed(&mut tx, facility, id).await?;
    Ok(rows
        .into_iter()
        .map(|r| DisposedFolder {
            mrn: r.mrn,
            full_name: r.full_name,
            last_visit: r.last_visit,
            place: r.place,
        })
        .collect())
}

/// Writes down that paper was destroyed. All the folders named must be due:
/// old enough, not held, not on loan and not away.
pub async fn dispose(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    i: &FolderDisposalInput,
) -> AppResult<FolderDisposal> {
    p.require(FacilityId(facility), codes::RETENTION_MANAGE)?;
    let ids = named(&i.patient_ids)?;
    let mut tx = app.facility_tx(facility).await?;
    if i.destroyed_on > core::facility_today(&mut tx, facility).await?.0 {
        return Err(AppError::invalid("destroyed_on", "filing.destroyed_later"));
    }
    let row = DisposalRow {
        id: Uuid::now_v7(),
        number: validate::required("number", &i.number, 80)?,
        destroyed_on: i.destroyed_on,
        method: validate::required("method", &i.method, 200)?,
        team: validate::required("team", &i.team, 1000)?,
        kept: validate::optional("kept", i.kept.as_deref(), 1000)?,
        keep_years: years(&mut tx, facility).await?.keep_years,
        recorded_by: String::new(),
        folders: 0,
    };
    repo::lock_folders(&mut tx, facility, &ids).await?;
    let still_since = due(&mut tx, facility, Some(RetentionGroup::ToDestroy)).await?;
    repo::add_disposal(&mut tx, facility, &row, p.user_id.0)
        .await
        .map_err(|e| {
            if rosela_db::is_unique_violation(&e) {
                AppError::Conflict("filing.disposal_exists")
            } else {
                e.into()
            }
        })?;
    for patient in &ids {
        let filter = FolderFilter {
            id: Some(*patient),
            group: Some(RetentionGroup::ToDestroy.as_str()),
            still_since,
            ..FolderFilter::default()
        };
        let folder = repo::folders(&mut tx, facility, filter)
            .await?
            .pop()
            .ok_or(AppError::Conflict("filing.not_due"))?;
        repo::dispose(&mut tx, facility, row.id, &folder, p.user_id.0).await?;
    }
    log(
        &mut tx,
        meta,
        p,
        facility,
        "filing.folder.destroy",
        ("folder_disposal", row.id),
        json!({ "number": row.number, "patients": ids }),
    )
    .await?;
    let out = repo::disposals(&mut tx, facility, Some(row.id))
        .await?
        .pop()
        .map(disposal_dto)
        .ok_or(AppError::NotFound("filing.disposal_not_found"))?;
    tx.commit().await?;
    Ok(out)
}

// ----- is the record of a visit filled in? ----------------------------------------------

pub async fn completeness(
    app: &App,
    p: &Principal,
    facility: Uuid,
    q: &RecordCompletenessQuery,
) -> AppResult<Vec<RecordCompleteness>> {
    p.require(FacilityId(facility), codes::FOLDER_READ)?;
    let mut tx = app.facility_tx(facility).await?;
    let period = days(&mut tx, facility, q.from, q.to).await?;
    let filter = CompletenessFilter {
        unit_id: q.unit_id,
        payer: q.payer.map(Payer::as_str),
        incomplete: q.incomplete.unwrap_or_default(),
    };
    let rows = repo::completeness(&mut tx, facility, period, filter).await?;
    Ok(rows
        .into_iter()
        .map(|r| RecordCompleteness {
            visit_id: r.visit_id,
            mrn: r.mrn,
            full_name: r.full_name,
            unit: r.unit,
            doctor: r.doctor,
            payer: payer(&r.payer),
            registered_at: r.registered_at,
            triage: r.triage,
            note: r.note,
            nursing: r.nursing,
            medical: r.medical,
            diagnosis: r.diagnosis,
            procedure: r.procedure,
            discharge_summary: r.discharge_summary,
        })
        .collect())
}
