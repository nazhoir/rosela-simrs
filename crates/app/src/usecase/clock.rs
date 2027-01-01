// SPDX-License-Identifier: AGPL-3.0-or-later
//! Attendance by card and by attendance machine.
//!
//! A station is a paired device where staff scan the barcode of their card.
//! A machine recognises people by itself and sends a number and a time.
//! Both only add scans; the attendance of a day is worked out again from all
//! scans of that day, so it does not matter when they arrive.
//!
//! Rosela never keeps a fingerprint, face or photo. What a machine sends of
//! that kind is thrown away unread.

use super::queue::require_kind;
use super::{audit_for, lookup, validate};
use crate::dto::{
    CardScanResult, CardScanned, ClockCardInput, ClockIdentity, ClockLogInput, ClockLogRead,
    ClockMachine, ClockMachineInput, ClockPinInput, ClockPunch, ClockPunchQuery, DeviceKind,
    DeviceSelf, UnknownPin,
};
use crate::state::Tx;
use crate::{App, AppError, AppResult, RequestMeta};
use rosela_auth::authz::Principal;
use rosela_db::repo::clock::{self as repo, IdentityRow, MachineRow};
use rosela_db::repo::{audit, hr};
use rosela_domain::clock::{self as domain, Duty, Evening, REPEAT_MINUTES, duty_day};
use rosela_domain::hr::ClockSource;
use rosela_domain::ids::FacilityId;
use rosela_domain::permission::codes;
use serde_json::{Value, json};
use time::{Duration, OffsetDateTime};
use uuid::Uuid;

/// Scans settled in one transaction; a machine with years of records sends
/// far more.
const SETTLE: usize = 1000;
/// Lines of a log in one request.
const MAX_LINES: usize = 10_000;
/// A card scanned again this soon is the same scan.
const SAME_SCAN: Duration = Duration::seconds(30);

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

// ----- scans into attendance ------------------------------------------------------

/// Finds the day of scans nobody looked at yet and works out those days.
/// True when more are waiting. With an employee, only theirs.
async fn settle(tx: &mut Tx, facility: Uuid, employee: Option<Uuid>) -> AppResult<bool> {
    repo::lock_settling(tx, facility).await?;
    let open = repo::open_punches(tx, facility, employee, SETTLE as i64).await?;
    let more = open.len() == SETTLE;
    let mut by_person = open;
    by_person.sort_by_key(|p| (p.employee_id, p.at));
    for p in by_person {
        let duties: Vec<Duty> = repo::duties_around(tx, p.employee_id, p.today)
            .await?
            .into_iter()
            .map(|d| Duty {
                day: d.day,
                starts_at: d.starts_at,
                ends_at: d.ends_at,
            })
            .collect();
        let evening = repo::evening_before(tx, p.employee_id, p.today).await?.map(
            |(clock_in_at, clock_out_at)| Evening {
                clock_in_at,
                clock_out_at,
            },
        );
        let day = duty_day(p.at, p.today, &duties, evening);
        repo::settle_punch(tx, p.id, day).await?;
        // At once: the next scan asks whether an evening is still going on.
        if let Some(day) = day {
            repo::apply_day(tx, facility, p.employee_id, day, REPEAT_MINUTES).await?;
        }
    }
    Ok(more)
}

// ----- who is who -------------------------------------------------------------------

fn identity_dto(r: IdentityRow) -> ClockIdentity {
    ClockIdentity {
        employee_id: r.employee_id,
        employee_number: r.employee_number,
        full_name: r.full_name,
        profession: r.profession,
        card_code: r.card_code,
        machine_pin: r.machine_pin,
    }
}

pub async fn identities(app: &App, p: &Principal, facility: Uuid) -> AppResult<Vec<ClockIdentity>> {
    p.require(FacilityId(facility), codes::CLOCK_MANAGE)?;
    let mut tx = app.facility_tx(facility).await?;
    let rows = repo::identities(&mut tx, facility, None).await?;
    Ok(rows.into_iter().map(identity_dto).collect())
}

async fn identity(tx: &mut Tx, facility: Uuid, employee: Uuid) -> AppResult<IdentityRow> {
    repo::identities(tx, facility, Some(employee))
        .await?
        .pop()
        .ok_or(AppError::NotFound("hr.employee_not_found"))
}

