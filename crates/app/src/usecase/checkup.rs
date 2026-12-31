// SPDX-License-Identifier: AGPL-3.0-or-later
//! Check-ups that a company books for its people. Each person has an
//! appointment like any other, so arriving, queueing and paying go the usual
//! way.

use super::cashier::{active_guarantor, number};
use super::{audit_for, lookup, validate};
use crate::dto::{
    Checkup, CheckupDetail, CheckupInput, CheckupPeopleInput, CheckupPerson, CheckupPersonInput,
    CheckupQuery, CheckupResults,
};
use crate::state::Tx;
use crate::{App, AppError, AppResult, RequestMeta};
use rosela_auth::authz::Principal;
use rosela_db::repo::checkup::{self as repo, CheckupRow, NewCheckup};
use rosela_db::repo::planning::{self, NewAppointment};
use rosela_db::repo::{audit, core};
use rosela_domain::facility::UnitKind;
use rosela_domain::ids::FacilityId;
use rosela_domain::patient::normalize_phone;
use rosela_domain::permission::codes;
use rosela_domain::visit::{AppointmentStatus, Payer};
use serde_json::json;
use time::{Date, Duration};
use uuid::Uuid;

const DAYS_AHEAD: i64 = 366;
const MAX_PEOPLE: usize = 500;

fn dto(k: CheckupRow) -> Checkup {
    Checkup {
        id: k.id,
        number: k.number,
        guarantor_id: k.guarantor_id,
        guarantor_name: k.guarantor_name,
        unit_id: k.unit_id,
        unit_name: k.unit_name,
        day: k.day,
        note: k.note,
        created_by_name: k.created_by_name,
        people: k.people,
        arrived: k.arrived,
        ready: k.ready,
    }
}

pub async fn list(
    app: &App,
    p: &Principal,
    facility: Uuid,
    q: &CheckupQuery,
) -> AppResult<Vec<Checkup>> {
    p.require(FacilityId(facility), codes::VISIT_READ)?;
    let mut tx = app.facility_tx(facility).await?;
    let period = lookup::period(&mut tx, facility, q.from, q.to, "stats.range_reversed").await?;
    let rows = repo::checkups(&mut tx, facility, None, q.guarantor_id, Some(period)).await?;
    Ok(rows.into_iter().map(dto).collect())
}

async fn one_checkup(tx: &mut Tx, facility: Uuid, id: Uuid) -> AppResult<CheckupRow> {
    repo::checkups(tx, facility, Some(id), None, None)
        .await?
        .pop()
        .ok_or(AppError::NotFound("visit.checkup_not_found"))
}

async fn detail(tx: &mut Tx, facility: Uuid, id: Uuid) -> AppResult<CheckupDetail> {
    let k = one_checkup(tx, facility, id).await?;
    let today = core::facility_today(tx, facility).await?.0;
    let past = k.day < today;
    let list = repo::people(tx, facility, id)
        .await?
        .into_iter()
        .map(|a| CheckupPerson {
            id: a.id,
            patient_id: a.patient_id,
            mrn: a.mrn,
            full_name: a.full_name,
            phone: a.phone,
            employee_no: a.employee_no,
            status: match AppointmentStatus::parse(&a.status) {
                Some(AppointmentStatus::Booked) | None if past => AppointmentStatus::Absent,
                s => s.unwrap_or(AppointmentStatus::Booked),
            },
            visit_id: a.visit_id,
            results_at: a.results_at,
        })
        .collect();
    Ok(CheckupDetail {
        checkup: dto(k),
        list,
    })
}

pub async fn one(app: &App, p: &Principal, facility: Uuid, id: Uuid) -> AppResult<CheckupDetail> {
    p.require(FacilityId(facility), codes::VISIT_READ)?;
    let mut tx = app.facility_tx(facility).await?;
    detail(&mut tx, facility, id).await
}

struct Person {
    full_name: String,
    phone: Option<String>,
    employee_no: Option<String>,
}

fn checked(people: &[CheckupPersonInput]) -> AppResult<Vec<Person>> {
    if people.is_empty() || people.len() > MAX_PEOPLE {
        return Err(AppError::invalid("people", "visit.checkup_people"));
    }
    people
        .iter()
        .map(|x| {
            Ok(Person {
                full_name: validate::required("full_name", &x.full_name, 200)?,
                phone: match x.phone.as_deref().map(str::trim) {
                    None | Some("") => None,
                    Some(v) => Some(normalize_phone(v)?),
                },
                employee_no: validate::optional("employee_no", x.employee_no.as_deref(), 40)?,
            })
        })
        .collect()
}

