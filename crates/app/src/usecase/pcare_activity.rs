// SPDX-License-Identifier: AGPL-3.0-or-later
//! Group activities of the chronic disease programme (Prolanis): exercise
//! and education, with who came. Each is made at PCare first.

use super::bpjs::{text, upstream};
use super::pcare::created;
use super::{audit_for, bpjs_service, lookup, validate};
use crate::dto::{
    PcareActivity, PcareActivityInput, PcareParticipant, PcareParticipantInput, PeriodQuery,
};
use crate::state::Tx;
use crate::{App, AppError, AppResult, RequestMeta};
use rosela_auth::authz::Principal;
use rosela_db::repo::pcare::{self as repo, ActivityRow, ParticipantRow};
use rosela_domain::bpjs::{BpjsService, check_card};
use rosela_domain::ids::FacilityId;
use rosela_domain::pcare::{ActivityKind, ClubKind, pcare_day};
use rosela_domain::permission::codes;
use rust_decimal::Decimal;
use rust_decimal::prelude::ToPrimitive;
use serde_json::json;
use uuid::Uuid;

async fn with_participants(
    tx: &mut Tx,
    facility: Uuid,
    rows: Vec<ActivityRow>,
) -> AppResult<Vec<PcareActivity>> {
    let ids: Vec<Uuid> = rows.iter().map(|r| r.id).collect();
    let everyone = repo::participants(tx, facility, &ids).await?;
    Ok(rows
        .into_iter()
        .filter_map(|r| {
            Some(PcareActivity {
                participants: everyone
                    .iter()
                    .filter(|x| x.activity_id == r.id)
                    .map(|x| PcareParticipant {
                        card_number: x.card_number.clone(),
                        full_name: x.full_name.clone(),
                    })
                    .collect(),
                id: r.id,
                number: r.number,
                club_name: r.club_name,
                club_kind: ClubKind::parse(&r.club_kind)?,
                kind: ActivityKind::parse(&r.kind)?,
                held_on: r.held_on,
                topic: r.topic,
                speaker: r.speaker,
                location: r.location,
                note: r.note,
                cost: r.cost,
            })
        })
        .collect())
}

pub async fn list(
    app: &App,
    p: &Principal,
    facility: Uuid,
    query: &PeriodQuery,
) -> AppResult<Vec<PcareActivity>> {
    p.require(FacilityId(facility), codes::PCARE_MANAGE)?;
    let mut tx = app.facility_tx(facility).await?;
    let (from, to) = lookup::period(
        &mut tx,
        facility,
        query.from,
        query.to,
        "stats.range_reversed",
    )
    .await?;
    let rows = repo::activities(&mut tx, facility, from, to, None).await?;
    with_participants(&mut tx, facility, rows).await
}

async fn get(tx: &mut Tx, facility: Uuid, id: Uuid) -> AppResult<ActivityRow> {
    // The period is not looked at with an id.
    let any = time::OffsetDateTime::UNIX_EPOCH.date();
    repo::activities(tx, facility, any, any, Some(id))
        .await?
        .pop()
        .ok_or(AppError::NotFound("bpjs.activity_not_found"))
}

async fn one(tx: &mut Tx, facility: Uuid, id: Uuid) -> AppResult<PcareActivity> {
    let row = get(tx, facility, id).await?;
    with_participants(tx, facility, vec![row])
        .await?
        .pop()
        .ok_or(AppError::NotFound("bpjs.activity_not_found"))
}

