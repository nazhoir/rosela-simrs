// SPDX-License-Identifier: AGPL-3.0-or-later
//! Queue numbers of service units (cashier, pharmacy, laboratory). A
//! patient takes a number at a kiosk placed at the unit, or staff give one;
//! the counter calls it, and the call is shown and said like a polyclinic
//! call ("K-007, silakan ke Kasir Loket 2").

use super::audit;
use crate::dto::{
    BoardTicket, BoardUnit, DeviceKind, DeviceSelf, KioskMenu, KioskServiceTicket, KioskTicketUnit,
    NewServiceTicket, ServiceTicket, TicketCall, TicketCallNext, TicketStatus,
};
use crate::events::Event;
use crate::{App, AppError, AppResult, RequestMeta};
use rosela_auth::authz::Principal;
use rosela_db::repo::core::{self, UnitRow};
use rosela_db::repo::ticket::{self as repo, NewTicket, TicketRow};
use rosela_db::repo::visit;
use rosela_domain::facility::UnitKind;
use rosela_domain::ids::FacilityId;
use rosela_domain::permission::codes;
use rosela_domain::visit::{default_queue_prefix, public_initials, queue_code};
use uuid::Uuid;

/// Unit kinds that give queue tickets.
pub const TICKET_KINDS: [UnitKind; 3] =
    [UnitKind::Cashier, UnitKind::Pharmacy, UnitKind::Laboratory];
/// Tickets one kiosk may print per minute; more is someone playing with it.
const KIOSK_TICKETS_PER_MINUTE: u64 = 30;

pub fn gives_tickets(kind: &str) -> bool {
    UnitKind::parse(kind).is_some_and(|k| TICKET_KINDS.contains(&k))
}

fn dto(t: TicketRow) -> ServiceTicket {
    ServiceTicket {
        id: t.id,
        unit_id: t.unit_id,
        unit_name: t.unit_name,
        ticket_date: t.ticket_date,
        number: t.number,
        queue_code: t.code,
        status: TicketStatus::parse(&t.status).unwrap_or(TicketStatus::Waiting),
        counter: t.counter,
        call_count: t.call_count,
        source: t.source,
        visit_id: t.visit_id,
        patient_name: t.patient_name,
        mrn: t.mrn,
        issued_at: t.issued_at,
        called_at: t.called_at,
        served_at: t.served_at,
    }
}

/// Where a call sends the patient: the unit, and its counter when there is one.
pub fn called_to(unit_name: &str, counter: Option<&str>) -> String {
    match counter {
        Some(c) => format!("{unit_name} Loket {c}"),
        None => unit_name.to_owned(),
    }
}

fn counter(value: Option<&str>) -> AppResult<Option<String>> {
    match value.map(str::trim).filter(|v| !v.is_empty()) {
        None => Ok(None),
        Some(v)
            if v.chars().count() <= 10 && v.chars().all(|c| c.is_alphanumeric() || c == ' ') =>
        {
            Ok(Some(v.to_owned()))
        }
        Some(_) => Err(AppError::invalid("counter", "ticket.counter_invalid")),
    }
}

async fn ticket_unit(
    c: &mut rosela_db::PgConnection,
    facility: Uuid,
    id: Uuid,
) -> AppResult<UnitRow> {
    let unit = core::get_unit(c, facility, id)
        .await?
        .ok_or(AppError::NotFound("core.unit_not_found"))?;
    if !unit.is_active || !gives_tickets(&unit.kind) {
        return Err(AppError::invalid("unit_id", "ticket.unit_not_service"));
    }
    Ok(unit)
}

struct Issuer {
    source: &'static str,
    user: Option<Uuid>,
    device: Option<Uuid>,
}

async fn issue_in(
    c: &mut rosela_db::PgConnection,
    facility: Uuid,
    unit: &UnitRow,
    visit_id: Option<Uuid>,
    by: &Issuer,
) -> AppResult<TicketRow> {
    let (day, _) = core::facility_today(c, facility).await?;
    let number = visit::next_queue_number(c, facility, unit.id, day).await?;
    let prefix = unit
        .queue_prefix
        .clone()
        .unwrap_or_else(|| default_queue_prefix(&unit.code));
    let id = Uuid::now_v7();
    repo::insert(
        c,
        &NewTicket {
            id,
            facility_id: facility,
            unit_id: unit.id,
            ticket_date: day,
            number,
            code: &queue_code(&prefix, number),
            visit_id,
            source: by.source,
            issued_by: by.user,
            issued_device: by.device,
        },
    )
    .await?;
    repo::get(c, facility, id)
        .await?
        .ok_or(AppError::NotFound("ticket.not_found"))
}

async fn changed(app: &App, facility: Uuid, t: &TicketRow) {
    app.events
        .to_facility_queue(facility, Event::ticket_changed(t.unit_id, t.id, &t.status))
        .await;
}

