// SPDX-License-Identifier: AGPL-3.0-or-later
//! Inpatient care: wards, rooms and beds, the bed board, admissions,
//! moves between beds and the discharge with its summary.
//!
//! An admission is a visit to a ward that stays open (in examination)
//! until the discharge, so notes, diagnoses, prescriptions, laboratory and
//! radiology orders use the same record as any visit. The discharge needs
//! a primary diagnosis and the discharge summary (resume medis); then the
//! stay goes to SATUSEHAT and the cashier can bill it.

use super::{audit, validate};
use crate::dto::{
    Admission, AdmissionInput, AttendingInput, Bed, BedInput, BedOccupant, BedStay,
    BedTransferInput, BedUpdate, BoardBed, ClassTariff, ClassTariffInput, Discharge,
    DischargeInput, PendingAdmission, Room, RoomInput, RoomUpdate, WardQuery,
};
use crate::state::Tx;
use crate::usecase::visits::visit_dto;
use crate::usecase::{aplicares, clinical};
use crate::{App, AppError, AppResult, RequestMeta};
use rosela_auth::authz::Principal;
use rosela_db::repo::inpatient::{self as repo, AdmissionRow, BedRow, Discharge as DischargeRow};
use rosela_db::repo::visit as visits;
use rosela_db::repo::{core, patient};
use rosela_domain::emergency::Disposition;
use rosela_domain::facility::UnitKind;
use rosela_domain::ids::FacilityId;
use rosela_domain::inpatient::{
    AdmissionOrigin, BedStatus, CareClass, DischargeCondition, DischargeKind, EntitledClass,
    RoomSex, check_discharge, length_of_stay,
};
use rosela_domain::patient::Sex;
use rosela_domain::permission::codes;
use rosela_domain::visit::{Payer, VisitSource, VisitStatus, default_queue_prefix, queue_code};
use time::{Duration, OffsetDateTime};
use uuid::Uuid;

fn record(
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    action: &str,
    id: Uuid,
) -> rosela_audit::AuditRecord {
    let mut r = audit(meta, Some(p.user_id.0), Some(facility), action, "visit");
    r.resource_id = Some(id.to_string());
    r
}

// ----- rooms and beds ----------------------------------------------------------------

fn code(field: &'static str, value: &str) -> AppResult<String> {
    let v = validate::required(field, value, 20)?;
    if v.chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '.')
    {
        Ok(v.to_uppercase())
    } else {
        Err(AppError::invalid(field, "inpatient.code_invalid"))
    }
}

pub async fn rooms(app: &App, p: &Principal, facility: Uuid) -> AppResult<Vec<Room>> {
    p.require(FacilityId(facility), codes::UNIT_READ)?;
    let mut tx = app.facility_tx(facility).await?;
    let rooms = repo::list_rooms(&mut tx, facility).await?;
    let beds = repo::board_beds_all(&mut tx, facility).await?;
    Ok(rooms
        .into_iter()
        .map(|r| Room {
            beds: beds
                .iter()
                .filter(|b| b.room_id == r.id)
                .map(|b| Bed {
                    id: b.id,
                    code: b.code.clone(),
                    status: BedStatus::parse(&b.status).unwrap_or(BedStatus::Maintenance),
                    status_at: b.status_at,
                    is_active: b.is_active,
                })
                .collect(),
            id: r.id,
            unit_id: r.unit_id,
            unit_name: r.unit_name,
            code: r.code,
            name: r.name,
            care_class: CareClass::parse(&r.care_class).unwrap_or(CareClass::Class3),
            sex: RoomSex::parse(&r.sex).unwrap_or(RoomSex::Mixed),
            is_active: r.is_active,
        })
        .collect())
}

async fn room_out(tx: &mut Tx, facility: Uuid, id: Uuid) -> AppResult<Room> {
    let r = repo::get_room(tx, facility, id)
        .await?
        .ok_or(AppError::NotFound("inpatient.room_not_found"))?;
    let beds = repo::board_beds_all(tx, facility).await?;
    Ok(Room {
        beds: beds
            .into_iter()
            .filter(|b| b.room_id == r.id)
            .map(|b| Bed {
                id: b.id,
                code: b.code,
                status: BedStatus::parse(&b.status).unwrap_or(BedStatus::Maintenance),
                status_at: b.status_at,
                is_active: b.is_active,
            })
            .collect(),
        id: r.id,
        unit_id: r.unit_id,
        unit_name: r.unit_name,
        code: r.code,
        name: r.name,
        care_class: CareClass::parse(&r.care_class).unwrap_or(CareClass::Class3),
        sex: RoomSex::parse(&r.sex).unwrap_or(RoomSex::Mixed),
        is_active: r.is_active,
    })
}

