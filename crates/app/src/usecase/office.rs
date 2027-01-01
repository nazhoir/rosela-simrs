// SPDX-License-Identifier: AGPL-3.0-or-later
//! The office: the archive of letters, and the car park.
//!
//! Confidential letters are for who runs the archive. Money of the car park
//! goes into the cash book once a day, by hand, since many facilities leave
//! the car park to someone else.

use super::cashier::number;
use super::consultation::scanned;
use super::{audit_for, lookup, validate};
use crate::dto::{
    Letter, LetterInput, LetterQuery, LetterRemoval, LetterScan, LetterWords, ParkingCard,
    ParkingCardInput, ParkingEntry, ParkingQuery, ParkingRate, ParkingRateInput, ParkingStay,
};
use crate::state::Tx;
use crate::{App, AppError, AppResult, RequestMeta};
use rosela_auth::authz::Principal;
use rosela_db::repo::office::{
    self as repo, CardRow, LetterFilter, LetterRow, NewStay, RateRow, StayFilter, StayRow,
};
use rosela_db::repo::{audit, core};
use rosela_domain::ids::FacilityId;
use rosela_domain::office::{
    LetterDirection, LetterSecrecy, LetterStatus, LetterUrgency, ParkingUnit, parking_fee,
    parking_units,
};
use rosela_domain::permission::codes;
use serde_json::{Value, json};
use time::OffsetDateTime;
use uuid::Uuid;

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

// ----- letters ---------------------------------------------------------------------------

fn letter_dto(r: LetterRow) -> Letter {
    Letter {
        id: r.id,
        direction: LetterDirection::parse(&r.direction).unwrap_or(LetterDirection::Incoming),
        number: r.number,
        letter_no: r.letter_no,
        letter_on: r.letter_on,
        handled_on: r.handled_on,
        sender: r.sender,
        recipient: r.recipient,
        subject: r.subject,
        classification: r.classification,
        secrecy: LetterSecrecy::parse(&r.secrecy).unwrap_or(LetterSecrecy::Confidential),
        urgency: LetterUrgency::parse(&r.urgency).unwrap_or(LetterUrgency::Normal),
        attachments: r.attachments,
        copies_to: r.copies_to,
        reply_by: r.reply_by,
        replied_on: r.replied_on,
        reply_id: r.reply_id,
        reply_number: r.reply_number,
        room: r.room,
        cabinet: r.cabinet,
        shelf: r.shelf,
        folder: r.folder,
        status: LetterStatus::parse(&r.status).unwrap_or(LetterStatus::New),
        note: r.note,
        media_type: r.media_type,
        created_by_name: r.created_by_name,
    }
}

/// May this user read letters, and confidential ones too?
fn letter_access(p: &Principal, facility: Uuid) -> AppResult<bool> {
    let f = FacilityId(facility);
    let manages = p.can(f, codes::LETTER_MANAGE);
    if !manages {
        p.require(f, codes::LETTER_READ)?;
    }
    Ok(manages)
}

pub async fn letters(
    app: &App,
    p: &Principal,
    facility: Uuid,
    q: &LetterQuery,
) -> AppResult<Vec<Letter>> {
    let confidential = letter_access(p, facility)?;
    let search = q.q.as_deref().map(str::trim).filter(|s| !s.is_empty());
    let unanswered = q.unanswered.unwrap_or_default();
    let mut tx = app.facility_tx(facility).await?;
    // Whoever looks for a word or for answers owed looks through all years.
    let period = if (search.is_some() || unanswered) && q.from.is_none() {
        None
    } else {
        Some(lookup::period(&mut tx, facility, q.from, q.to, "stats.range_reversed").await?)
    };
    let filter = LetterFilter {
        id: None,
        direction: q.direction.map(LetterDirection::as_str),
        search,
        period,
        unanswered,
        confidential,
    };
    let rows = repo::letters(&mut tx, facility, filter).await?;
    Ok(rows.into_iter().map(letter_dto).collect())
}