/// Sets the number of an employee in the machines. Scans that came in under
/// it before count from now on.
pub async fn save_pin(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    employee: Uuid,
    i: &ClockPinInput,
) -> AppResult<ClockIdentity> {
    p.require(FacilityId(facility), codes::CLOCK_MANAGE)?;
    let pin = match validate::optional("machine_pin", i.machine_pin.as_deref(), 24)? {
        None => None,
        Some(text) => Some(
            domain::pin(&text).ok_or(AppError::invalid("machine_pin", "hr.clock_pin_invalid"))?,
        ),
    };
    let mut tx = app.facility_tx(facility).await?;
    let old = identity(&mut tx, facility, employee).await?;
    let ids = (old.card_code.as_deref(), pin.as_deref());
    repo::save_identity(&mut tx, facility, employee, ids, p.user_id.0)
        .await
        .map_err(|e| taken(e, "hr.clock_pin_taken"))?;
    let claimed = match &pin {
        Some(pin) => repo::claim_pin(&mut tx, facility, pin, employee).await?,
        None => 0,
    };
    log(
        &mut tx,
        meta,
        p,
        facility,
        "hr.clock.pin",
        ("employee", employee),
        json!({ "was": old.machine_pin, "now": pin, "scans": claimed }),
    )
    .await?;
    tx.commit().await?;
    settle_all(app, facility).await?;
    let mut tx = app.facility_tx(facility).await?;
    Ok(identity_dto(identity(&mut tx, facility, employee).await?))
}

fn taken(e: rosela_db::sqlx::Error, code: &'static str) -> AppError {
    if rosela_db::is_unique_violation(&e) {
        AppError::Conflict(code)
    } else {
        e.into()
    }
}

/// Settles what waits, a part at a time. A machine that keeps sending cannot
/// hold this up: the rest is settled on its next visit.
async fn settle_all(app: &App, facility: Uuid) -> AppResult<()> {
    for _ in 0..20 {
        let mut tx = app.facility_tx(facility).await?;
        let more = settle(&mut tx, facility, None).await?;
        tx.commit().await?;
        if !more {
            break;
        }
    }
    Ok(())
}

/// A code nobody can work out from a name or a number. No 0/O or 1/I/L, so
/// it can be typed when the scanner fails.
fn card_code() -> String {
    use rand::Rng;
    const ALPHABET: &[u8] = b"ABCDEFGHJKMNPQRSTUVWXYZ23456789";
    let mut rng = rand::rng();
    (0..12)
        .map(|_| ALPHABET[rng.random_range(0..ALPHABET.len())] as char)
        .collect()
}

pub async fn save_card(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    employee: Uuid,
    i: &ClockCardInput,
) -> AppResult<ClockIdentity> {
    p.require(FacilityId(facility), codes::CLOCK_MANAGE)?;
    let mut tx = app.facility_tx(facility).await?;
    let old = identity(&mut tx, facility, employee).await?;
    let code = i.issue.then(card_code);
    let ids = (code.as_deref(), old.machine_pin.as_deref());
    repo::save_identity(&mut tx, facility, employee, ids, p.user_id.0).await?;
    let action = if i.issue {
        "hr.clock.card_issue"
    } else {
        "hr.clock.card_end"
    };
    let replaced = json!({ "replaced": old.card_code.is_some() });
    let on = ("employee", employee);
    log(&mut tx, meta, p, facility, action, on, replaced).await?;
    let row = identity(&mut tx, facility, employee).await?;
    tx.commit().await?;
    Ok(identity_dto(row))
}

// ----- machines -----------------------------------------------------------------------

fn machine_dto(r: MachineRow) -> ClockMachine {
    ClockMachine {
        id: r.id,
        name: r.name,
        serial_number: r.serial_number,
        network: r.network,
        since: r.since,
        is_active: r.is_active,
        last_seen_at: r.last_seen_at,
    }
}

pub async fn machines(app: &App, p: &Principal, facility: Uuid) -> AppResult<Vec<ClockMachine>> {
    p.require(FacilityId(facility), codes::CLOCK_MANAGE)?;
    let mut tx = app.facility_tx(facility).await?;
    let rows = repo::machines(&mut tx, facility, None).await?;
    Ok(rows.into_iter().map(machine_dto).collect())
}

async fn machine(tx: &mut Tx, facility: Uuid, id: Uuid) -> AppResult<MachineRow> {
    repo::machines(tx, facility, Some(id))
        .await?
        .pop()
        .ok_or(AppError::NotFound("hr.clock_machine_not_found"))
}

pub async fn add_machine(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    i: &ClockMachineInput,
) -> AppResult<ClockMachine> {
    put_machine(app, meta, p, facility, None, i).await
}