pub async fn create_room(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    input: &RoomInput,
) -> AppResult<Room> {
    p.require(FacilityId(facility), codes::WARD_MANAGE)?;
    let room_code = code("code", &input.code)?;
    let name = validate::required("name", &input.name, 100)?;
    if input.beds.len() > 40 {
        return Err(AppError::invalid("beds", "inpatient.too_many_beds"));
    }
    let mut bed_codes = Vec::with_capacity(input.beds.len());
    for b in &input.beds {
        let c = code("beds", b)?;
        if bed_codes.contains(&c) {
            return Err(AppError::invalid("beds", "inpatient.bed_code_duplicate"));
        }
        bed_codes.push(c);
    }
    let mut tx = app.facility_tx(facility).await?;
    core::get_unit(&mut tx, facility, input.unit_id)
        .await?
        .filter(|u| u.is_active && u.kind == UnitKind::Inpatient.as_str())
        .ok_or(AppError::invalid("unit_id", "inpatient.unit_not_ward"))?;
    let id = Uuid::now_v7();
    repo::insert_room(
        &mut tx,
        &repo::NewRoom {
            id,
            facility_id: facility,
            unit_id: input.unit_id,
            code: &room_code,
            name: &name,
            care_class: input.care_class.as_str(),
            sex: input.sex.as_str(),
        },
    )
    .await?;
    for c in &bed_codes {
        repo::insert_bed(&mut tx, facility, Uuid::now_v7(), id, c).await?;
    }
    aplicares::room_changed(&mut tx, facility, id).await?;
    let mut r = audit(
        meta,
        Some(p.user_id.0),
        Some(facility),
        "inpatient.room.create",
        "room",
    );
    r.resource_id = Some(id.to_string());
    r.details = serde_json::json!({ "code": room_code, "beds": bed_codes.len() });
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    let out = room_out(&mut tx, facility, id).await?;
    tx.commit().await?;
    Ok(out)
}

pub async fn update_room(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
    input: &RoomUpdate,
) -> AppResult<Room> {
    p.require(FacilityId(facility), codes::WARD_MANAGE)?;
    let name = validate::required("name", &input.name, 100)?;
    let mut tx = app.facility_tx(facility).await?;
    let room = repo::get_room(&mut tx, facility, id)
        .await?
        .ok_or(AppError::NotFound("inpatient.room_not_found"))?;
    // The class of a room with patients would change what their stays are
    // charged; move them first.
    if (room.care_class != input.care_class.as_str() || !input.is_active)
        && repo::room_has_patient(&mut tx, facility, id).await?
    {
        return Err(AppError::Conflict("inpatient.room_occupied"));
    }
    repo::update_room(
        &mut tx,
        facility,
        id,
        &name,
        input.care_class.as_str(),
        input.sex.as_str(),
        input.is_active,
    )
    .await?;
    aplicares::room_changed(&mut tx, facility, id).await?;
    let mut r = audit(
        meta,
        Some(p.user_id.0),
        Some(facility),
        "inpatient.room.update",
        "room",
    );
    r.resource_id = Some(id.to_string());
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    let out = room_out(&mut tx, facility, id).await?;
    tx.commit().await?;
    Ok(out)
}

pub async fn add_bed(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    room_id: Uuid,
    input: &BedInput,
) -> AppResult<Room> {
    p.require(FacilityId(facility), codes::WARD_MANAGE)?;
    let bed_code = code("code", &input.code)?;
    let mut tx = app.facility_tx(facility).await?;
    repo::get_room(&mut tx, facility, room_id)
        .await?
        .ok_or(AppError::NotFound("inpatient.room_not_found"))?;
    let id = Uuid::now_v7();
    repo::insert_bed(&mut tx, facility, id, room_id, &bed_code).await?;
    aplicares::room_changed(&mut tx, facility, room_id).await?;
    let mut r = audit(
        meta,
        Some(p.user_id.0),
        Some(facility),
        "inpatient.bed.create",
        "bed",
    );
    r.resource_id = Some(id.to_string());
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    let out = room_out(&mut tx, facility, room_id).await?;
    tx.commit().await?;
    Ok(out)
}

