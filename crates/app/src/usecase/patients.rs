// SPDX-License-Identifier: AGPL-3.0-or-later
//! Patient registration and identity. Opening a patient record and every
//! change is written to the audit log (Permenkes 24/2022 articles 30 and 33);
//! the log names the record, not the person.

use super::{audit, audit_for, validate};
use crate::dto::{Patient, PatientDetailValues, PatientDetails, PatientInput, PatientSummary};
use crate::{App, AppError, AppResult, RequestMeta};
use rosela_auth::authz::Principal;
use rosela_db::repo::core;
use rosela_db::repo::patient::{self as repo, DetailRow, PatientRow};
use rosela_domain::ids::FacilityId;
use rosela_domain::nik::Nik;
use rosela_domain::patient::{
    Disability, Education, Force, ForceStatus, MaritalStatus, NikAbsentReason, Religion, Sex,
    format_mrn, normalize_mrn, normalize_phone,
};
use rosela_domain::permission::codes;
use time::OffsetDateTime;
use uuid::Uuid;

pub(crate) fn patient_dto(p: PatientRow) -> Patient {
    Patient {
        id: p.id,
        mrn: p.mrn,
        nik: p.nik,
        nik_absent_reason: p
            .nik_absent_reason
            .as_deref()
            .and_then(NikAbsentReason::parse),
        other_identifier: p.other_identifier,
        full_name: p.full_name,
        birth_place: p.birth_place,
        birth_date: p.birth_date,
        sex: Sex::parse(&p.sex).unwrap_or(Sex::Unknown),
        religion: p.religion.as_deref().and_then(Religion::parse),
        occupation: p.occupation,
        education: p.education.as_deref().and_then(Education::parse),
        marital_status: p.marital_status.as_deref().and_then(MaritalStatus::parse),
        phone: p.phone,
        address: p.address,
        village: p.village,
        district: p.district,
        regency: p.regency,
        province: p.province,
        mother_name: p.mother_name,
        emergency_name: p.emergency_name,
        emergency_phone: p.emergency_phone,
        ihs_number: p.ihs_number,
        created_at: p.created_at,
        updated_at: p.updated_at,
    }
}

/// Masks all but the last four digits of a NIK.
pub(crate) fn mask_nik(nik: &str) -> String {
    let keep = nik.len().saturating_sub(4);
    format!("{}{}", "*".repeat(keep), &nik[keep..])
}

