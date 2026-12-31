// SPDX-License-Identifier: AGPL-3.0-or-later
//! Births, deaths and immunisations.
//!
//! A birth is recorded in a visit of the mother. A child born alive gets a
//! patient record at once, named after the mother until the parents settle on
//! a name. A visit that ends in death records the death by itself; the causes
//! are filled in here.

use super::{audit, audit_for, lookup, patients, validate};
use crate::dto::{
    Birth, BirthInput, Death, DeathInput, DeathOf, Immunization, ImmunizationInput, LifeEventQuery,
};
use crate::state::Tx;
use crate::{App, AppError, AppResult, RequestMeta};
use rosela_auth::authz::Principal;
use rosela_db::repo::life_event::{
    self as repo, BirthFilter, BirthRow, DeathRow, ImmunizationRow, NewBirth, NewDeath,
    NewImmunization,
};
use rosela_db::repo::{core, patient, terminology, visit};
use rosela_domain::ids::FacilityId;
use rosela_domain::life_event::{
    BirthOutcome, DeathPlace, Delivery, VACCINES, VaccineProgramme, newborn_name,
};
use rosela_domain::patient::{NikAbsentReason, Sex, format_mrn};
use rosela_domain::permission::codes;
use rust_decimal::Decimal;
use time::{Duration, OffsetDateTime};
use uuid::Uuid;

/// The list names patients, so opening it is in the audit trail.
async fn listed(
    tx: &mut Tx,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    action: &'static str,
    rows: usize,
) -> AppResult<()> {
    let mut r = audit(meta, Some(p.user_id.0), Some(facility), action, "patient");
    r.details = serde_json::json!({ "rows": rows });
    rosela_db::repo::audit::append(tx, &r).await?;
    Ok(())
}

fn within(field: &'static str, v: Option<i64>, low: i64, high: i64) -> AppResult<()> {
    match v {
        Some(v) if !(low..=high).contains(&v) => {
            Err(AppError::invalid(field, "patient.measure_range"))
        }
        _ => Ok(()),
    }
}

/// Not in the future, give or take a clock that runs ahead.
fn past(field: &'static str, at: OffsetDateTime) -> AppResult<()> {
    if at > OffsetDateTime::now_utc() + Duration::minutes(5) {
        return Err(AppError::invalid(field, "patient.time_in_future"));
    }
    Ok(())
}

// ----- births -----------------------------------------------------------------------

fn birth_dto(b: BirthRow) -> Birth {
    Birth {
        id: b.id,
        visit_id: b.visit_id,
        mother_id: b.mother_id,
        mother_mrn: b.mother_mrn,
        mother_name: b.mother_name,
        child_id: b.child_id,
        child_mrn: b.child_mrn,
        child_name: b.child_name,
        outcome: BirthOutcome::parse(&b.outcome).unwrap_or(BirthOutcome::Live),
        born_at: b.born_at,
        sex: Sex::parse(&b.sex).unwrap_or(Sex::Unknown),
        delivery: Delivery::parse(&b.delivery).unwrap_or(Delivery::Spontaneous),
        gestation_weeks: b.gestation_weeks,
        child_number: b.child_number,
        birth_order: b.birth_order,
        weight_g: b.weight_g,
        length_cm: b.length_cm,
        head_cm: b.head_cm,
        apgar_1: b.apgar_1,
        apgar_5: b.apgar_5,
        apgar_10: b.apgar_10,
        father_name: b.father_name,
        attendant_id: b.attendant_id,
        attendant_name: b.attendant_name,
        complication: b.complication,
        note: b.note,
        recorded_by_name: b.recorded_by_name,
        recorded_at: b.recorded_at,
    }
}

pub async fn births(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    q: &LifeEventQuery,
) -> AppResult<Vec<Birth>> {
    p.require(FacilityId(facility), codes::EMR_READ)?;
    let mut tx = app.facility_tx(facility).await?;
    let (from, to) =
        lookup::period(&mut tx, facility, q.from, q.to, "stats.range_reversed").await?;
    let filter = BirthFilter {
        from: Some(from),
        to: Some(to),
        ..BirthFilter::default()
    };
    let rows = repo::births(&mut tx, facility, &filter).await?;
    listed(&mut tx, meta, p, facility, "patient.birth.list", rows.len()).await?;
    tx.commit().await?;
    Ok(rows.into_iter().map(birth_dto).collect())
}

