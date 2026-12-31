// SPDX-License-Identifier: AGPL-3.0-or-later
//! Nutrition for inpatients: the list of diets, diet orders, the kitchen's
//! meal list with trays served and intake, malnutrition screening (MST) and
//! nutrition care notes.
//!
//! A diet order holds from its first meal on until a later order starts.
//! Orders, screenings and care notes are never changed; a new one follows.

use super::{audit_for, lookup, validate};
use crate::dto::{
    CareNote, CareNoteInput, Diet, DietInput, DietOrder, DietOrderInput, IntakeInput,
    MealListEntry, MealListQuery, MealRecord, MealTime, MealTimesInput, NutritionRecord, Screening,
    ScreeningInput, ServeInput,
};
use crate::state::Tx;
use crate::usecase::visits::age_on;
use crate::{App, AppError, AppResult, RequestMeta};
use rosela_auth::authz::Principal;
use rosela_db::repo::nutrition::{
    self as repo, CareNoteRow, DietRow, NewMeal, NewOrder, ScreeningRow,
};
use rosela_db::repo::{core, emr, inpatient};
use rosela_domain::facility::validate_code;
use rosela_domain::ids::FacilityId;
use rosela_domain::nutrition::{DietKind, Intake, Meal, MealStatus, WeightLoss, mst_score};
use rosela_domain::patient::Sex;
use rosela_domain::permission::codes;
use time::{OffsetDateTime, Time};
use uuid::Uuid;

fn diet_dto(d: DietRow) -> Diet {
    Diet {
        id: d.id,
        code: d.code,
        name: d.name,
        kind: DietKind::parse(&d.kind).unwrap_or(DietKind::Regular),
        energy_kcal: d.energy_kcal,
        description: d.description,
        is_active: d.is_active,
    }
}

fn fill_diet(row: &mut DietRow, input: &DietInput) -> AppResult<()> {
    row.name = validate::required("name", &input.name, 120)?;
    row.kind = input.kind.as_str().into();
    if input.energy_kcal.is_some_and(|k| !(0..=6000).contains(&k)) {
        return Err(AppError::invalid("energy_kcal", "nutrition.energy_invalid"));
    }
    row.energy_kcal = input.energy_kcal;
    row.description = validate::optional("description", input.description.as_deref(), 500)?;
    row.is_active = input.is_active;
    Ok(())
}

fn can_read(p: &Principal, facility: Uuid) -> AppResult<()> {
    for code in [codes::DIET_ORDER, codes::MEAL_SERVE, codes::DIET_MANAGE] {
        if p.can(FacilityId(facility), code) {
            return Ok(());
        }
    }
    p.require(FacilityId(facility), codes::VISIT_READ)?;
    Ok(())
}

pub async fn diets(app: &App, p: &Principal, facility: Uuid) -> AppResult<Vec<Diet>> {
    can_read(p, facility)?;
    let mut tx = app.facility_tx(facility).await?;
    Ok(repo::list_diets(&mut tx, facility)
        .await?
        .into_iter()
        .map(diet_dto)
        .collect())
}

pub async fn create_diet(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    input: &DietInput,
) -> AppResult<Diet> {
    p.require(FacilityId(facility), codes::DIET_MANAGE)?;
    let code = validate::required("code", &input.code, 32)?.to_uppercase();
    validate_code("code", &code)?;
    let mut row = DietRow {
        id: Uuid::now_v7(),
        facility_id: facility,
        code,
        name: String::new(),
        kind: String::new(),
        energy_kcal: None,
        description: None,
        is_active: true,
    };
    fill_diet(&mut row, input)?;
    let mut tx = app.facility_tx(facility).await?;
    repo::insert_diet(&mut tx, &row).await?;
    let r = audit_for(meta, p, facility, "nutrition.diet.create", "diet", row.id);
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    tx.commit().await?;
    Ok(diet_dto(row))
}

pub async fn update_diet(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
    input: &DietInput,
) -> AppResult<Diet> {
    p.require(FacilityId(facility), codes::DIET_MANAGE)?;
    let mut tx = app.facility_tx(facility).await?;
    let mut row = repo::get_diet(&mut tx, facility, id)
        .await?
        .ok_or(AppError::NotFound("nutrition.diet_not_found"))?;
    fill_diet(&mut row, input)?;
    repo::update_diet(&mut tx, &row).await?;
    let r = audit_for(meta, p, facility, "nutrition.diet.update", "diet", row.id);
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    tx.commit().await?;
    Ok(diet_dto(row))
}

// ----- one stay ---------------------------------------------------------------------