/// Changes a bed's status by hand (cleaning done, out of use) or takes a
/// free bed out of use. A bed with a patient changes only with the stay.
pub async fn update_bed(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    bed_id: Uuid,
    input: &BedUpdate,
) -> AppResult<Room> {
    let mut tx = app.facility_tx(facility).await?;
    let bed = repo::get_bed(&mut tx, facility, bed_id)
        .await?
        .ok_or(AppError::NotFound("inpatient.bed_not_found"))?;
    if let Some(active) = input.is_active {
        p.require(FacilityId(facility), codes::WARD_MANAGE)?;
        if !repo::set_bed_active(&mut tx, facility, bed_id, active).await? {
            return Err(AppError::Conflict("inpatient.bed_occupied"));
        }
    }
    if let Some(next) = input.status {
        p.require(FacilityId(facility), codes::ADMISSION_MANAGE)?;
        let from = BedStatus::parse(&bed.status).unwrap_or(BedStatus::Maintenance);
        if from != next {
            if !from.can_set(next) {
                return Err(AppError::Conflict("inpatient.bed_status_invalid"));
            }
            if !repo::set_bed_status(&mut tx, facility, bed_id, from.as_str(), next.as_str())
                .await?
            {
                return Err(AppError::Conflict("inpatient.bed_changed"));
            }
        }
    }
    aplicares::room_changed(&mut tx, facility, bed.room_id).await?;
    let mut r = audit(
        meta,
        Some(p.user_id.0),
        Some(facility),
        "inpatient.bed.update",
        "bed",
    );
    r.resource_id = Some(bed_id.to_string());
    r.details = serde_json::json!({
        "status": input.status.map(BedStatus::as_str),
        "is_active": input.is_active,
    });
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    let out = room_out(&mut tx, facility, bed.room_id).await?;
    tx.commit().await?;
    Ok(out)
}

pub async fn class_tariffs(
    app: &App,
    p: &Principal,
    facility: Uuid,
) -> AppResult<Vec<ClassTariff>> {
    p.require(FacilityId(facility), codes::TARIFF_READ)?;
    let mut tx = app.facility_tx(facility).await?;
    let set = repo::list_class_tariffs(&mut tx, facility).await?;
    Ok(CareClass::ALL
        .iter()
        .map(|c| {
            let t = set.iter().find(|t| t.care_class == c.as_str());
            ClassTariff {
                care_class: *c,
                tariff_id: t.map(|t| t.tariff_id),
                tariff_name: t.map(|t| t.tariff_name.clone()),
                amount: t.map(|t| t.amount),
            }
        })
        .collect())
}

/// Chooses the daily tariff of a care class. Stays already paid keep what
/// they were charged.
pub async fn set_class_tariff(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    care_class: CareClass,
    input: &ClassTariffInput,
) -> AppResult<Vec<ClassTariff>> {
    p.require(FacilityId(facility), codes::WARD_MANAGE)?;
    let mut tx = app.facility_tx(facility).await?;
    if let Some(id) = input.tariff_id {
        let tariffs = core::list_tariffs(&mut tx, facility).await?;
        if !tariffs.iter().any(|t| t.id == id && t.is_active) {
            return Err(AppError::invalid("tariff_id", "billing.tariff_not_found"));
        }
    }
    repo::set_class_tariff(&mut tx, facility, care_class.as_str(), input.tariff_id).await?;
    let mut r = audit(
        meta,
        Some(p.user_id.0),
        Some(facility),
        "inpatient.class_tariff.set",
        "care_class",
    );
    r.resource_id = Some(care_class.as_str().into());
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    tx.commit().await?;
    class_tariffs(app, p, facility).await
}

// ----- the board ---------------------------------------------------------------------