pub async fn visit_births(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    visit_id: Uuid,
) -> AppResult<Vec<Birth>> {
    p.require(FacilityId(facility), codes::EMR_READ)?;
    let mut tx = app.facility_tx(facility).await?;
    let filter = BirthFilter {
        visit_id: Some(visit_id),
        ..BirthFilter::default()
    };
    let rows = repo::births(&mut tx, facility, &filter).await?;
    if !rows.is_empty() {
        listed(&mut tx, meta, p, facility, "patient.birth.list", rows.len()).await?;
        tx.commit().await?;
    }
    Ok(rows.into_iter().map(birth_dto).collect())
}

pub async fn record_birth(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    visit_id: Uuid,
    input: &BirthInput,
) -> AppResult<Birth> {
    p.require(FacilityId(facility), codes::BIRTH_MANAGE)?;
    past("born_at", input.born_at)?;
    let birth_order = input.birth_order.unwrap_or(1);
    let small = |v: Option<i16>| v.map(i64::from);
    within("birth_order", Some(birth_order.into()), 1, 9)?;
    within("gestation_weeks", small(input.gestation_weeks), 20, 45)?;
    within("child_number", small(input.child_number), 1, 25)?;
    within("weight_g", input.weight_g.map(i64::from), 200, 8000)?;
    for (field, v) in [
        ("apgar_1", input.apgar_1),
        ("apgar_5", input.apgar_5),
        ("apgar_10", input.apgar_10),
    ] {
        within(field, small(v), 0, 10)?;
    }
    for (field, v, low, high) in [
        ("length_cm", input.length_cm, 15, 70),
        ("head_cm", input.head_cm, 10, 60),
    ] {
        if v.is_some_and(|v| v < Decimal::from(low) || v > Decimal::from(high)) {
            return Err(AppError::invalid(field, "patient.measure_range"));
        }
    }
    let father_name = validate::optional("father_name", input.father_name.as_deref(), 200)?;
    let complication = validate::optional("complication", input.complication.as_deref(), 500)?;
    let note = validate::optional("note", input.note.as_deref(), 1000)?;
    let mut tx = app.facility_tx(facility).await?;
    let v = visit::get(&mut tx, facility, visit_id)
        .await?
        .ok_or(AppError::NotFound("visit.not_found"))?;
    let mother = patient::get(&mut tx, facility, v.patient_id)
        .await?
        .ok_or(AppError::NotFound("patient.not_found"))?;
    if mother.sex == Sex::Male.as_str() {
        return Err(AppError::Conflict("patient.birth_mother"));
    }
    if let Some(id) = input.attendant_id {
        core::get_employee(&mut tx, facility, id)
            .await?
            .filter(|e| e.is_active)
            .ok_or(AppError::invalid(
                "attendant_id",
                "visit.practitioner_invalid",
            ))?;
    }
    // One child after the other, so the same one is not entered twice.
    visit::lock(&mut tx, facility, visit_id).await?;
    let filter = BirthFilter {
        visit_id: Some(visit_id),
        ..BirthFilter::default()
    };
    if repo::births(&mut tx, facility, &filter)
        .await?
        .iter()
        .any(|b| b.birth_order == birth_order)
    {
        return Err(AppError::Conflict("patient.birth_exists"));
    }
    let child_id = match input.outcome {
        BirthOutcome::Stillborn => None,
        BirthOutcome::Live => {
            let mut child = patients::empty_row(facility);
            child.mrn = format_mrn(patient::next_mrn_value(&mut tx, facility).await?)?;
            child.nik_absent_reason = Some(NikAbsentReason::Newborn.as_str().into());
            child.full_name = newborn_name(&mother.full_name, birth_order, input.several);
            child.birth_date = core::facility_date(&mut tx, facility, input.born_at).await?;
            child.sex = input.sex.as_str().into();
            child.religion.clone_from(&mother.religion);
            child.address.clone_from(&mother.address);
            child.village.clone_from(&mother.village);
            child.district.clone_from(&mother.district);
            child.regency.clone_from(&mother.regency);
            child.province.clone_from(&mother.province);
            child.phone.clone_from(&mother.phone);
            child.mother_name = Some(mother.full_name.clone());
            patient::insert(&mut tx, &child, Some(p.user_id.0)).await?;
            let mut r = audit_for(
                meta,
                p,
                facility,
                "patient.patient.create",
                "patient",
                child.id,
            );
            r.details = serde_json::json!({ "mrn": child.mrn, "newborn": true });
            rosela_db::repo::audit::append(&mut tx, &r).await?;
            Some(child.id)
        }
    };
    let id = Uuid::now_v7();
    let new = NewBirth {
        id,
        visit_id,
        child_id,
        outcome: input.outcome.as_str(),
        born_at: input.born_at,
        sex: input.sex.as_str(),
        delivery: input.delivery.as_str(),
        gestation_weeks: input.gestation_weeks,
        child_number: input.child_number,
        birth_order,
        weight_g: input.weight_g,
        length_cm: input.length_cm,
        head_cm: input.head_cm,
        apgar_1: input.apgar_1,
        apgar_5: input.apgar_5,
        apgar_10: input.apgar_10,
        father_name: father_name.as_deref(),
        attendant_id: input.attendant_id,
        complication: complication.as_deref(),
        note: note.as_deref(),
    };
    if !repo::insert_birth(&mut tx, facility, &new, p.user_id.0).await? {
        return Err(AppError::Conflict("patient.birth_exists"));
    }
    let mut r = audit_for(meta, p, facility, "patient.birth.create", "birth", id);
    r.details = serde_json::json!({ "visit_id": visit_id, "outcome": input.outcome });
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    let filter = BirthFilter {
        id: Some(id),
        ..BirthFilter::default()
    };
    let saved = repo::births(&mut tx, facility, &filter)
        .await?
        .pop()
        .ok_or(AppError::NotFound("patient.birth_not_found"))?;
    tx.commit().await?;
    Ok(birth_dto(saved))
}