pub async fn save_machine(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
    i: &ClockMachineInput,
) -> AppResult<ClockMachine> {
    put_machine(app, meta, p, facility, Some(id), i).await
}

async fn put_machine(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Option<Uuid>,
    i: &ClockMachineInput,
) -> AppResult<ClockMachine> {
    p.require(FacilityId(facility), codes::CLOCK_MANAGE)?;
    let name = validate::required("name", &i.name, 100)?;
    let serial = domain::serial_number(&i.serial_number).ok_or(AppError::invalid(
        "serial_number",
        "hr.clock_serial_invalid",
    ))?;
    let network = match validate::optional("network", i.network.as_deref(), 60)? {
        None => None,
        Some(text) => Some(
            domain::network(&text)
                .ok_or(AppError::invalid("network", "hr.clock_network_invalid"))?,
        ),
    };
    let mut tx = app.facility_tx(facility).await?;
    if let Some(id) = id {
        machine(&mut tx, facility, id).await?;
    }
    let row = MachineRow {
        id: id.unwrap_or_else(Uuid::now_v7),
        facility_id: facility,
        name,
        serial_number: serial,
        network,
        since: i.since,
        is_active: i.is_active,
        last_stamp: None,
        last_seen_at: None,
    };
    repo::save_machine(&mut tx, &row, p.user_id.0)
        .await
        .map_err(|e| taken(e, "hr.clock_serial_taken"))?;
    log(
        &mut tx,
        meta,
        p,
        facility,
        "hr.clock.machine",
        ("clock_machine", row.id),
        json!({ "name": row.name, "serial_number": row.serial_number, "network": row.network,
                "since": row.since.to_string(), "is_active": row.is_active }),
    )
    .await?;
    let row = machine(&mut tx, facility, row.id).await?;
    tx.commit().await?;
    Ok(machine_dto(row))
}

/// Reads a log file taken from a machine that cannot send by itself.
pub async fn import_log(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
    i: &ClockLogInput,
) -> AppResult<ClockLogRead> {
    p.require(FacilityId(facility), codes::CLOCK_MANAGE)?;
    let read = domain::read_log(&i.content);
    if read.lines.len() > MAX_LINES {
        return Err(AppError::invalid("content", "hr.clock_log_too_long"));
    }
    if read.lines.is_empty() {
        return Err(AppError::invalid("content", "hr.clock_log_unreadable"));
    }
    let mut tx = app.facility_tx(facility).await?;
    let m = machine(&mut tx, facility, id).await?;
    let (lines, unreadable) = (read.lines.len(), read.unreadable);
    let added = add_lines(&mut tx, &m, read).await?;
    log(
        &mut tx,
        meta,
        p,
        facility,
        "hr.clock.import",
        ("clock_machine", id),
        json!({ "lines": lines, "added": added, "unreadable": unreadable }),
    )
    .await?;
    tx.commit().await?;
    settle_all(app, facility).await?;
    Ok(ClockLogRead {
        lines,
        added,
        unreadable,
    })
}

async fn add_lines(tx: &mut Tx, m: &MachineRow, read: domain::Log) -> AppResult<u64> {
    let (pins, at): (Vec<_>, Vec<_>) = read.lines.into_iter().map(|l| (l.pin, l.at)).unzip();
    Ok(repo::add_machine_punches(tx, m, &pins, &at).await?)
}

// ----- what the machine itself calls ------------------------------------------------------

/// The machine behind a request, or None for one that is not known, not in
/// use, or calls from elsewhere.
pub async fn known_machine(
    app: &App,
    meta: &RequestMeta,
    serial: &str,
) -> AppResult<Option<MachineRow>> {
    let Some(serial) = domain::serial_number(serial) else {
        return Ok(None);
    };
    let mut tx = app.system_tx().await?;
    let found = repo::seen_machine(&mut tx, &serial, meta.ip.as_deref()).await?;
    tx.commit().await?;
    Ok(found)
}

/// The hours ahead of UTC a machine has to set its clock to.
pub async fn machine_offset(app: &App, m: &MachineRow) -> AppResult<i32> {
    let mut tx = app.facility_tx(m.facility_id).await?;
    Ok(repo::utc_offset(&mut tx, m.facility_id).await?)
}