/// Every bed of the wards with its status and the patient in it.
pub async fn board(
    app: &App,
    p: &Principal,
    facility: Uuid,
    q: &WardQuery,
) -> AppResult<Vec<BoardBed>> {
    p.require(FacilityId(facility), codes::VISIT_READ)?;
    let mut tx = app.facility_tx(facility).await?;
    let (today, _) = core::facility_today(&mut tx, facility).await?;
    let rows = repo::board(&mut tx, facility, q.unit_id).await?;
    Ok(rows
        .into_iter()
        .map(|b| {
            let occupant = match (b.visit_id, b.patient_id, b.admitted_at, b.admitted_day) {
                (Some(visit_id), Some(patient_id), Some(admitted_at), Some(day)) => {
                    Some(BedOccupant {
                        visit_id,
                        patient_id,
                        mrn: b.mrn.unwrap_or_default(),
                        patient_name: b.patient_name.unwrap_or_default(),
                        sex: b
                            .patient_sex
                            .as_deref()
                            .and_then(Sex::parse)
                            .unwrap_or(Sex::Unknown),
                        admitted_at,
                        attending_name: b.attending_name.unwrap_or_default(),
                        payer: b
                            .payer
                            .as_deref()
                            .and_then(Payer::parse)
                            .unwrap_or(Payer::SelfPay),
                        length_of_stay: length_of_stay(day, today),
                    })
                }
                _ => None,
            };
            BoardBed {
                bed_id: b.bed_id,
                bed_code: b.bed_code,
                status: BedStatus::parse(&b.status).unwrap_or(BedStatus::Maintenance),
                status_at: b.status_at,
                room_id: b.room_id,
                room_code: b.room_code,
                room_name: b.room_name,
                care_class: CareClass::parse(&b.care_class).unwrap_or(CareClass::Class3),
                room_sex: RoomSex::parse(&b.room_sex).unwrap_or(RoomSex::Mixed),
                unit_id: b.unit_id,
                unit_name: b.unit_name,
                occupant,
            }
        })
        .collect())
}

// ----- admissions --------------------------------------------------------------------

async fn admission_dto(
    tx: &mut Tx,
    facility: Uuid,
    a: AdmissionRow,
    history: bool,
) -> AppResult<Admission> {
    let v = visits::get(tx, facility, a.visit_id)
        .await?
        .ok_or(AppError::NotFound("visit.not_found"))?;
    let (today, _) = core::facility_today(tx, facility).await?;
    let until = a.discharged_day.unwrap_or(today);
    let stays = if history {
        repo::stays_of(tx, facility, a.visit_id)
            .await?
            .into_iter()
            .map(|s| BedStay {
                id: s.id,
                bed_id: s.bed_id,
                bed_code: s.bed_code,
                room_name: s.room_name,
                unit_name: s.unit_name,
                care_class: CareClass::parse(&s.care_class).unwrap_or(CareClass::Class3),
                started_at: s.started_at,
                ended_at: s.ended_at,
                reason: s.reason,
                moved_by_name: s.created_by_name,
            })
            .collect()
    } else {
        Vec::new()
    };
    let discharge = match (
        a.discharged_at,
        a.discharge_kind.as_deref().and_then(DischargeKind::parse),
        a.discharge_condition
            .as_deref()
            .and_then(DischargeCondition::parse),
    ) {
        (Some(at), Some(kind), Some(condition)) => Some(Discharge {
            kind,
            condition,
            discharged_at: at,
            time_of_death: a.time_of_death,
            referred_to: a.referred_to,
            reason: a.discharge_reason,
            hospital_course: a.hospital_course,
            instructions: a.discharge_instructions,
            follow_up: a.follow_up,
            discharged_by_name: a.discharged_by_name,
        }),
        _ => None,
    };
    Ok(Admission {
        visit: visit_dto(v),
        origin: AdmissionOrigin::parse(&a.origin).unwrap_or(AdmissionOrigin::Direct),
        origin_visit_id: a.origin_visit_id,
        admitted_at: a.admitted_at,
        attending_id: a.attending_id,
        attending_name: a.attending_name,
        care_class: CareClass::parse(&a.care_class).unwrap_or(CareClass::Class3),
        entitled_class: a.entitled_class.as_deref().and_then(EntitledClass::parse),
        admission_diagnosis: a.admission_diagnosis,
        admission_note: a.admission_note,
        admitted_by_name: a.admitted_by_name,
        // A discharged patient no longer lies in a bed.
        bed_id: discharge.is_none().then_some(a.bed_id).flatten(),
        bed_code: discharge.is_none().then_some(a.bed_code).flatten(),
        room_name: discharge.is_none().then_some(a.room_name).flatten(),
        length_of_stay: length_of_stay(a.admitted_day, until),
        discharge,
        stays,
    })
}