fn summary(p: PatientRow) -> PatientSummary {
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

fn phone(field: &'static str, value: Option<&str>) -> AppResult<Option<String>> {
    match value.map(str::trim).filter(|v| !v.is_empty()) {
        None => Ok(None),
        Some(v) => normalize_phone(v)
            .map(Some)
            .map_err(|_| AppError::invalid(field, "patient.phone_invalid")),
    }
}

/// Checks the input and fills the fields of a row (ID and MRN are set by
/// the caller).
fn fill(row: &mut PatientRow, input: &PatientInput, today: time::Date) -> AppResult<()> {
    let nik = match input
        .nik
        .as_deref()
        .map(str::trim)
        .filter(|v| !v.is_empty())
    {
        Some(v) => Some(Nik::parse(v)?.as_str().to_owned()),
        None => None,
    };
    match (&nik, input.nik_absent_reason) {
        (None, None) => return Err(AppError::invalid("nik", "patient.nik_required")),
        (Some(_), Some(_)) => {
            return Err(AppError::invalid(
                "nik_absent_reason",
                "patient.nik_reason_with_nik",
            ));
        }
        _ => {}
    }
    let other_identifier =
        validate::optional("other_identifier", input.other_identifier.as_deref(), 64)?;
    if input.nik_absent_reason == Some(NikAbsentReason::ForeignNational)
        && other_identifier.is_none()
    {
        return Err(AppError::invalid(
            "other_identifier",
            "patient.passport_required",
        ));
    }
    if input.birth_date > today || input.birth_date.year() < 1900 {
        return Err(AppError::invalid(
            "birth_date",
            "patient.birth_date_invalid",
        ));
    }
    row.nik = nik;
    row.nik_absent_reason = input.nik_absent_reason.map(|r| r.as_str().to_owned());
    row.other_identifier = other_identifier;
    row.full_name = validate::required("full_name", &input.full_name, 200)?;
    row.birth_place = validate::optional("birth_place", input.birth_place.as_deref(), 100)?;
    row.birth_date = input.birth_date;
    row.sex = input.sex.as_str().to_owned();
    row.religion = input.religion.map(|v| v.as_str().to_owned());
    row.occupation = validate::optional("occupation", input.occupation.as_deref(), 100)?;
    row.education = input.education.map(|v| v.as_str().to_owned());
    row.marital_status = input.marital_status.map(|v| v.as_str().to_owned());
    row.phone = phone("phone", input.phone.as_deref())?;
    row.address = validate::optional("address", input.address.as_deref(), 300)?;
    row.village = validate::optional("village", input.village.as_deref(), 100)?;
    row.district = validate::optional("district", input.district.as_deref(), 100)?;
    row.regency = validate::optional("regency", input.regency.as_deref(), 100)?;
    row.province = validate::optional("province", input.province.as_deref(), 100)?;
    row.mother_name = validate::optional("mother_name", input.mother_name.as_deref(), 200)?;
    row.emergency_name =
        validate::optional("emergency_name", input.emergency_name.as_deref(), 200)?;
    row.emergency_phone = phone("emergency_phone", input.emergency_phone.as_deref())?;
    Ok(())
}

pub(crate) fn empty_row(facility: Uuid) -> PatientRow {
    let now = OffsetDateTime::now_utc();
    PatientRow {
        id: Uuid::now_v7(),
        facility_id: facility,
        mrn: String::new(),
        nik: None,
        nik_absent_reason: None,
        other_identifier: None,
        full_name: String::new(),
        birth_place: None,
        birth_date: now.date(),
        sex: Sex::Unknown.as_str().into(),
        religion: None,
        occupation: None,
        education: None,
        marital_status: None,
        phone: None,
        address: None,
        village: None,
        district: None,
        regency: None,
        province: None,
        mother_name: None,
        emergency_name: None,
        emergency_phone: None,
        ihs_number: None,
        created_at: now,
        updated_at: now,
    }
}

/// Registers a new patient and gives out the next medical record number.
/// A NIK already on record is a conflict: open that patient instead.
pub async fn create(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    input: &PatientInput,
) -> AppResult<Patient> {
    p.require(FacilityId(facility), codes::PATIENT_MANAGE)?;
    let mut tx = app.facility_tx(facility).await?;
    let (today, _) = core::facility_today(&mut tx, facility).await?;
    let mut row = empty_row(facility);
    fill(&mut row, input, today)?;
    if let Some(nik) = &row.nik
        && repo::find_by_identifier(&mut tx, facility, None, Some(nik))
            .await?
            .is_some()
    {
        return Err(AppError::Conflict("patient.nik_exists"));
    }
    let n = repo::next_mrn_value(&mut tx, facility).await?;
    row.mrn = format_mrn(n)?;
    repo::insert(&mut tx, &row, Some(p.user_id.0)).await?;
    let mut r = audit_for(
        meta,
        p,
        facility,
        "patient.patient.create",
        "patient",
        row.id,
    );
    r.details = serde_json::json!({ "mrn": row.mrn });
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    let saved = repo::get(&mut tx, facility, row.id)
        .await?
        .ok_or(AppError::NotFound("patient.not_found"))?;
    tx.commit().await?;
    Ok(patient_dto(saved))
}

/// Corrects a patient's identity. The medical record number stays.
pub async fn update(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
    input: &PatientInput,
) -> AppResult<Patient> {
    p.require(FacilityId(facility), codes::PATIENT_MANAGE)?;
    let mut tx = app.facility_tx(facility).await?;
    let mut row = repo::get(&mut tx, facility, id)
        .await?
        .ok_or(AppError::NotFound("patient.not_found"))?;
    let before_nik = row.nik.clone();
    let (today, _) = core::facility_today(&mut tx, facility).await?;
    fill(&mut row, input, today)?;
    if row.nik != before_nik
        && let Some(nik) = &row.nik
        && repo::find_by_identifier(&mut tx, facility, None, Some(nik))
            .await?
            .is_some_and(|other| other.id != id)
    {
        return Err(AppError::Conflict("patient.nik_exists"));
    }
    repo::update(&mut tx, &row, p.user_id.0).await?;
    let mut r = audit_for(meta, p, facility, "patient.patient.update", "patient", id);
    r.details = serde_json::json!({ "nik_changed": row.nik != before_nik });
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    let saved = repo::get(&mut tx, facility, id)
        .await?
        .ok_or(AppError::NotFound("patient.not_found"))?;
    tx.commit().await?;
    Ok(patient_dto(saved))
}

/// Opens a patient's identity; recorded as a read in the audit log.
pub async fn get(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
) -> AppResult<Patient> {
    p.require(FacilityId(facility), codes::PATIENT_READ)?;
    let mut tx = app.facility_tx(facility).await?;
    let row = repo::get(&mut tx, facility, id)
        .await?
        .ok_or(AppError::NotFound("patient.not_found"))?;
    let r = audit_for(meta, p, facility, "patient.patient.read", "patient", id);
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    tx.commit().await?;
    Ok(patient_dto(row))
}

fn details_dto(d: DetailRow) -> PatientDetails {
    PatientDetails {
        ethnicity: d.ethnicity,
        language: d.language,
        disabilities: d
            .disabilities
            .iter()
            .filter_map(|x| Disability::parse(x))
            .collect(),
        employer: d.employer,
        force: d.force.as_deref().and_then(Force::parse),
        force_status: d.force_status.as_deref().and_then(ForceStatus::parse),
        force_grade: d.force_grade,
        force_rank: d.force_rank,
        force_unit: d.force_unit,
        force_position: d.force_position,
        note: d.note,
    }
}

/// What is recorded about a patient beyond the identity.
pub async fn details(
    app: &App,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
) -> AppResult<PatientDetails> {
    p.require(FacilityId(facility), codes::PATIENT_READ)?;
    let mut tx = app.facility_tx(facility).await?;
    Ok(details_dto(repo::detail(&mut tx, facility, id).await?))
}

pub async fn save_details(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
    input: &PatientDetails,
) -> AppResult<PatientDetails> {
    p.require(FacilityId(facility), codes::PATIENT_MANAGE)?;
    if input.force.is_some() != input.force_status.is_some() {
        return Err(AppError::invalid("force_status", "patient.force_status"));
    }
    let of_force = |field, v: &Option<String>| match input.force {
        Some(_) => validate::optional(field, v.as_deref(), 100),
        None => Ok(None),
    };
    let mut disabilities: Vec<String> = input
        .disabilities
        .iter()
        .map(|d| d.as_str().to_owned())
        .collect();
    disabilities.sort();
    disabilities.dedup();
    let row = DetailRow {
        ethnicity: validate::optional("ethnicity", input.ethnicity.as_deref(), 100)?,
        language: validate::optional("language", input.language.as_deref(), 100)?,
        disabilities,
        employer: validate::optional("employer", input.employer.as_deref(), 200)?,
        force: input.force.map(|f| f.as_str().to_owned()),
        force_status: input.force_status.map(|f| f.as_str().to_owned()),
        force_grade: of_force("force_grade", &input.force_grade)?,
        force_rank: of_force("force_rank", &input.force_rank)?,
        force_unit: of_force("force_unit", &input.force_unit)?,
        force_position: of_force("force_position", &input.force_position)?,
        note: validate::optional("note", input.note.as_deref(), 1000)?,
    };
    let mut tx = app.facility_tx(facility).await?;
    repo::get(&mut tx, facility, id)
        .await?
        .ok_or(AppError::NotFound("patient.not_found"))?;
    repo::save_detail(&mut tx, facility, id, &row, p.user_id.0).await?;
    // The log says that it changed, not what: some of it is sensitive.
    let r = audit_for(meta, p, facility, "patient.detail.update", "patient", id);
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    tx.commit().await?;
    Ok(details_dto(row))
}

pub async fn detail_values(
    app: &App,
    p: &Principal,
    facility: Uuid,
) -> AppResult<PatientDetailValues> {
    p.require(FacilityId(facility), codes::PATIENT_READ)?;
    let mut tx = app.facility_tx(facility).await?;
    let mut out = PatientDetailValues::default();
    for (field, value) in repo::detail_values(&mut tx, facility).await? {
        match field.as_str() {
            "ethnicity" => out.ethnicity.push(value),
            "language" => out.language.push(value),
            "employer" => out.employer.push(value),
            "force_grade" => out.force_grade.push(value),
            "force_rank" => out.force_rank.push(value),
            "force_unit" => out.force_unit.push(value),
            _ => out.force_position.push(value),
        }
    }
    Ok(out)
}

/// Finds patients by medical record number, NIK, or name. A name search
/// needs three letters, so nobody can page through every patient.
pub async fn search(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    query: &str,
    birth_date: Option<time::Date>,
) -> AppResult<Vec<PatientSummary>> {
    p.require(FacilityId(facility), codes::PATIENT_READ)?;
    let q = query.trim();
    let digits = !q.is_empty() && q.chars().all(|c| c.is_ascii_digit() || c == '-');
    let (mrn, nik, name) = if digits && q.len() == 16 && !q.contains('-') {
        (None, Some(q.to_owned()), None)
    } else if digits {
        (normalize_mrn(q), None, None)
    } else if q.chars().filter(|c| c.is_alphabetic()).count() >= 3 {
        (None, None, Some(q.to_owned()))
    } else {
        return Err(AppError::invalid("q", "patient.search_too_short"));
    };
    if mrn.is_none() && nik.is_none() && name.is_none() {
        return Ok(Vec::new());
    }
    let mut tx = app.facility_tx(facility).await?;
    let rows = repo::search(
        &mut tx,
        facility,
        mrn.as_deref(),
        nik.as_deref(),
        name.as_deref(),
        birth_date,
        50,
    )
    .await?;
    // The search itself is recorded, without what was typed.
    let mut r = audit(
        meta,
        Some(p.user_id.0),
        Some(facility),
        "patient.patient.search",
        "patient",
    );
    r.details = serde_json::json!({
        "by": if nik.is_some() { "nik" } else if mrn.is_some() { "mrn" } else { "name" },
        "results": rows.len(),
    });
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    tx.commit().await?;
    Ok(rows.into_iter().map(summary).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nik_mask() {
        assert_eq!(mask_nik("3201011234560001"), "************0001");
    }
}