pub async fn create(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    input: &PcareActivityInput,
) -> AppResult<PcareActivity> {
    p.require(FacilityId(facility), codes::PCARE_MANAGE)?;
    let cost = input.cost.unwrap_or_default();
    if cost < Decimal::ZERO || cost.scale() > 2 {
        return Err(AppError::invalid("cost", "billing.amount_invalid"));
    }
    let mut row = ActivityRow {
        id: Uuid::now_v7(),
        number: String::new(),
        club_code: validate::required("club_code", &input.club_code, 20)?,
        club_name: validate::required("club_name", &input.club_name, 200)?,
        club_kind: input.club_kind.as_str().into(),
        kind: input.kind.as_str().into(),
        held_on: input.held_on,
        topic: validate::required("topic", &input.topic, 300)?,
        speaker: validate::required("speaker", &input.speaker, 200)?,
        location: validate::required("location", &input.location, 200)?,
        note: validate::optional("note", input.note.as_deref(), 500)?,
        cost,
    };
    let (client, _) = bpjs_service::connect(app, facility, BpjsService::Pcare).await?;
    let body = json!({
        "eduId": null,
        "clubId": row.club_code,
        "tglPelayanan": pcare_day(row.held_on),
        "kdKegiatan": input.kind.pcare_code(),
        "kdKelompok": input.club_kind.pcare_code(),
        "materi": row.topic,
        "pembicara": row.speaker,
        "lokasi": row.location,
        "keterangan": row.note,
        "biaya": cost.to_f64(),
    });
    let answer = client
        .post("kelompok/kegiatan", &body)
        .await
        .map_err(upstream)?;
    row.number = created(&answer, "eduId").ok_or(AppError::Conflict("bpjs.answer_invalid"))?;
    let mut tx = app.facility_tx(facility).await?;
    repo::insert_activity(&mut tx, facility, &row, p.user_id.0).await?;
    let r = audit_for(
        meta,
        p,
        facility,
        "bpjs.activity.create",
        "activity",
        row.id,
    );
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    let saved = one(&mut tx, facility, row.id).await?;
    tx.commit().await?;
    Ok(saved)
}

pub async fn delete(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
) -> AppResult<()> {
    p.require(FacilityId(facility), codes::PCARE_MANAGE)?;
    let row = {
        let mut tx = app.facility_tx(facility).await?;
        get(&mut tx, facility, id).await?
    };
    let (client, _) = bpjs_service::connect(app, facility, BpjsService::Pcare).await?;
    client
        .remove(&format!("kelompok/kegiatan/{}", row.number))
        .await
        .map_err(upstream)?;
    let mut tx = app.facility_tx(facility).await?;
    repo::delete_activity(&mut tx, facility, id).await?;
    let mut r = audit_for(meta, p, facility, "bpjs.activity.delete", "activity", id);
    r.details = json!({ "number": row.number, "held_on": row.held_on.to_string() });
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    tx.commit().await?;
    Ok(())
}

/// Adds a participant by card number; PCare says who it is.
pub async fn add_participant(
    app: &App,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
    input: &PcareParticipantInput,
) -> AppResult<PcareActivity> {
    p.require(FacilityId(facility), codes::PCARE_MANAGE)?;
    let card = check_card(&input.card_number)?;
    let row = {
        let mut tx = app.facility_tx(facility).await?;
        get(&mut tx, facility, id).await?
    };
    let (client, _) = bpjs_service::connect(app, facility, BpjsService::Pcare).await?;
    let person = client
        .get(&format!("peserta/{card}"))
        .await
        .map_err(upstream)?;
    let full_name = text(&person["nama"]).ok_or(AppError::Conflict("bpjs.answer_invalid"))?;
    client
        .post(
            "kelompok/peserta",
            &json!({ "eduId": row.number, "noKartu": card }),
        )
        .await
        .map_err(upstream)?;
    let mut tx = app.facility_tx(facility).await?;
    let who = ParticipantRow {
        activity_id: id,
        card_number: card,
        full_name,
    };
    repo::insert_participant(&mut tx, facility, &who).await?;
    let saved = one(&mut tx, facility, id).await?;
    tx.commit().await?;
    Ok(saved)
}

pub async fn remove_participant(
    app: &App,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
    card: &str,
) -> AppResult<PcareActivity> {
    p.require(FacilityId(facility), codes::PCARE_MANAGE)?;
    let card = check_card(card)?;
    let row = {
        let mut tx = app.facility_tx(facility).await?;
        get(&mut tx, facility, id).await?
    };
    let (client, _) = bpjs_service::connect(app, facility, BpjsService::Pcare).await?;
    client
        .remove(&format!("kelompok/peserta/{}/{card}", row.number))
        .await
        .map_err(upstream)?;
    let mut tx = app.facility_tx(facility).await?;
    repo::delete_participant(&mut tx, facility, id, &card).await?;
    let saved = one(&mut tx, facility, id).await?;
    tx.commit().await?;
    Ok(saved)
}