/// The stay must be an admission that is still open.
async fn open_stay(tx: &mut Tx, facility: Uuid, visit_id: Uuid) -> AppResult<()> {
    match inpatient::admission_state(tx, facility, visit_id).await? {
        Some(true) => Ok(()),
        Some(false) => Err(AppError::Conflict("inpatient.discharged")),
        None => Err(AppError::NotFound("inpatient.not_admitted")),
    }
}

async fn record_of(tx: &mut Tx, facility: Uuid, visit_id: Uuid) -> AppResult<NutritionRecord> {
    let orders = repo::orders_of(tx, facility, visit_id)
        .await?
        .into_iter()
        .map(|o| DietOrder {
            id: o.id,
            diet_id: o.diet_id,
            diet_name: o.diet_name,
            diet_kind: DietKind::parse(&o.diet_kind).unwrap_or(DietKind::Regular),
            starts_on: o.starts_on,
            starts_meal: Meal::parse(&o.starts_meal).unwrap_or(Meal::Breakfast),
            restrictions: o.restrictions,
            note: o.note,
            ordered_by_name: o.ordered_by_name,
            ordered_at: o.ordered_at,
        })
        .collect();
    let screenings = repo::screenings_of(tx, facility, visit_id)
        .await?
        .into_iter()
        .map(|s| Screening {
            id: s.id,
            weight_loss: WeightLoss::parse(&s.weight_loss).unwrap_or(WeightLoss::No),
            poor_appetite: s.poor_appetite,
            score: s.score,
            at_risk: s.at_risk,
            note: s.note,
            recorded_by_name: s.recorded_by_name,
            recorded_at: s.recorded_at,
        })
        .collect();
    let care_notes = repo::care_notes_of(tx, facility, visit_id)
        .await?
        .into_iter()
        .map(|n| CareNote {
            id: n.id,
            assessment: n.assessment,
            diagnosis: n.diagnosis,
            intervention: n.intervention,
            monitoring: n.monitoring,
            author_name: n.author_name,
            written_at: n.written_at,
        })
        .collect();
    let meals = repo::meals_of(tx, facility, visit_id)
        .await?
        .into_iter()
        .map(|m| MealRecord {
            day: m.day,
            meal: Meal::parse(&m.meal).unwrap_or(Meal::Breakfast),
            diet_name: m.diet_name,
            status: MealStatus::parse(&m.status).unwrap_or(MealStatus::Served),
            intake: m.intake.as_deref().and_then(Intake::parse),
            served_at: m.served_at,
        })
        .collect();
    Ok(NutritionRecord {
        visit_id,
        orders,
        screenings,
        care_notes,
        meals,
    })
}

pub async fn record(
    app: &App,
    p: &Principal,
    facility: Uuid,
    visit_id: Uuid,
) -> AppResult<NutritionRecord> {
    can_read(p, facility)?;
    let mut tx = app.facility_tx(facility).await?;
    if inpatient::admission_state(&mut tx, facility, visit_id)
        .await?
        .is_none()
    {
        return Err(AppError::NotFound("inpatient.not_admitted"));
    }
    record_of(&mut tx, facility, visit_id).await
}

fn stay_audit(
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    action: &str,
    visit_id: Uuid,
) -> rosela_audit::AuditRecord {
    audit_for(meta, p, facility, action, "visit", visit_id)
}

/// Orders a diet from a meal on; it replaces the diet in force from then.
pub async fn order(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    visit_id: Uuid,
    input: &DietOrderInput,
) -> AppResult<NutritionRecord> {
    p.require(FacilityId(facility), codes::DIET_ORDER)?;
    let restrictions = validate::optional("restrictions", input.restrictions.as_deref(), 500)?;
    let note = validate::optional("note", input.note.as_deref(), 500)?;
    let mut tx = app.facility_tx(facility).await?;
    open_stay(&mut tx, facility, visit_id).await?;
    let today = core::facility_today(&mut tx, facility).await?.0;
    if input.starts_on < today {
        return Err(AppError::invalid("starts_on", "nutrition.start_in_past"));
    }
    if !repo::get_diet(&mut tx, facility, input.diet_id)
        .await?
        .is_some_and(|d| d.is_active)
    {
        return Err(AppError::invalid("diet_id", "nutrition.diet_not_found"));
    }
    let (name, _) = emr::author_of(&mut tx, facility, p.user_id.0).await?;
    repo::insert_order(
        &mut tx,
        &NewOrder {
            id: Uuid::now_v7(),
            facility_id: facility,
            visit_id,
            diet_id: input.diet_id,
            starts_on: input.starts_on,
            starts_meal: input.starts_meal.as_str(),
            restrictions: restrictions.as_deref(),
            note: note.as_deref(),
            ordered_by: p.user_id.0,
            ordered_by_name: &name,
        },
    )
    .await?;
    rosela_db::repo::audit::append(
        &mut tx,
        &stay_audit(meta, p, facility, "nutrition.order.create", visit_id),
    )
    .await?;
    let out = record_of(&mut tx, facility, visit_id).await?;
    tx.commit().await?;
    Ok(out)
}