/// Today's tickets of a service unit, in number order.
pub async fn list(
    app: &App,
    p: &Principal,
    facility: Uuid,
    unit_id: Uuid,
) -> AppResult<Vec<ServiceTicket>> {
    p.require(FacilityId(facility), codes::TICKET_MANAGE)?;
    let mut tx = app.facility_tx(facility).await?;
    ticket_unit(&mut tx, facility, unit_id).await?;
    let (day, _) = core::facility_today(&mut tx, facility).await?;
    let out = repo::list_day(&mut tx, facility, day, Some(unit_id))
        .await?
        .into_iter()
        .map(dto)
        .collect();
    tx.commit().await?;
    Ok(out)
}

/// Staff give a number, for example to a patient at the counter.
pub async fn issue(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    input: &NewServiceTicket,
) -> AppResult<ServiceTicket> {
    p.require(FacilityId(facility), codes::TICKET_MANAGE)?;
    let mut tx = app.facility_tx(facility).await?;
    let unit = ticket_unit(&mut tx, facility, input.unit_id).await?;
    if let Some(v) = input.visit_id
        && visit::get(&mut tx, facility, v).await?.is_none()
    {
        return Err(AppError::invalid("visit_id", "visit.not_found"));
    }
    let by = Issuer {
        source: "staff",
        user: Some(p.user_id.0),
        device: None,
    };
    let t = issue_in(&mut tx, facility, &unit, input.visit_id, &by).await?;
    let mut r = audit(
        meta,
        Some(p.user_id.0),
        Some(facility),
        "visit.ticket.create",
        "ticket",
    );
    r.resource_id = Some(t.id.to_string());
    r.details = serde_json::json!({ "queue_code": t.code, "visit_id": t.visit_id });
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    tx.commit().await?;
    changed(app, facility, &t).await;
    Ok(dto(t))
}

async fn call_in(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    mut tx: crate::state::Tx,
    id: Uuid,
    counter: Option<String>,
) -> AppResult<ServiceTicket> {
    if !repo::call(&mut tx, facility, id, counter.as_deref(), p.user_id.0).await? {
        return Err(AppError::Validation {
            code: "ticket.status_invalid",
            field: None,
        });
    }
    let t = repo::get(&mut tx, facility, id)
        .await?
        .ok_or(AppError::NotFound("ticket.not_found"))?;
    let mut r = audit(
        meta,
        Some(p.user_id.0),
        Some(facility),
        "visit.ticket.call",
        "ticket",
    );
    r.resource_id = Some(id.to_string());
    r.details = serde_json::json!({ "queue_code": t.code, "counter": t.counter });
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    tx.commit().await?;
    changed(app, facility, &t).await;
    app.events
        .to_facility_queue(
            facility,
            Event::queue_called(
                t.unit_id,
                &called_to(&t.unit_name, t.counter.as_deref()),
                &t.code,
                &t.patient_name
                    .as_deref()
                    .map(public_initials)
                    .unwrap_or_default(),
                &t.unit_call_voice,
            ),
        )
        .await;
    Ok(dto(t))
}

/// Calls the first waiting number of a unit to a counter.
pub async fn call_next(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    input: &TicketCallNext,
) -> AppResult<ServiceTicket> {
    p.require(FacilityId(facility), codes::TICKET_MANAGE)?;
    let counter = counter(input.counter.as_deref())?;
    let mut tx = app.facility_tx(facility).await?;
    ticket_unit(&mut tx, facility, input.unit_id).await?;
    let (day, _) = core::facility_today(&mut tx, facility).await?;
    // Two counters pressing at once get two different numbers.
    let id = repo::lock_next(&mut tx, facility, input.unit_id, day)
        .await?
        .ok_or(AppError::NotFound("queue.empty"))?;
    call_in(app, meta, p, facility, tx, id, counter).await
}

/// Calls a number (again), also one that was skipped.
pub async fn call(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
    input: &TicketCall,
) -> AppResult<ServiceTicket> {
    p.require(FacilityId(facility), codes::TICKET_MANAGE)?;
    let counter = counter(input.counter.as_deref())?;
    let tx = app.facility_tx(facility).await?;
    call_in(app, meta, p, facility, tx, id, counter).await
}

/// Marks a called number as served, or as skipped when nobody came.
pub async fn finish(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
    to: TicketStatus,
) -> AppResult<ServiceTicket> {
    p.require(FacilityId(facility), codes::TICKET_MANAGE)?;
    let mut tx = app.facility_tx(facility).await?;
    if !repo::finish(&mut tx, facility, id, to.as_str()).await? {
        return Err(AppError::Validation {
            code: "ticket.status_invalid",
            field: None,
        });
    }
    let t = repo::get(&mut tx, facility, id)
        .await?
        .ok_or(AppError::NotFound("ticket.not_found"))?;
    let action = if to == TicketStatus::Served {
        "visit.ticket.serve"
    } else {
        "visit.ticket.skip"
    };
    let mut r = audit(meta, Some(p.user_id.0), Some(facility), action, "ticket");
    r.resource_id = Some(id.to_string());
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    tx.commit().await?;
    changed(app, facility, &t).await;
    Ok(dto(t))
}

// ----- devices -----------------------------------------------------------------