async fn one_letter(
    tx: &mut Tx,
    facility: Uuid,
    id: Uuid,
    confidential: bool,
) -> AppResult<LetterRow> {
    let filter = LetterFilter {
        id: Some(id),
        confidential,
        ..LetterFilter::default()
    };
    repo::letters(tx, facility, filter)
        .await?
        .pop()
        .ok_or(AppError::NotFound("office.letter_not_found"))
}

pub async fn letter_words(app: &App, p: &Principal, facility: Uuid) -> AppResult<LetterWords> {
    letter_access(p, facility)?;
    let mut tx = app.facility_tx(facility).await?;
    let mut out = LetterWords {
        classification: vec![],
        room: vec![],
        cabinet: vec![],
        shelf: vec![],
        folder: vec![],
    };
    for (field, word) in repo::words(&mut tx, facility).await? {
        match field.as_str() {
            "classification" => out.classification.push(word),
            "room" => out.room.push(word),
            "cabinet" => out.cabinet.push(word),
            "shelf" => out.shelf.push(word),
            _ => out.folder.push(word),
        }
    }
    Ok(out)
}

pub async fn add_letter(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    input: &LetterInput,
) -> AppResult<Letter> {
    put_letter(app, meta, p, facility, None, input).await
}

pub async fn save_letter(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
    input: &LetterInput,
) -> AppResult<Letter> {
    put_letter(app, meta, p, facility, Some(id), input).await
}

async fn put_letter(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Option<Uuid>,
    i: &LetterInput,
) -> AppResult<Letter> {
    p.require(FacilityId(facility), codes::LETTER_MANAGE)?;
    let short = |field, v: &Option<String>| validate::optional(field, v.as_deref(), 120);
    let mut row = LetterRow {
        id: id.unwrap_or_else(Uuid::now_v7),
        direction: i.direction.as_str().into(),
        number: String::new(),
        letter_no: validate::required("letter_no", &i.letter_no, 100)?,
        letter_on: i.letter_on,
        handled_on: i.handled_on,
        sender: validate::required("sender", &i.sender, 300)?,
        recipient: validate::required("recipient", &i.recipient, 300)?,
        subject: validate::required("subject", &i.subject, 500)?,
        classification: short("classification", &i.classification)?,
        secrecy: i.secrecy.as_str().into(),
        urgency: i.urgency.as_str().into(),
        attachments: validate::optional("attachments", i.attachments.as_deref(), 300)?,
        copies_to: validate::optional("copies_to", i.copies_to.as_deref(), 300)?,
        reply_by: i.reply_by,
        replied_on: i.replied_on,
        reply_id: i.reply_id,
        reply_number: None,
        room: short("room", &i.room)?,
        cabinet: short("cabinet", &i.cabinet)?,
        shelf: short("shelf", &i.shelf)?,
        folder: short("folder", &i.folder)?,
        status: i.status.as_str().into(),
        note: validate::optional("note", i.note.as_deref(), 1000)?,
        media_type: None,
        created_by_name: String::new(),
    };
    let mut tx = app.facility_tx(facility).await?;
    let today = core::facility_today(&mut tx, facility).await?.0;
    if i.handled_on > today {
        return Err(AppError::invalid("handled_on", "form.observed_in_future"));
    }
    if i.letter_on > i.handled_on {
        return Err(AppError::invalid(
            "letter_on",
            "office.letter_after_handled",
        ));
    }
    if i.replied_on.is_some_and(|d| d > today) {
        return Err(AppError::invalid("replied_on", "form.observed_in_future"));
    }
    if let Some(reply) = i.reply_id {
        let other = one_letter(&mut tx, facility, reply, true).await?;
        if other.id == row.id || other.direction == row.direction {
            return Err(AppError::invalid("reply_id", "office.reply_invalid"));
        }
        // An answer that is in the archive has a date of its own.
        row.replied_on = row.replied_on.or(Some(other.handled_on));
    }
    row.number = match id {
        Some(id) => {
            let before = one_letter(&mut tx, facility, id, true).await?;
            row.direction = before.direction;
            before.number
        }
        None => {
            let prefix = match i.direction {
                LetterDirection::Incoming => "SM",
                LetterDirection::Outgoing => "SK",
            };
            number(&mut tx, facility, prefix).await?
        }
    };
    repo::save_letter(&mut tx, facility, &row, p.user_id.0).await?;
    let details = json!({ "number": row.number, "status": row.status });
    let on = ("letter", row.id);
    log(
        &mut tx,
        meta,
        p,
        facility,
        "office.letter.save",
        on,
        details,
    )
    .await?;
    let out = letter_dto(one_letter(&mut tx, facility, row.id, true).await?);
    tx.commit().await?;
    Ok(out)
}