/// Takes back a birth recorded by mistake. The child's patient record stays.
pub async fn void_birth(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
    reason: &str,
) -> AppResult<()> {
    p.require(FacilityId(facility), codes::BIRTH_MANAGE)?;
    let reason = validate::required("reason", reason, 500)?;
    let mut tx = app.facility_tx(facility).await?;
    if !repo::void_birth(&mut tx, facility, id, &reason, p.user_id.0).await? {
        return Err(AppError::NotFound("patient.birth_not_found"));
    }
    let r = audit_for(meta, p, facility, "patient.birth.void", "birth", id);
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    tx.commit().await?;
    Ok(())
}

// ----- deaths -----------------------------------------------------------------------

fn death_dto(d: DeathRow) -> Death {
    Death {
        patient_id: d.patient_id,
        mrn: d.mrn,
        patient_name: d.patient_name,
        sex: Sex::parse(&d.sex).unwrap_or(Sex::Unknown),
        birth_date: d.birth_date,
        visit_id: d.visit_id,
        unit_name: d.unit_name,
        died_at: d.died_at,
        place: DeathPlace::parse(&d.place).unwrap_or(DeathPlace::Other),
        immediate_cause: d.immediate_cause,
        antecedent_cause: d.antecedent_cause,
        underlying_cause: d.underlying_cause,
        underlying_code: d.underlying_code,
        other_conditions: d.other_conditions,
        note: d.note,
        recorded_by_name: d.recorded_by_name,
        recorded_at: d.recorded_at,
    }
}

pub async fn deaths(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    q: &LifeEventQuery,
) -> AppResult<Vec<Death>> {
    p.require(FacilityId(facility), codes::EMR_READ)?;
    let mut tx = app.facility_tx(facility).await?;
    let (from, to) =
        lookup::period(&mut tx, facility, q.from, q.to, "stats.range_reversed").await?;
    let rows = repo::deaths(&mut tx, facility, None, Some(from), Some(to)).await?;
    listed(&mut tx, meta, p, facility, "patient.death.list", rows.len()).await?;
    tx.commit().await?;
    Ok(rows.into_iter().map(death_dto).collect())
}

/// Whether a patient died, for whoever sees patients; the causes only for
/// whoever reads medical records.
pub async fn death_of(
    app: &App,
    p: &Principal,
    facility: Uuid,
    patient_id: Uuid,
) -> AppResult<DeathOf> {
    p.require(FacilityId(facility), codes::PATIENT_READ)?;
    let mut tx = app.facility_tx(facility).await?;
    let mut death = repo::deaths(&mut tx, facility, Some(patient_id), None, None)
        .await?
        .pop()
        .map(death_dto);
    if !p.can(FacilityId(facility), codes::EMR_READ)
        && let Some(d) = &mut death
    {
        d.immediate_cause = None;
        d.antecedent_cause = None;
        d.underlying_cause = None;
        d.underlying_code = None;
        d.other_conditions = None;
        d.note = None;
    }
    Ok(DeathOf { death })
}