/// Screens the patient with the Malnutrition Screening Tool.
pub async fn screen(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    visit_id: Uuid,
    input: &ScreeningInput,
) -> AppResult<NutritionRecord> {
    p.require(FacilityId(facility), codes::NUTRITION_SCREEN)?;
    let note = validate::optional("note", input.note.as_deref(), 500)?;
    let mut tx = app.facility_tx(facility).await?;
    open_stay(&mut tx, facility, visit_id).await?;
    let (name, _) = emr::author_of(&mut tx, facility, p.user_id.0).await?;
    let (score, at_risk) = mst_score(input.weight_loss, input.poor_appetite);
    repo::insert_screening(
        &mut tx,
        facility,
        visit_id,
        &ScreeningRow {
            id: Uuid::now_v7(),
            weight_loss: input.weight_loss.as_str().into(),
            poor_appetite: input.poor_appetite,
            score,
            at_risk,
            note,
            recorded_by_name: name,
            recorded_at: OffsetDateTime::now_utc(),
        },
        p.user_id.0,
    )
    .await?;
    rosela_db::repo::audit::append(
        &mut tx,
        &stay_audit(meta, p, facility, "nutrition.screening.record", visit_id),
    )
    .await?;
    let out = record_of(&mut tx, facility, visit_id).await?;
    tx.commit().await?;
    Ok(out)
}

/// A dietitian's nutrition care note.
pub async fn write_care_note(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    visit_id: Uuid,
    input: &CareNoteInput,
) -> AppResult<NutritionRecord> {
    p.require(FacilityId(facility), codes::NUTRITION_CARE)?;
    let note = CareNoteRow {
        id: Uuid::now_v7(),
        assessment: validate::required("assessment", &input.assessment, 4000)?,
        diagnosis: validate::required("diagnosis", &input.diagnosis, 1000)?,
        intervention: validate::required("intervention", &input.intervention, 4000)?,
        monitoring: validate::optional("monitoring", input.monitoring.as_deref(), 2000)?,
        author_name: String::new(),
        written_at: OffsetDateTime::now_utc(),
    };
    let mut tx = app.facility_tx(facility).await?;
    open_stay(&mut tx, facility, visit_id).await?;
    let (name, _) = emr::author_of(&mut tx, facility, p.user_id.0).await?;
    repo::insert_care_note(
        &mut tx,
        facility,
        visit_id,
        &CareNoteRow {
            author_name: name,
            ..note
        },
        p.user_id.0,
    )
    .await?;
    rosela_db::repo::audit::append(
        &mut tx,
        &stay_audit(meta, p, facility, "nutrition.care.write", visit_id),
    )
    .await?;
    let out = record_of(&mut tx, facility, visit_id).await?;
    tx.commit().await?;
    Ok(out)
}

// ----- the kitchen ------------------------------------------------------------------

/// The patients in a bed on a day, with the diet in force for the meal.
pub async fn meal_list(
    app: &App,
    p: &Principal,
    facility: Uuid,
    q: &MealListQuery,
) -> AppResult<Vec<MealListEntry>> {
    can_read(p, facility)?;
    let mut tx = app.facility_tx(facility).await?;
    let day = lookup::day_or_today(&mut tx, facility, q.date).await?;
    Ok(repo::meal_list(&mut tx, facility, day, q.meal.as_str())
        .await?
        .into_iter()
        .map(|r| MealListEntry {
            visit_id: r.visit_id,
            mrn: r.mrn,
            patient_name: r.patient_name,
            sex: Sex::parse(&r.sex).unwrap_or(Sex::Unknown),
            age_years: age_on(r.birth_date, day),
            ward_name: r.ward_name,
            room_name: r.room_name,
            bed_code: r.bed_code,
            diet_id: r.diet_id,
            diet_name: r.diet_name,
            diet_kind: r.diet_kind.as_deref().and_then(DietKind::parse),
            restrictions: r.restrictions,
            diet_note: r.diet_note,
            status: r.status.as_deref().and_then(MealStatus::parse),
            intake: r.intake.as_deref().and_then(Intake::parse),
            served_at: r.served_at,
            at_risk: r.at_risk.unwrap_or(false),
        })
        .collect())
}