async fn check_day(tx: &mut Tx, facility: Uuid, day: Date) -> AppResult<()> {
    let today = core::facility_today(tx, facility).await?.0;
    if day < today || day > today + Duration::days(DAYS_AHEAD) {
        return Err(AppError::invalid("day", "visit.appointment_day"));
    }
    Ok(())
}

/// Makes the appointments of the people. The company brings them, so a phone
/// number is not needed.
async fn book(
    tx: &mut Tx,
    facility: Uuid,
    to: (Uuid, Uuid, Date),
    people: &[Person],
    by: Uuid,
) -> AppResult<()> {
    let (checkup_id, unit_id, day) = to;
    for x in people {
        let id = Uuid::now_v7();
        let new = NewAppointment {
            id,
            patient_id: None,
            full_name: &x.full_name,
            phone: x.phone.as_deref(),
            unit_id,
            schedule_id: None,
            practitioner_id: None,
            day,
            // The cashier puts what the company pays on its account.
            payer: Payer::SelfPay.as_str(),
            note: None,
        };
        planning::insert_appointment(tx, facility, &new, by).await?;
        repo::join(tx, facility, id, checkup_id, x.employee_no.as_deref()).await?;
    }
    Ok(())
}

pub async fn create(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    input: &CheckupInput,
) -> AppResult<CheckupDetail> {
    p.require(FacilityId(facility), codes::VISIT_MANAGE)?;
    let people = checked(&input.people)?;
    let note = validate::optional("note", input.note.as_deref(), 500)?;
    let by = p.user_id.0;
    let mut tx = app.facility_tx(facility).await?;
    check_day(&mut tx, facility, input.day).await?;
    active_guarantor(&mut tx, facility, input.guarantor_id).await?;
    core::get_unit(&mut tx, facility, input.unit_id)
        .await?
        .filter(|u| u.is_active && u.kind == UnitKind::Outpatient.as_str())
        .ok_or(AppError::invalid("unit_id", "visit.unit_not_outpatient"))?;
    let id = Uuid::now_v7();
    let no = number(&mut tx, facility, "MC").await?;
    let new = NewCheckup {
        id,
        number: &no,
        guarantor_id: input.guarantor_id,
        unit_id: input.unit_id,
        day: input.day,
        note: note.as_deref(),
    };
    repo::insert_checkup(&mut tx, facility, &new, by).await?;
    book(
        &mut tx,
        facility,
        (id, input.unit_id, input.day),
        &people,
        by,
    )
    .await?;
    let mut r = audit_for(meta, p, facility, "visit.checkup.create", "checkup", id);
    r.details = json!({ "number": no, "people": people.len() });
    audit::append(&mut tx, &r).await?;
    let out = detail(&mut tx, facility, id).await?;
    tx.commit().await?;
    Ok(out)
}

pub async fn add_people(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
    input: &CheckupPeopleInput,
) -> AppResult<CheckupDetail> {
    p.require(FacilityId(facility), codes::VISIT_MANAGE)?;
    let people = checked(&input.people)?;
    let mut tx = app.facility_tx(facility).await?;
    let k = one_checkup(&mut tx, facility, id).await?;
    check_day(&mut tx, facility, k.day).await?;
    book(
        &mut tx,
        facility,
        (id, k.unit_id, k.day),
        &people,
        p.user_id.0,
    )
    .await?;
    let mut r = audit_for(meta, p, facility, "visit.checkup.add", "checkup", id);
    r.details = json!({ "number": k.number, "people": people.len() });
    audit::append(&mut tx, &r).await?;
    let out = detail(&mut tx, facility, id).await?;
    tx.commit().await?;
    Ok(out)
}

pub async fn set_ready(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
    person: Uuid,
    input: &CheckupResults,
) -> AppResult<CheckupDetail> {
    p.require(FacilityId(facility), codes::VISIT_MANAGE)?;
    let mut tx = app.facility_tx(facility).await?;
    one_checkup(&mut tx, facility, id).await?;
    if !repo::set_ready(&mut tx, facility, id, person, input.ready, p.user_id.0).await? {
        return Err(AppError::Conflict("visit.checkup_not_arrived"));
    }
    let mut r = audit_for(
        meta,
        p,
        facility,
        "visit.checkup.results",
        "appointment",
        person,
    );
    r.details = json!({ "ready": input.ready });
    audit::append(&mut tx, &r).await?;
    let out = detail(&mut tx, facility, id).await?;
    tx.commit().await?;
    Ok(out)
}