pub async fn save_death(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    patient_id: Uuid,
    input: &DeathInput,
) -> AppResult<Death> {
    p.require(FacilityId(facility), codes::DEATH_MANAGE)?;
    past("died_at", input.died_at)?;
    let text = |field, v: &Option<String>| validate::optional(field, v.as_deref(), 300);
    let immediate_cause = text("immediate_cause", &input.immediate_cause)?;
    let antecedent_cause = text("antecedent_cause", &input.antecedent_cause)?;
    let mut underlying_cause = text("underlying_cause", &input.underlying_cause)?;
    let other_conditions =
        validate::optional("other_conditions", input.other_conditions.as_deref(), 1000)?;
    let note = validate::optional("note", input.note.as_deref(), 1000)?;
    let mut tx = app.facility_tx(facility).await?;
    patient::get(&mut tx, facility, patient_id)
        .await?
        .ok_or(AppError::NotFound("patient.not_found"))?;
    if let Some(id) = input.visit_id {
        visit::get(&mut tx, facility, id)
            .await?
            .filter(|v| v.patient_id == patient_id)
            .ok_or(AppError::NotFound("visit.not_found"))?;
    }
    let code = input
        .underlying_code
        .as_deref()
        .map(|c| c.trim().replace(' ', "").to_ascii_uppercase())
        .filter(|c| !c.is_empty());
    if let Some(code) = &code {
        let found = terminology::find_icd10(&mut tx, code)
            .await?
            .ok_or(AppError::invalid("underlying_code", "emr.code_unknown"))?;
        underlying_cause.get_or_insert(found.display);
    }
    let new = NewDeath {
        patient_id,
        visit_id: input.visit_id,
        died_at: input.died_at,
        place: input.place.as_str(),
        immediate_cause: immediate_cause.as_deref(),
        antecedent_cause: antecedent_cause.as_deref(),
        underlying_cause: underlying_cause.as_deref(),
        underlying_code: code.as_deref(),
        other_conditions: other_conditions.as_deref(),
        note: note.as_deref(),
    };
    repo::save_death(&mut tx, facility, &new, p.user_id.0).await?;
    let r = audit_for(
        meta,
        p,
        facility,
        "patient.death.save",
        "patient",
        patient_id,
    );
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    let saved = repo::deaths(&mut tx, facility, Some(patient_id), None, None)
        .await?
        .pop()
        .ok_or(AppError::NotFound("patient.death_not_found"))?;
    tx.commit().await?;
    Ok(death_dto(saved))
}

/// Takes back a death recorded for the wrong patient. One that a visit ended
/// with belongs to that visit and stays.
pub async fn remove_death(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    patient_id: Uuid,
    reason: &str,
) -> AppResult<()> {
    p.require(FacilityId(facility), codes::DEATH_MANAGE)?;
    let reason = validate::required("reason", reason, 500)?;
    let mut tx = app.facility_tx(facility).await?;
    let d = repo::deaths(&mut tx, facility, Some(patient_id), None, None)
        .await?
        .pop()
        .ok_or(AppError::NotFound("patient.death_not_found"))?;
    if repo::ended_in_death(&mut tx, facility, patient_id).await? {
        return Err(AppError::Conflict("patient.death_in_visit"));
    }
    repo::delete_death(&mut tx, facility, patient_id).await?;
    let mut r = audit_for(
        meta,
        p,
        facility,
        "patient.death.remove",
        "patient",
        patient_id,
    );
    r.details = serde_json::json!({ "died_at": d.died_at.unix_timestamp(), "reason": reason });
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    tx.commit().await?;
    Ok(())
}

// ----- immunisations ------------------------------------------------------------------

fn immunization_dto(i: ImmunizationRow) -> Immunization {
    Immunization {
        id: i.id,
        vaccine: i.vaccine,
        given_on: i.given_on,
        dose_number: i.dose_number,
        batch_no: i.batch_no,
        site: i.site,
        elsewhere: i.elsewhere,
        given_by: i.given_by,
        reaction: i.reaction,
        expires_on: i.expires_on,
        programme: i.programme.as_deref().and_then(VaccineProgramme::parse),
        recorded_by_name: i.recorded_by_name,
        recorded_at: i.recorded_at,
    }
}