async fn load(tx: &mut Tx, facility: Uuid, visit_id: Uuid) -> AppResult<Admission> {
    let a = repo::get_admission(tx, facility, visit_id)
        .await?
        .ok_or(AppError::NotFound("inpatient.admission_not_found"))?;
    admission_dto(tx, facility, a, true).await
}

pub async fn admissions(
    app: &App,
    p: &Principal,
    facility: Uuid,
    q: &WardQuery,
) -> AppResult<Vec<Admission>> {
    p.require(FacilityId(facility), codes::VISIT_READ)?;
    let mut tx = app.facility_tx(facility).await?;
    let since = if q.recent {
        OffsetDateTime::now_utc() - Duration::days(7)
    } else {
        OffsetDateTime::now_utc() + Duration::days(1)
    };
    let rows = repo::list_admissions(&mut tx, facility, q.unit_id, since).await?;
    let mut out = Vec::with_capacity(rows.len());
    for a in rows {
        out.push(admission_dto(&mut tx, facility, a, false).await?);
    }
    Ok(out)
}

pub async fn get(app: &App, p: &Principal, facility: Uuid, visit_id: Uuid) -> AppResult<Admission> {
    p.require(FacilityId(facility), codes::VISIT_READ)?;
    let mut tx = app.facility_tx(facility).await?;
    load(&mut tx, facility, visit_id).await
}

/// Emergency patients the doctor admitted who have no bed yet.
pub async fn pending(app: &App, p: &Principal, facility: Uuid) -> AppResult<Vec<PendingAdmission>> {
    p.require(FacilityId(facility), codes::VISIT_READ)?;
    let mut tx = app.facility_tx(facility).await?;
    let rows = repo::pending_from_emergency(
        &mut tx,
        facility,
        OffsetDateTime::now_utc() - Duration::days(3),
    )
    .await?;
    Ok(rows
        .into_iter()
        .map(|r| PendingAdmission {
            visit_id: r.visit_id,
            patient_id: r.patient_id,
            mrn: r.mrn,
            patient_name: r.patient_name,
            sex: Sex::parse(&r.sex).unwrap_or(Sex::Unknown),
            payer: Payer::parse(&r.payer).unwrap_or(Payer::SelfPay),
            destination: r.destination,
            disposition_at: r.disposition_at,
            practitioner_id: r.practitioner_id,
            practitioner_name: r.practitioner_name,
            diagnosis: r.diagnosis,
        })
        .collect())
}

async fn check_doctor(tx: &mut Tx, facility: Uuid, id: Uuid) -> AppResult<()> {
    let ok = core::get_employee(tx, facility, id)
        .await?
        .filter(|e| e.is_active)
        .is_some_and(|e| {
            matches!(
                e.practitioner_kind.as_deref(),
                Some("doctor" | "specialist" | "dentist")
            )
        });
    if ok {
        Ok(())
    } else {
        Err(AppError::invalid(
            "attending_id",
            "inpatient.attending_invalid",
        ))
    }
}

/// A free bed the patient may lie in: active, in an active room, and in a
/// room for their sex.
async fn free_bed(tx: &mut Tx, facility: Uuid, bed_id: Uuid, sex: &str) -> AppResult<BedRow> {
    let bed = repo::get_bed(tx, facility, bed_id)
        .await?
        .filter(|b| b.is_active && b.room_active)
        .ok_or(AppError::invalid("bed_id", "inpatient.bed_not_found"))?;
    if bed.status != BedStatus::Available.as_str() {
        return Err(AppError::Conflict("inpatient.bed_unavailable"));
    }
    let room_sex = RoomSex::parse(&bed.room_sex).unwrap_or(RoomSex::Mixed);
    let fits = !matches!(
        (room_sex, Sex::parse(sex)),
        (RoomSex::Male, Some(Sex::Female)) | (RoomSex::Female, Some(Sex::Male))
    );
    if !fits {
        return Err(AppError::invalid("bed_id", "inpatient.room_sex_mismatch"));
    }
    Ok(bed)
}