pub async fn remove_letter(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
    input: &LetterRemoval,
) -> AppResult<()> {
    p.require(FacilityId(facility), codes::LETTER_MANAGE)?;
    let reason = validate::required("reason", &input.reason, 300)?;
    let mut tx = app.facility_tx(facility).await?;
    if !repo::remove_letter(&mut tx, facility, id, &reason, p.user_id.0).await? {
        return Err(AppError::NotFound("office.letter_not_found"));
    }
    let details = json!({ "reason": reason });
    log(
        &mut tx,
        meta,
        p,
        facility,
        "office.letter.remove",
        ("letter", id),
        details,
    )
    .await?;
    tx.commit().await?;
    Ok(())
}

/// Keeps the scan of a letter, in place of one before.
pub async fn save_scan(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
    input: &LetterScan,
) -> AppResult<Letter> {
    p.require(FacilityId(facility), codes::LETTER_MANAGE)?;
    let s = scanned(&input.content)?;
    let mut tx = app.facility_tx(facility).await?;
    one_letter(&mut tx, facility, id, true).await?;
    repo::save_scan(&mut tx, facility, id, &s.content, s.media_type, &s.sha256).await?;
    let details = json!({ "sha256": s.sha256 });
    log(
        &mut tx,
        meta,
        p,
        facility,
        "office.letter.scan",
        ("letter", id),
        details,
    )
    .await?;
    let out = letter_dto(one_letter(&mut tx, facility, id, true).await?);
    tx.commit().await?;
    Ok(out)
}

/// The scan of a letter; opening one is written down.
pub async fn scan(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
) -> AppResult<(String, Vec<u8>)> {
    let confidential = letter_access(p, facility)?;
    let mut tx = app.facility_tx(facility).await?;
    one_letter(&mut tx, facility, id, confidential).await?;
    let found = repo::scan(&mut tx, facility, id)
        .await?
        .ok_or(AppError::NotFound("office.no_scan"))?;
    let on = ("letter", id);
    log(
        &mut tx,
        meta,
        p,
        facility,
        "office.letter.open",
        on,
        json!({}),
    )
    .await?;
    tx.commit().await?;
    Ok(found)
}

// ----- car park --------------------------------------------------------------------------

fn unit(v: &str) -> ParkingUnit {
    ParkingUnit::parse(v).unwrap_or(ParkingUnit::Day)
}

fn rate_dto(r: RateRow) -> ParkingRate {
    ParkingRate {
        id: r.id,
        name: r.name,
        unit: unit(&r.unit),
        price: r.price,
        is_active: r.is_active,
    }
}

pub async fn rates(app: &App, p: &Principal, facility: Uuid) -> AppResult<Vec<ParkingRate>> {
    p.require(FacilityId(facility), codes::PARKING_MANAGE)?;
    let mut tx = app.facility_tx(facility).await?;
    let rows = repo::rates(&mut tx, facility).await?;
    Ok(rows.into_iter().map(rate_dto).collect())
}

pub async fn add_rate(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    input: &ParkingRateInput,
) -> AppResult<ParkingRate> {
    put_rate(app, meta, p, facility, None, input).await
}

pub async fn save_rate(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
    input: &ParkingRateInput,
) -> AppResult<ParkingRate> {
    put_rate(app, meta, p, facility, Some(id), input).await
}