/// Takes in an attendance log. Gives the number of lines, which the machine
/// wants to hear before it forgets them.
pub async fn receive_log(
    app: &App,
    m: &MachineRow,
    stamp: Option<&str>,
    text: &str,
) -> AppResult<usize> {
    let read = domain::read_log(text);
    let lines = read.lines.len() + read.unreadable;
    if read.unreadable > 0 {
        tracing::warn!(machine = %m.id, lines = read.unreadable, "unreadable attendance log lines");
    }
    let mut tx = app.facility_tx(m.facility_id).await?;
    add_lines(&mut tx, m, read).await?;
    if let Some(stamp) = stamp
        .filter(|s| (1..=40).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_alphanumeric()))
    {
        repo::set_stamp(&mut tx, m.id, stamp).await?;
    }
    tx.commit().await?;
    settle_some(app, m).await?;
    Ok(lines)
}

/// Settles a part of what a machine sent before.
pub async fn settle_some(app: &App, m: &MachineRow) -> AppResult<()> {
    let mut tx = app.facility_tx(m.facility_id).await?;
    settle(&mut tx, m.facility_id, None).await?;
    tx.commit().await?;
    Ok(())
}

// ----- the station -------------------------------------------------------------------------

/// A card scanned at a paired station.
pub async fn scan_card(app: &App, d: &DeviceSelf, code: &str) -> AppResult<CardScanned> {
    require_kind(d, DeviceKind::AttendanceStation)?;
    let code = code.trim().to_ascii_uppercase();
    let mut tx = app.facility_tx(d.facility_id).await?;
    let (employee, employee_name) = repo::card_holder(&mut tx, d.facility_id, &code)
        .await?
        .ok_or(AppError::NotFound("hr.clock_card_unknown"))?;
    let now = OffsetDateTime::now_utc();
    let last = repo::last_punch(&mut tx, d.facility_id, employee).await?;
    let same = last.is_some_and(|(at, _)| (now - at).abs() < SAME_SCAN);
    if !same {
        repo::add_card_punch(&mut tx, d.facility_id, d.id, employee, now).await?;
        settle(&mut tx, d.facility_id, Some(employee)).await?;
    }
    let scan = repo::last_punch(&mut tx, d.facility_id, employee).await?;
    let mut out = CardScanned {
        result: CardScanResult::Kept,
        employee_name,
        shift_code: None,
        clock_in_at: None,
        clock_out_at: None,
        late_minutes: 0,
    };
    if let Some((at, Some(day))) = scan
        && let Some(a) = hr::attendance(&mut tx, d.facility_id, day, day, Some(employee))
            .await?
            .pop()
    {
        out.result = if a.clock_in_at == at {
            CardScanResult::ClockedIn
        } else if a.clock_out_at == Some(at) {
            CardScanResult::ClockedOut
        } else if a.correction.is_none() {
            CardScanResult::Again
        } else {
            CardScanResult::Kept
        };
        out.shift_code = a.shift_code;
        out.clock_in_at = Some(a.clock_in_at);
        out.clock_out_at = a.clock_out_at;
        out.late_minutes = a.late_minutes;
    }
    tx.commit().await?;
    Ok(out)
}

// ----- the scans ------------------------------------------------------------------------------

pub async fn punches(
    app: &App,
    p: &Principal,
    facility: Uuid,
    q: &ClockPunchQuery,
) -> AppResult<Vec<ClockPunch>> {
    p.require(FacilityId(facility), codes::HR_READ)?;
    let mut tx = app.facility_tx(facility).await?;
    let period = lookup::period(&mut tx, facility, q.from, q.to, "stats.range_reversed").await?;
    let open = q.open.unwrap_or_default();
    let rows = repo::punches(&mut tx, facility, period, open).await?;
    Ok(rows
        .into_iter()
        .map(|r| ClockPunch {
            id: r.id,
            employee_name: r.employee_name,
            pin: r.pin,
            source: ClockSource::parse(&r.source).unwrap_or(ClockSource::Machine),
            place: r.place,
            punched_at: r.punched_at,
            day: r.day,
        })
        .collect())
}

pub async fn unknown_pins(app: &App, p: &Principal, facility: Uuid) -> AppResult<Vec<UnknownPin>> {
    p.require(FacilityId(facility), codes::CLOCK_MANAGE)?;
    let mut tx = app.facility_tx(facility).await?;
    let rows = repo::unknown_pins(&mut tx, facility).await?;
    Ok(rows
        .into_iter()
        .map(|r| UnknownPin {
            pin: r.pin,
            punches: r.punches,
            last_at: r.last_at,
        })
        .collect())
}