/// Admits a patient to a free bed. The stay is a visit to the bed's ward,
/// in examination until the discharge.
pub async fn admit(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    input: &AdmissionInput,
) -> AppResult<Admission> {
    p.require(FacilityId(facility), codes::ADMISSION_MANAGE)?;
    let diagnosis = validate::required("admission_diagnosis", &input.admission_diagnosis, 500)?;
    let note = validate::optional("note", input.note.as_deref(), 2000)?;
    if input.payer == Payer::SelfPay && input.entitled_class.is_some() {
        return Err(AppError::invalid(
            "entitled_class",
            "inpatient.entitled_class_bpjs_only",
        ));
    }
    match (input.origin, input.origin_visit_id) {
        (AdmissionOrigin::Emergency, None) => {
            return Err(AppError::invalid(
                "origin_visit_id",
                "inpatient.origin_visit_required",
            ));
        }
        (AdmissionOrigin::Direct, Some(_)) => {
            return Err(AppError::invalid(
                "origin_visit_id",
                "inpatient.origin_visit_direct",
            ));
        }
        _ => {}
    }
    let mut tx = app.facility_tx(facility).await?;
    let pat = patient::get(&mut tx, facility, input.patient_id)
        .await?
        .ok_or(AppError::NotFound("patient.not_found"))?;
    if repo::open_admission_of(&mut tx, facility, pat.id)
        .await?
        .is_some()
    {
        return Err(AppError::Conflict("inpatient.already_admitted"));
    }
    if let Some(origin_id) = input.origin_visit_id {
        let from = visits::get(&mut tx, facility, origin_id)
            .await?
            .filter(|v| v.patient_id == pat.id)
            .ok_or(AppError::invalid(
                "origin_visit_id",
                "inpatient.origin_visit_invalid",
            ))?;
        let er = repo::emergency_disposition(&mut tx, facility, origin_id).await?;
        let ok = match input.origin {
            AdmissionOrigin::Emergency => {
                er.is_some_and(|(_, d)| d.as_deref() == Some(Disposition::Admitted.as_str()))
            }
            AdmissionOrigin::Outpatient => {
                er.is_none()
                    && repo::admission_state(&mut tx, facility, origin_id)
                        .await?
                        .is_none()
                    && from.status != VisitStatus::Cancelled.as_str()
            }
            AdmissionOrigin::Direct => false,
        };
        if !ok {
            return Err(AppError::invalid(
                "origin_visit_id",
                "inpatient.origin_visit_invalid",
            ));
        }
        if repo::origin_taken(&mut tx, facility, origin_id).await? {
            return Err(AppError::Conflict("inpatient.origin_visit_taken"));
        }
    }
    check_doctor(&mut tx, facility, input.attending_id).await?;
    let bed = free_bed(&mut tx, facility, input.bed_id, &pat.sex).await?;
    let ward = core::get_unit(&mut tx, facility, bed.unit_id)
        .await?
        .filter(|u| u.is_active)
        .ok_or(AppError::invalid("bed_id", "inpatient.unit_not_ward"))?;
    let (day, _) = core::facility_today(&mut tx, facility).await?;
    let number = visits::next_queue_number(&mut tx, facility, ward.id, day).await?;
    let prefix = ward
        .queue_prefix
        .clone()
        .unwrap_or_else(|| default_queue_prefix(&ward.code));
    let visit_id = Uuid::now_v7();
    visits::insert(
        &mut tx,
        &visits::NewVisit {
            id: visit_id,
            facility_id: facility,
            patient_id: pat.id,
            unit_id: ward.id,
            practitioner_id: Some(input.attending_id),
            schedule_id: None,
            visit_date: day,
            payer: input.payer.as_str().to_owned(),
            queue_number: number,
            queue_code: queue_code(&prefix, number),
            source: VisitSource::Desk.as_str().to_owned(),
            registered_by: Some(p.user_id.0),
            registered_device: None,
        },
    )
    .await?;
    visits::set_status(
        &mut tx,
        facility,
        visit_id,
        VisitStatus::Waiting.as_str(),
        VisitStatus::InExam.as_str(),
        None,
    )
    .await?;
    repo::insert_admission(
        &mut tx,
        &repo::NewAdmission {
            visit_id,
            facility_id: facility,
            patient_id: pat.id,
            origin: input.origin.as_str(),
            origin_visit_id: input.origin_visit_id,
            attending_id: input.attending_id,
            care_class: &bed.care_class,
            entitled_class: input.entitled_class.map(EntitledClass::as_str),
            admission_diagnosis: &diagnosis,
            admission_note: note.as_deref(),
            admitted_by: p.user_id.0,
        },
    )
    .await?;
    repo::insert_stay(
        &mut tx,
        facility,
        visit_id,
        bed.id,
        &bed.care_class,
        None,
        p.user_id.0,
    )
    .await?;
    if !repo::set_bed_status(
        &mut tx,
        facility,
        bed.id,
        BedStatus::Available.as_str(),
        BedStatus::Occupied.as_str(),
    )
    .await?
    {
        return Err(AppError::Conflict("inpatient.bed_unavailable"));
    }
    aplicares::room_changed(&mut tx, facility, bed.room_id).await?;
    let mut r = record(meta, p, facility, "inpatient.admission.create", visit_id);
    r.details = serde_json::json!({
        "origin": input.origin.as_str(),
        "bed": bed.code,
        "care_class": bed.care_class,
    });
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    let out = load(&mut tx, facility, visit_id).await?;
    tx.commit().await?;
    Ok(out)
}

