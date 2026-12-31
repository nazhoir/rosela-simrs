// SPDX-License-Identifier: AGPL-3.0-or-later
//! Announcements for patients, and what patients write to the facility.
//!
//! A patient starts a conversation in the portal: a question, a complaint
//! or a suggestion. Whoever has the right answers it; the patient sees the
//! name of who did. Messages are kept as they were written.

use super::portal::PortalSession;
use super::{audit, audit_for, validate};
use crate::dto::{
    Announcement, AnnouncementInput, Conversation, ConversationQuery, MessageInput,
    NewConversation, PortalAnnouncement, PortalMessage,
};
use crate::state::Tx;
use crate::{App, AppError, AppResult, RequestMeta};
use rosela_auth::authz::Principal;
use rosela_db::repo::portal_message::{
    self as repo, AnnouncementRow, ConversationFilter, ConversationRow, MessageRow, NewAnnouncement,
};
use rosela_db::repo::{core, emr, portal};
use rosela_domain::ids::FacilityId;
use rosela_domain::permission::codes;
use rosela_domain::portal::ConversationKind;
use std::collections::HashMap;
use uuid::Uuid;

/// Messages one patient can send in an hour.
const MESSAGES_PER_HOUR: u64 = 20;

// ----- announcements ------------------------------------------------------------------

fn announcement_dto(a: AnnouncementRow) -> Announcement {
    Announcement {
        id: a.id,
        title: a.title,
        body: a.body,
        starts_on: a.starts_on,
        ends_on: a.ends_on,
        updated_by_name: a.updated_by_name,
    }
}

pub async fn announcements(
    app: &App,
    p: &Principal,
    facility: Uuid,
) -> AppResult<Vec<Announcement>> {
    p.require(FacilityId(facility), codes::ANNOUNCEMENT_MANAGE)?;
    let mut tx = app.facility_tx(facility).await?;
    let rows = repo::announcements(&mut tx, facility, None).await?;
    Ok(rows.into_iter().map(announcement_dto).collect())
}

/// Writes an announcement, or changes the one with this id.
async fn save(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    existing: Option<Uuid>,
    input: &AnnouncementInput,
) -> AppResult<Announcement> {
    p.require(FacilityId(facility), codes::ANNOUNCEMENT_MANAGE)?;
    let title = validate::required("title", &input.title, 150)?;
    let body = validate::required("body", &input.body, 5000)?;
    if input.ends_on.is_some_and(|d| d < input.starts_on) {
        return Err(AppError::invalid("ends_on", "stats.range_reversed"));
    }
    let a = NewAnnouncement {
        title: &title,
        body: &body,
        starts_on: input.starts_on,
        ends_on: input.ends_on,
    };
    let mut tx = app.facility_tx(facility).await?;
    let (id, action) = match existing {
        Some(id) => {
            if !repo::update_announcement(&mut tx, facility, id, &a, p.user_id.0).await? {
                return Err(AppError::NotFound("portal.announcement_not_found"));
            }
            (id, "portal.announcement.update")
        }
        None => {
            let id = Uuid::now_v7();
            repo::insert_announcement(&mut tx, facility, id, &a, p.user_id.0).await?;
            (id, "portal.announcement.create")
        }
    };
    let r = audit_for(meta, p, facility, action, "announcement", id);
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    let saved = repo::announcements(&mut tx, facility, None)
        .await?
        .into_iter()
        .find(|x| x.id == id)
        .ok_or(AppError::NotFound("portal.announcement_not_found"))?;
    tx.commit().await?;
    Ok(announcement_dto(saved))
}

pub async fn announce(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    input: &AnnouncementInput,
) -> AppResult<Announcement> {
    save(app, meta, p, facility, None, input).await
}

pub async fn update_announcement(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
    input: &AnnouncementInput,
) -> AppResult<Announcement> {
    save(app, meta, p, facility, Some(id), input).await
}

pub async fn remove_announcement(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
) -> AppResult<()> {
    p.require(FacilityId(facility), codes::ANNOUNCEMENT_MANAGE)?;
    let mut tx = app.facility_tx(facility).await?;
    if !repo::remove_announcement(&mut tx, facility, id, p.user_id.0).await? {
        return Err(AppError::NotFound("portal.announcement_not_found"));
    }
    let r = audit_for(
        meta,
        p,
        facility,
        "portal.announcement.remove",
        "announcement",
        id,
    );
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    tx.commit().await?;
    Ok(())
}