async fn put_rate(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Option<Uuid>,
    input: &ParkingRateInput,
) -> AppResult<ParkingRate> {
    p.require(FacilityId(facility), codes::PARKING_MANAGE)?;
    if input.price.is_sign_negative() || input.price.round_dp(2) != input.price {
        return Err(AppError::invalid("price", "billing.amount_invalid"));
    }
    let row = RateRow {
        id: id.unwrap_or_else(Uuid::now_v7),
        name: validate::required("name", &input.name, 80)?,
        unit: input.unit.as_str().into(),
        price: input.price,
        is_active: input.is_active,
    };
    let mut tx = app.facility_tx(facility).await?;
    if let Some(id) = id
        && !repo::rates(&mut tx, facility)
            .await?
            .iter()
            .any(|r| r.id == id)
    {
        return Err(AppError::NotFound("office.rate_not_found"));
    }
    if !repo::save_rate(&mut tx, facility, &row).await? {
        return Err(AppError::Conflict("office.rate_exists"));
    }
    let details = json!({ "name": row.name, "price": row.price.to_string() });
    let on = ("parking_rate", row.id);
    log(
        &mut tx,
        meta,
        p,
        facility,
        "office.parking_rate.save",
        on,
        details,
    )
    .await?;
    tx.commit().await?;
    Ok(rate_dto(row))
}

fn card_dto(r: CardRow) -> ParkingCard {
    ParkingCard {
        id: r.id,
        number: r.number,
        barcode: r.barcode,
        is_active: r.is_active,
        in_use: r.in_use,
    }
}

pub async fn cards(app: &App, p: &Principal, facility: Uuid) -> AppResult<Vec<ParkingCard>> {
    p.require(FacilityId(facility), codes::PARKING_MANAGE)?;
    let mut tx = app.facility_tx(facility).await?;
    let rows = repo::cards(&mut tx, facility).await?;
    Ok(rows.into_iter().map(card_dto).collect())
}

pub async fn add_card(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    input: &ParkingCardInput,
) -> AppResult<ParkingCard> {
    put_card(app, meta, p, facility, None, input).await
}

pub async fn save_card(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
    input: &ParkingCardInput,
) -> AppResult<ParkingCard> {
    put_card(app, meta, p, facility, Some(id), input).await
}

async fn put_card(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Option<Uuid>,
    input: &ParkingCardInput,
) -> AppResult<ParkingCard> {
    p.require(FacilityId(facility), codes::PARKING_MANAGE)?;
    let no = validate::required("number", &input.number, 20)?;
    let mut tx = app.facility_tx(facility).await?;
    let before = match id {
        Some(id) => Some(
            repo::cards(&mut tx, facility)
                .await?
                .into_iter()
                .find(|c| c.id == id)
                .ok_or(AppError::NotFound("office.card_not_found"))?,
        ),
        None => None,
    };
    let row = CardRow {
        id: id.unwrap_or_else(Uuid::now_v7),
        barcode: validate::optional("barcode", input.barcode.as_deref(), 60)?
            .unwrap_or_else(|| no.clone()),
        number: no,
        is_active: input.is_active,
        in_use: before.is_some_and(|b| b.in_use),
    };
    if !repo::save_card(&mut tx, facility, &row).await? {
        return Err(AppError::Conflict("office.card_exists"));
    }
    let details = json!({ "number": row.number });
    let on = ("parking_card", row.id);
    log(
        &mut tx,
        meta,
        p,
        facility,
        "office.parking_card.save",
        on,
        details,
    )
    .await?;
    tx.commit().await?;
    Ok(card_dto(row))
}

/// A stay as it is, or as it would be when the vehicle left now.
fn stay_dto(r: StayRow, now: OffsetDateTime) -> ParkingStay {
    let per = unit(&r.unit);
    let stay = r.left_at.unwrap_or(now) - r.entered_at;
    ParkingStay {
        id: r.id,
        number: r.number,
        card_number: r.card_number,
        plate: r.plate,
        rate: r.rate,
        unit: per,
        price: r.price,
        entered_at: r.entered_at,
        entered_by_name: r.entered_by_name,
        left_at: r.left_at,
        left_by_name: r.left_by_name,
        units: r.units.map_or_else(|| parking_units(stay, per), i64::from),
        amount: r.amount.unwrap_or_else(|| parking_fee(stay, per, r.price)),
        note: r.note,
    }
}