async fn open_admission(tx: &mut Tx, facility: Uuid, visit_id: Uuid) -> AppResult<AdmissionRow> {
    if !visits::lock(tx, facility, visit_id).await? {
        return Err(AppError::NotFound("visit.not_found"));
    }
    let a = repo::get_admission(tx, facility, visit_id)
        .await?
        .ok_or(AppError::NotFound("inpatient.admission_not_found"))?;
    if a.discharged_at.is_some() {
        return Err(AppError::Conflict("inpatient.discharged"));
    }
    Ok(a)
}

/// Ends the current bed stay and leaves the bed to be cleaned.
async fn leave_bed(tx: &mut Tx, facility: Uuid, visit_id: Uuid) -> AppResult<()> {
    if let Some(bed) = repo::end_stay(tx, facility, visit_id).await? {
        if !repo::set_bed_status(
            tx,
            facility,
            bed,
            BedStatus::Occupied.as_str(),
            BedStatus::Cleaning.as_str(),
        )
        .await?
        {
            return Err(AppError::Conflict("inpatient.bed_changed"));
        }
        if let Some(b) = repo::get_bed(tx, facility, bed).await? {
            aplicares::room_changed(tx, facility, b.room_id).await?;
        }
    }
    Ok(())
}

/// Moves the patient to another free bed, in the same ward or another;
/// the care class follows the new room.
pub async fn transfer(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    visit_id: Uuid,
    input: &BedTransferInput,
) -> AppResult<Admission> {
    p.require(FacilityId(facility), codes::ADMISSION_MANAGE)?;
    let reason = validate::required("reason", &input.reason, 500)?;
    let mut tx = app.facility_tx(facility).await?;
    let a = open_admission(&mut tx, facility, visit_id).await?;
    if a.bed_id == Some(input.bed_id) {
        return Err(AppError::invalid("bed_id", "inpatient.same_bed"));
    }
    let pat = patient::get(&mut tx, facility, a.patient_id)
        .await?
        .ok_or(AppError::NotFound("patient.not_found"))?;
    let bed = free_bed(&mut tx, facility, input.bed_id, &pat.sex).await?;
    leave_bed(&mut tx, facility, visit_id).await?;
    repo::insert_stay(
        &mut tx,
        facility,
        visit_id,
        bed.id,
        &bed.care_class,
        Some(&reason),
        p.user_id.0,
    )
    .await?;
    if !repo::set_bed_status(
        &mut tx,
        facility,
        bed.id,
        BedStatus::Available.as_str(),
        BedStatus::Occupied.as_str(),
    )
    .await?
    {
        return Err(AppError::Conflict("inpatient.bed_unavailable"));
    }
    repo::set_care_class(&mut tx, facility, visit_id, &bed.care_class).await?;
    aplicares::room_changed(&mut tx, facility, bed.room_id).await?;
    visits::set_unit_and_practitioner(&mut tx, facility, visit_id, bed.unit_id, a.attending_id)
        .await?;
    let mut r = record(meta, p, facility, "inpatient.admission.transfer", visit_id);
    r.details = serde_json::json!({ "bed": bed.code, "care_class": bed.care_class });
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    let out = load(&mut tx, facility, visit_id).await?;
    tx.commit().await?;
    Ok(out)
}