pub async fn immunizations(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    patient_id: Uuid,
) -> AppResult<Vec<Immunization>> {
    p.require(FacilityId(facility), codes::EMR_READ)?;
    let mut tx = app.facility_tx(facility).await?;
    let rows = repo::immunizations(&mut tx, facility, patient_id).await?;
    let r = audit_for(
        meta,
        p,
        facility,
        "emr.immunization.read",
        "patient",
        patient_id,
    );
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    tx.commit().await?;
    Ok(rows.into_iter().map(immunization_dto).collect())
}

pub async fn immunize(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    patient_id: Uuid,
    input: &ImmunizationInput,
) -> AppResult<Vec<Immunization>> {
    p.require(FacilityId(facility), codes::IMMUNIZATION_WRITE)?;
    let vaccine = validate::required("vaccine", &input.vaccine, 100)?;
    within("dose_number", input.dose_number.map(i64::from), 1, 20)?;
    let batch_no = validate::optional("batch_no", input.batch_no.as_deref(), 50)?;
    let site = validate::optional("site", input.site.as_deref(), 100)?;
    let given_by = validate::optional("given_by", input.given_by.as_deref(), 200)?;
    let reaction = validate::optional("reaction", input.reaction.as_deref(), 500)?;
    let mut tx = app.facility_tx(facility).await?;
    let pat = patient::get(&mut tx, facility, patient_id)
        .await?
        .ok_or(AppError::NotFound("patient.not_found"))?;
    let (today, _) = core::facility_today(&mut tx, facility).await?;
    if input.given_on > today || input.given_on < pat.birth_date {
        return Err(AppError::invalid("given_on", "emr.immunization_day"));
    }
    let id = Uuid::now_v7();
    let new = NewImmunization {
        id,
        patient_id,
        vaccine: &vaccine,
        given_on: input.given_on,
        dose_number: input.dose_number,
        batch_no: batch_no.as_deref(),
        site: site.as_deref(),
        elsewhere: input.elsewhere,
        given_by: given_by.as_deref(),
        reaction: reaction.as_deref(),
        expires_on: input.expires_on,
        programme: input.programme.map(|x| x.as_str()),
    };
    repo::insert_immunization(&mut tx, facility, &new, p.user_id.0).await?;
    if !input.elsewhere {
        super::followup::immunized(&mut tx, facility, patient_id, input.given_on, id).await?;
    }
    let mut r = audit_for(
        meta,
        p,
        facility,
        "emr.immunization.create",
        "immunization",
        id,
    );
    r.details = serde_json::json!({ "patient_id": patient_id });
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    let rows = repo::immunizations(&mut tx, facility, patient_id).await?;
    tx.commit().await?;
    Ok(rows.into_iter().map(immunization_dto).collect())
}

pub async fn remove_immunization(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
    reason: &str,
) -> AppResult<()> {
    p.require(FacilityId(facility), codes::IMMUNIZATION_WRITE)?;
    let reason = validate::required("reason", reason, 500)?;
    let mut tx = app.facility_tx(facility).await?;
    if !repo::remove_immunization(&mut tx, facility, id, &reason, p.user_id.0).await? {
        return Err(AppError::NotFound("emr.immunization_not_found"));
    }
    let r = audit_for(
        meta,
        p,
        facility,
        "emr.immunization.remove",
        "immunization",
        id,
    );
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    tx.commit().await?;
    Ok(())
}

/// The usual vaccines, and any other that was typed here before.
pub async fn vaccines(app: &App, p: &Principal, facility: Uuid) -> AppResult<Vec<String>> {
    p.require(FacilityId(facility), codes::EMR_READ)?;
    let mut tx = app.facility_tx(facility).await?;
    let mut names: Vec<String> = VACCINES.iter().map(|v| (*v).to_owned()).collect();
    for v in repo::vaccines(&mut tx, facility).await? {
        if !names.iter().any(|n| n.eq_ignore_ascii_case(&v)) {
            names.push(v);
        }
    }
    names.sort_by_key(|n| n.to_lowercase());
    Ok(names)
}