/// The board of service units a display serves: the number called last,
/// the next ones, and how many wait. `units` are the facility's units.
pub(crate) async fn board_units(
    c: &mut rosela_db::PgConnection,
    d: &DeviceSelf,
    units: &[UnitRow],
    day: time::Date,
) -> AppResult<Vec<BoardUnit>> {
    let mine: Vec<&UnitRow> = units
        .iter()
        .filter(|u| u.is_active && gives_tickets(&u.kind) && d.serves(u.id))
        .collect();
    if mine.is_empty() {
        return Ok(Vec::new());
    }
    let tickets = repo::list_day(c, d.facility_id, day, None).await?;
    let ticket = |t: &TicketRow| BoardTicket {
        queue_code: t.code.clone(),
        initials: t
            .patient_name
            .as_deref()
            .map(public_initials)
            .unwrap_or_default(),
    };
    Ok(mine
        .into_iter()
        .map(|u| {
            let of: Vec<&TicketRow> = tickets.iter().filter(|t| t.unit_id == u.id).collect();
            let calling = of
                .iter()
                .filter(|t| t.status == "called")
                .max_by_key(|t| t.called_at)
                .map(|t| ticket(t));
            let waiting: Vec<&&TicketRow> = of.iter().filter(|t| t.status == "waiting").collect();
            BoardUnit {
                unit_id: u.id,
                unit_name: u.name.clone(),
                calling,
                next: waiting.iter().take(5).map(|t| ticket(t)).collect(),
                waiting: waiting.len() as i64,
            }
        })
        .collect())
}

fn require_kiosk(d: &DeviceSelf) -> AppResult<()> {
    if d.kind == DeviceKind::Kiosk {
        Ok(())
    } else {
        Err(AppError::Forbidden {
            permission: "device.kiosk".into(),
        })
    }
}

/// What a kiosk offers: polyclinic registration (when it serves a
/// polyclinic) and numbers of the service units it serves.
pub async fn kiosk_menu(app: &App, d: &DeviceSelf) -> AppResult<KioskMenu> {
    require_kiosk(d)?;
    let facility = d.facility_id;
    let mut tx = app.facility_tx(facility).await?;
    let (day, _) = core::facility_today(&mut tx, facility).await?;
    let units = core::list_units(&mut tx, facility).await?;
    let outpatient = units
        .iter()
        .any(|u| u.is_active && u.kind == UnitKind::Outpatient.as_str() && d.serves(u.id));
    let tickets = repo::list_day(&mut tx, facility, day, None).await?;
    let ticket_units = units
        .iter()
        .filter(|u| u.is_active && gives_tickets(&u.kind) && d.serves(u.id))
        .map(|u| KioskTicketUnit {
            unit_id: u.id,
            unit_name: u.name.clone(),
            waiting: tickets
                .iter()
                .filter(|t| t.unit_id == u.id && t.status == "waiting")
                .count() as i64,
        })
        .collect();
    tx.commit().await?;
    Ok(KioskMenu {
        outpatient,
        ticket_units,
    })
}

/// A patient takes a number of a service unit at a kiosk; no identity needed.
pub async fn kiosk_issue(
    app: &App,
    meta: &RequestMeta,
    d: &DeviceSelf,
    unit_id: Uuid,
) -> AppResult<KioskServiceTicket> {
    require_kiosk(d)?;
    if !d.serves(unit_id) {
        return Err(AppError::invalid("unit_id", "kiosk.unit_not_served"));
    }
    if !app
        .limiter
        .hit(
            &format!("kiosk:ticket:{}", d.id),
            KIOSK_TICKETS_PER_MINUTE,
            60,
        )
        .await?
    {
        return Err(AppError::RateLimited);
    }
    let facility = d.facility_id;
    let mut tx = app.facility_tx(facility).await?;
    let unit = ticket_unit(&mut tx, facility, unit_id).await?;
    let by = Issuer {
        source: "kiosk",
        user: None,
        device: Some(d.id),
    };
    let t = issue_in(&mut tx, facility, &unit, None, &by).await?;
    let ahead = repo::list_day(&mut tx, facility, t.ticket_date, Some(unit_id))
        .await?
        .iter()
        .filter(|x| x.number < t.number && x.status == "waiting")
        .count() as i64;
    let mut r = audit(meta, None, Some(facility), "visit.ticket.create", "ticket");
    r.resource_id = Some(t.id.to_string());
    r.details = serde_json::json!({ "queue_code": t.code, "device_id": d.id });
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    tx.commit().await?;
    changed(app, facility, &t).await;
    Ok(KioskServiceTicket {
        queue_code: t.code,
        unit_name: t.unit_name,
        ticket_date: t.ticket_date,
        ahead,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn calls_name_the_counter() {
        assert_eq!(called_to("Kasir", Some("2")), "Kasir Loket 2");
        assert_eq!(called_to("Farmasi", None), "Farmasi");
        assert_eq!(counter(Some("  3 ")).unwrap().as_deref(), Some("3"));
        assert_eq!(counter(Some("")).unwrap(), None);
        assert!(counter(Some("<b>")).is_err());
        assert!(counter(Some("12345678901")).is_err());
    }
}