pub async fn stays(
    app: &App,
    p: &Principal,
    facility: Uuid,
    q: &ParkingQuery,
) -> AppResult<Vec<ParkingStay>> {
    p.require(FacilityId(facility), codes::PARKING_MANAGE)?;
    let inside = q.inside.unwrap_or_default();
    let mut tx = app.facility_tx(facility).await?;
    let period = if inside {
        None
    } else {
        Some(lookup::period(&mut tx, facility, q.from, q.to, "stats.range_reversed").await?)
    };
    let filter = StayFilter {
        id: None,
        code: q.code.as_deref().map(str::trim).filter(|s| !s.is_empty()),
        inside,
        period,
    };
    let now = OffsetDateTime::now_utc();
    let rows = repo::stays(&mut tx, facility, filter).await?;
    Ok(rows.into_iter().map(|r| stay_dto(r, now)).collect())
}

async fn one_stay(tx: &mut Tx, facility: Uuid, id: Uuid) -> AppResult<StayRow> {
    let filter = StayFilter {
        id: Some(id),
        ..StayFilter::default()
    };
    repo::stays(tx, facility, filter)
        .await?
        .pop()
        .ok_or(AppError::NotFound("office.stay_not_found"))
}

pub async fn enter(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    input: &ParkingEntry,
) -> AppResult<ParkingStay> {
    p.require(FacilityId(facility), codes::PARKING_MANAGE)?;
    let plate: String = validate::required("plate", &input.plate, 20)?
        .split_whitespace()
        .collect::<String>()
        .to_uppercase();
    let note = validate::optional("note", input.note.as_deref(), 200)?;
    let mut tx = app.facility_tx(facility).await?;
    let rate = repo::rates(&mut tx, facility)
        .await?
        .into_iter()
        .find(|r| r.id == input.rate_id && r.is_active)
        .ok_or(AppError::invalid("rate_id", "office.rate_not_found"))?;
    let card = validate::optional("card", input.card.as_deref(), 60)?;
    let card_id = match card {
        None => None,
        Some(code) => {
            let same = |v: &str| v.eq_ignore_ascii_case(&code);
            let found = repo::cards(&mut tx, facility)
                .await?
                .into_iter()
                .find(|c| c.is_active && (same(&c.number) || same(&c.barcode)))
                .ok_or(AppError::invalid("card", "office.card_not_found"))?;
            Some(found.id)
        }
    };
    let no = number(&mut tx, facility, "PK").await?;
    let stay = NewStay {
        id: Uuid::now_v7(),
        number: &no,
        card_id,
        plate: &plate,
        rate_id: rate.id,
        unit: &rate.unit,
        price: rate.price,
        note: note.as_deref(),
    };
    if !repo::enter(&mut tx, facility, &stay, p.user_id.0).await? {
        return Err(AppError::Conflict("office.already_inside"));
    }
    let details = json!({ "number": no });
    let on = ("parking_stay", stay.id);
    log(
        &mut tx,
        meta,
        p,
        facility,
        "office.parking.enter",
        on,
        details,
    )
    .await?;
    let out = one_stay(&mut tx, facility, stay.id).await?;
    tx.commit().await?;
    Ok(stay_dto(out, OffsetDateTime::now_utc()))
}

pub async fn leave(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
) -> AppResult<ParkingStay> {
    p.require(FacilityId(facility), codes::PARKING_MANAGE)?;
    let mut tx = app.facility_tx(facility).await?;
    let s = one_stay(&mut tx, facility, id).await?;
    let now = OffsetDateTime::now_utc();
    let (stay, per) = (now - s.entered_at, unit(&s.unit));
    let units = i32::try_from(parking_units(stay, per)).unwrap_or(i32::MAX);
    let amount = parking_fee(stay, per, s.price);
    if !repo::leave(&mut tx, facility, id, now, units, amount, p.user_id.0).await? {
        return Err(AppError::Conflict("office.left_already"));
    }
    let details = json!({ "number": s.number, "amount": amount.to_string() });
    let on = ("parking_stay", id);
    log(
        &mut tx,
        meta,
        p,
        facility,
        "office.parking.leave",
        on,
        details,
    )
    .await?;
    let out = one_stay(&mut tx, facility, id).await?;
    tx.commit().await?;
    Ok(stay_dto(out, now))
}