/// Hands the patient to another attending doctor (DPJP).
pub async fn set_attending(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    visit_id: Uuid,
    input: &AttendingInput,
) -> AppResult<Admission> {
    p.require(FacilityId(facility), codes::ADMISSION_MANAGE)?;
    let mut tx = app.facility_tx(facility).await?;
    let a = open_admission(&mut tx, facility, visit_id).await?;
    check_doctor(&mut tx, facility, input.attending_id).await?;
    repo::set_attending(&mut tx, facility, visit_id, input.attending_id).await?;
    let v = visits::get(&mut tx, facility, visit_id)
        .await?
        .ok_or(AppError::NotFound("visit.not_found"))?;
    visits::set_unit_and_practitioner(&mut tx, facility, visit_id, v.unit_id, input.attending_id)
        .await?;
    let mut r = record(meta, p, facility, "inpatient.attending.change", visit_id);
    r.details = serde_json::json!({ "from": a.attending_id, "to": input.attending_id });
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    let out = load(&mut tx, facility, visit_id).await?;
    tx.commit().await?;
    Ok(out)
}

/// Discharges the patient with the discharge summary. The bed is left to
/// be cleaned, the visit finishes, its last draft prescription goes to the
/// pharmacy and the stay is queued for SATUSEHAT.
pub async fn discharge(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    visit_id: Uuid,
    input: &DischargeInput,
) -> AppResult<Admission> {
    p.require(FacilityId(facility), codes::DISCHARGE_RECORD)?;
    check_discharge(input.kind, input.condition)?;
    let course = validate::required("hospital_course", &input.hospital_course, 4000)?;
    let instructions = validate::optional("instructions", input.instructions.as_deref(), 2000)?;
    let follow_up = validate::optional("follow_up", input.follow_up.as_deref(), 500)?;
    let referred_to = validate::optional("referred_to", input.referred_to.as_deref(), 200)?;
    let reason = validate::optional("reason", input.reason.as_deref(), 1000)?;
    if input.kind == DischargeKind::Referred && referred_to.is_none() {
        return Err(AppError::invalid(
            "referred_to",
            "inpatient.referred_to_required",
        ));
    }
    if matches!(
        input.kind,
        DischargeKind::Referred | DischargeKind::AgainstAdvice
    ) && reason.is_none()
    {
        return Err(AppError::invalid("reason", "inpatient.reason_required"));
    }
    let mut tx = app.facility_tx(facility).await?;
    let a = open_admission(&mut tx, facility, visit_id).await?;
    let time_of_death = if input.kind == DischargeKind::Died {
        let t = input.time_of_death.ok_or(AppError::invalid(
            "time_of_death",
            "inpatient.time_of_death_required",
        ))?;
        if t > OffsetDateTime::now_utc() + Duration::minutes(5) || t < a.admitted_at {
            return Err(AppError::invalid(
                "time_of_death",
                "inpatient.time_of_death_invalid",
            ));
        }
        Some(t)
    } else {
        None
    };
    clinical::check_diagnosis(&mut tx, facility, visit_id).await?;
    if !repo::set_discharge(
        &mut tx,
        facility,
        visit_id,
        &DischargeRow {
            kind: input.kind.as_str(),
            condition: input.condition.as_str(),
            time_of_death,
            referred_to: referred_to.as_deref(),
            reason: reason.as_deref(),
            hospital_course: &course,
            instructions: instructions.as_deref(),
            follow_up: follow_up.as_deref(),
            by: p.user_id.0,
        },
    )
    .await?
    {
        return Err(AppError::Conflict("inpatient.discharged"));
    }
    leave_bed(&mut tx, facility, visit_id).await?;
    if !visits::set_status(
        &mut tx,
        facility,
        visit_id,
        VisitStatus::InExam.as_str(),
        VisitStatus::Finished.as_str(),
        None,
    )
    .await?
    {
        return Err(AppError::Conflict("visit.changed"));
    }
    let submitted = clinical::on_finish(&mut tx, facility, visit_id).await?;
    let mut r = record(meta, p, facility, "inpatient.admission.discharge", visit_id);
    r.details = serde_json::json!({
        "kind": input.kind.as_str(),
        "condition": input.condition.as_str(),
    });
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    let out = load(&mut tx, facility, visit_id).await?;
    tx.commit().await?;
    clinical::after_finish(app, facility, visit_id, submitted).await;
    Ok(out)
}