/// What shows in the portal today.
pub async fn current(app: &App, s: &PortalSession) -> AppResult<Vec<PortalAnnouncement>> {
    let mut tx = app.facility_tx(s.facility_id).await?;
    let (today, _) = core::facility_today(&mut tx, s.facility_id).await?;
    Ok(repo::announcements(&mut tx, s.facility_id, Some(today))
        .await?
        .into_iter()
        .map(|a| PortalAnnouncement {
            id: a.id,
            title: a.title,
            body: a.body,
            starts_on: a.starts_on,
        })
        .collect())
}

// ----- conversations --------------------------------------------------------------------

fn conversation_dto(k: ConversationRow, messages: Vec<MessageRow>) -> Conversation {
    Conversation {
        id: k.id,
        patient_id: k.patient_id,
        mrn: k.mrn,
        patient_name: k.patient_name,
        kind: ConversationKind::parse(&k.kind).unwrap_or(ConversationKind::Question),
        subject: k.subject,
        created_at: k.created_at,
        last_at: k.last_at,
        waiting: k.waiting,
        closed: k.closed_at.is_some(),
        unread: k.unread,
        messages: messages
            .into_iter()
            .map(|m| PortalMessage {
                id: m.id,
                from_patient: m.from_patient,
                author_name: m.author_name,
                body: m.body,
                sent_at: m.sent_at,
                read_at: m.read_at,
            })
            .collect(),
    }
}

async fn load(tx: &mut Tx, facility: Uuid, id: Uuid) -> AppResult<Conversation> {
    let filter = ConversationFilter {
        id: Some(id),
        ..ConversationFilter::default()
    };
    let k = repo::conversations(tx, facility, &filter)
        .await?
        .pop()
        .ok_or(AppError::NotFound("portal.conversation_not_found"))?;
    let messages = repo::messages(tx, facility, &[id]).await?;
    Ok(conversation_dto(k, messages))
}

pub async fn conversations(
    app: &App,
    p: &Principal,
    facility: Uuid,
    q: &ConversationQuery,
) -> AppResult<Vec<Conversation>> {
    p.require(FacilityId(facility), codes::PORTAL_ANSWER)?;
    let mut tx = app.facility_tx(facility).await?;
    let filter = ConversationFilter {
        open_only: !q.all,
        ..ConversationFilter::default()
    };
    Ok(repo::conversations(&mut tx, facility, &filter)
        .await?
        .into_iter()
        .map(|k| conversation_dto(k, Vec::new()))
        .collect())
}

/// Opens a conversation, which marks what the patient wrote as read.
pub async fn conversation(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
) -> AppResult<Conversation> {
    p.require(FacilityId(facility), codes::PORTAL_ANSWER)?;
    let mut tx = app.facility_tx(facility).await?;
    repo::mark_read(&mut tx, facility, &[id], false).await?;
    let out = load(&mut tx, facility, id).await?;
    let r = audit_for(
        meta,
        p,
        facility,
        "portal.conversation.read",
        "conversation",
        id,
    );
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    tx.commit().await?;
    Ok(out)
}

pub async fn answer(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
    input: &MessageInput,
) -> AppResult<Conversation> {
    p.require(FacilityId(facility), codes::PORTAL_ANSWER)?;
    let body = validate::required("body", &input.body, 4000)?;
    let mut tx = app.facility_tx(facility).await?;
    open(&mut tx, facility, id, None).await?;
    let (name, _) = emr::author_of(&mut tx, facility, p.user_id.0).await?;
    repo::insert_message(&mut tx, facility, id, Some(p.user_id.0), &name, &body).await?;
    repo::mark_read(&mut tx, facility, &[id], false).await?;
    let r = audit_for(
        meta,
        p,
        facility,
        "portal.conversation.answer",
        "conversation",
        id,
    );
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    let out = load(&mut tx, facility, id).await?;
    tx.commit().await?;
    Ok(out)
}