/// Records the tray of a meal as served, refused or not served.
pub async fn serve(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    visit_id: Uuid,
    input: &ServeInput,
) -> AppResult<NutritionRecord> {
    p.require(FacilityId(facility), codes::MEAL_SERVE)?;
    let mut tx = app.facility_tx(facility).await?;
    let today = core::facility_today(&mut tx, facility).await?.0;
    if input.day > today {
        return Err(AppError::invalid("day", "nutrition.day_in_future"));
    }
    if !repo::admitted_on(&mut tx, facility, visit_id, input.day).await? {
        return Err(AppError::Conflict("nutrition.not_in_bed"));
    }
    let entry = repo::meal_list(&mut tx, facility, input.day, input.meal.as_str())
        .await?
        .into_iter()
        .find(|e| e.visit_id == visit_id)
        .ok_or(AppError::Conflict("nutrition.not_in_bed"))?;
    let diet_id = entry
        .diet_id
        .ok_or(AppError::Conflict("nutrition.no_diet"))?;
    if entry.diet_kind.as_deref() == Some(DietKind::NilByMouth.as_str())
        && input.status != MealStatus::NotServed
    {
        return Err(AppError::invalid("status", "nutrition.nil_by_mouth"));
    }
    repo::set_meal(
        &mut tx,
        &NewMeal {
            facility_id: facility,
            visit_id,
            day: input.day,
            meal: input.meal.as_str(),
            diet_id,
            status: input.status.as_str(),
            served_by: p.user_id.0,
        },
    )
    .await?;
    let mut r = stay_audit(meta, p, facility, "nutrition.meal.serve", visit_id);
    r.details = serde_json::json!({ "day": input.day.to_string(), "meal": input.meal.as_str(),
                                    "status": input.status.as_str() });
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    let out = record_of(&mut tx, facility, visit_id).await?;
    tx.commit().await?;
    Ok(out)
}

/// Records how much of a served tray was eaten.
pub async fn intake(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    visit_id: Uuid,
    input: &IntakeInput,
) -> AppResult<NutritionRecord> {
    p.require(FacilityId(facility), codes::MEAL_SERVE)?;
    let mut tx = app.facility_tx(facility).await?;
    if !repo::set_intake(
        &mut tx,
        facility,
        visit_id,
        input.day,
        input.meal.as_str(),
        input.intake.as_str(),
    )
    .await?
    {
        return Err(AppError::Conflict("nutrition.not_served"));
    }
    rosela_db::repo::audit::append(
        &mut tx,
        &stay_audit(meta, p, facility, "nutrition.meal.intake", visit_id),
    )
    .await?;
    let out = record_of(&mut tx, facility, visit_id).await?;
    tx.commit().await?;
    Ok(out)
}

// ----- when the kitchen serves ----------------------------------------------------------

async fn times_in(tx: &mut Tx, facility: Uuid) -> AppResult<Vec<MealTime>> {
    Ok(repo::meal_times(tx, facility)
        .await?
        .into_iter()
        .filter_map(|(meal, at)| {
            Some(MealTime {
                meal: Meal::parse(&meal)?,
                at,
            })
        })
        .collect())
}

pub async fn meal_times(app: &App, p: &Principal, facility: Uuid) -> AppResult<Vec<MealTime>> {
    can_read(p, facility)?;
    let mut tx = app.facility_tx(facility).await?;
    times_in(&mut tx, facility).await
}

pub async fn set_meal_times(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    input: &MealTimesInput,
) -> AppResult<Vec<MealTime>> {
    p.require(FacilityId(facility), codes::DIET_MANAGE)?;
    let format = time::macros::format_description!("[hour]:[minute]");
    let mut tx = app.facility_tx(facility).await?;
    for m in &input.items {
        let at = Time::parse(m.at.trim(), format)
            .map_err(|_| AppError::invalid("at", "nutrition.meal_time_invalid"))?;
        repo::set_meal_time(&mut tx, facility, m.meal.as_str(), at).await?;
    }
    let mut r = audit_for(
        meta,
        p,
        facility,
        "nutrition.meal_time.set",
        "facility",
        facility,
    );
    r.details = serde_json::json!({ "meals": input.items.len() });
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    let out = times_in(&mut tx, facility).await?;
    tx.commit().await?;
    Ok(out)
}