pub async fn close(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
) -> AppResult<Conversation> {
    p.require(FacilityId(facility), codes::PORTAL_ANSWER)?;
    let mut tx = app.facility_tx(facility).await?;
    open(&mut tx, facility, id, None).await?;
    repo::close_conversation(&mut tx, facility, id, p.user_id.0).await?;
    let r = audit_for(
        meta,
        p,
        facility,
        "portal.conversation.close",
        "conversation",
        id,
    );
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    let out = load(&mut tx, facility, id).await?;
    tx.commit().await?;
    Ok(out)
}

/// Locks a conversation that is still open; with `of`, one of that patient.
async fn open(tx: &mut Tx, facility: Uuid, id: Uuid, of: Option<Uuid>) -> AppResult<()> {
    let (_, closed) = repo::lock_open(tx, facility, id)
        .await?
        .filter(|(patient, _)| of.is_none_or(|x| x == *patient))
        .ok_or(AppError::NotFound("portal.conversation_not_found"))?;
    if closed {
        return Err(AppError::Conflict("portal.conversation_closed"));
    }
    Ok(())
}

// ----- the patient's side ------------------------------------------------------------------

/// The patient's own conversations with every message; opening them marks
/// the answers as read.
pub async fn mine(app: &App, s: &PortalSession) -> AppResult<Vec<Conversation>> {
    let mut tx = app.facility_tx(s.facility_id).await?;
    let filter = ConversationFilter {
        patient_id: Some(s.patient_id),
        for_patient: true,
        ..ConversationFilter::default()
    };
    let rows = repo::conversations(&mut tx, s.facility_id, &filter).await?;
    let ids: Vec<Uuid> = rows.iter().map(|k| k.id).collect();
    let mut messages: HashMap<Uuid, Vec<MessageRow>> = HashMap::new();
    for m in repo::messages(&mut tx, s.facility_id, &ids).await? {
        messages.entry(m.conversation_id).or_default().push(m);
    }
    repo::mark_read(&mut tx, s.facility_id, &ids, true).await?;
    tx.commit().await?;
    Ok(rows
        .into_iter()
        .map(|k| {
            let own = messages.remove(&k.id).unwrap_or_default();
            conversation_dto(k, own)
        })
        .collect())
}

async fn within_limit(app: &App, s: &PortalSession) -> AppResult<()> {
    let key = format!("portal:message:{}", s.patient_id);
    if app.limiter.hit(&key, MESSAGES_PER_HOUR, 3600).await? {
        return Ok(());
    }
    Err(AppError::RateLimited)
}

async fn say(
    tx: &mut Tx,
    meta: &RequestMeta,
    s: &PortalSession,
    id: Uuid,
    body: &str,
) -> AppResult<()> {
    let me = portal::profile(tx, s.facility_id, s.patient_id)
        .await?
        .ok_or(AppError::NotFound("patient.not_found"))?;
    repo::insert_message(tx, s.facility_id, id, None, &me.full_name, body).await?;
    let mut r = audit(
        meta,
        None,
        Some(s.facility_id),
        "portal.conversation.write",
        "conversation",
    );
    r.resource_id = Some(id.to_string());
    r.details = serde_json::json!({ "patient_id": s.patient_id });
    rosela_db::repo::audit::append(tx, &r).await?;
    Ok(())
}

pub async fn start(
    app: &App,
    meta: &RequestMeta,
    s: &PortalSession,
    input: &NewConversation,
) -> AppResult<()> {
    let subject = validate::required("subject", &input.subject, 150)?;
    let body = validate::required("body", &input.body, 4000)?;
    within_limit(app, s).await?;
    let mut tx = app.facility_tx(s.facility_id).await?;
    let id = Uuid::now_v7();
    repo::insert_conversation(
        &mut tx,
        s.facility_id,
        id,
        s.patient_id,
        input.kind.as_str(),
        &subject,
    )
    .await?;
    say(&mut tx, meta, s, id, &body).await?;
    tx.commit().await?;
    Ok(())
}

pub async fn write(
    app: &App,
    meta: &RequestMeta,
    s: &PortalSession,
    id: Uuid,
    input: &MessageInput,
) -> AppResult<()> {
    let body = validate::required("body", &input.body, 4000)?;
    within_limit(app, s).await?;
    let mut tx = app.facility_tx(s.facility_id).await?;
    open(&mut tx, s.facility_id, id, Some(s.patient_id)).await?;
    say(&mut tx, meta, s, id, &body).await?;
    tx.commit().await?;
    Ok(())
}
