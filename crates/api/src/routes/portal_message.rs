// SPDX-License-Identifier: AGPL-3.0-or-later
//! Announcements and conversations of the patient portal, for the staff and for the patient.

use crate::error::{ApiResult, ErrorBody};
use crate::extract::{Auth, Meta, PortalAuth};
use axum::extract::{Path, Query, State};
use axum::routing::{get, post, put};
use axum::{Json, Router};
use http::StatusCode;
use rosela_app::App;
use rosela_app::dto::{
    Announcement, AnnouncementInput, Conversation, ConversationQuery, List, MessageInput,
    NewConversation, PortalAnnouncement,
};
use rosela_app::usecase::portal_message as uc;
use uuid::Uuid;

pub fn routes() -> Router<App> {
    Router::new()
        .route("/portal/announcements", get(current))
        .route("/portal/conversations", get(mine).post(start))
        .route(
            "/portal/conversations/{conversation_id}/messages",
            post(write),
        )
        .route(
            "/facilities/{facility_id}/portal/announcements",
            get(announcements).post(announce),
        )
        .route(
            "/facilities/{facility_id}/portal/announcements/{announcement_id}",
            put(update_announcement),
        )
        .route(
            "/facilities/{facility_id}/portal/announcements/{announcement_id}/remove",
            post(remove_announcement),
        )
        .route(
            "/facilities/{facility_id}/portal/conversations",
            get(conversations),
        )
        .route(
            "/facilities/{facility_id}/portal/conversations/{conversation_id}",
            get(conversation),
        )
        .route(
            "/facilities/{facility_id}/portal/conversations/{conversation_id}/messages",
            post(answer),
        )
        .route(
            "/facilities/{facility_id}/portal/conversations/{conversation_id}/close",
            post(close),
        )
}

/// Announcements for patients
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/portal/announcements", operation_id = "listAnnouncements", tag = "portal",
    params(("facility_id" = Uuid, Path)),
    responses((status = 200, body = List<Announcement>), (status = 403, body = ErrorBody)))]
pub async fn announcements(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
) -> ApiResult<Json<List<Announcement>>> {
    Ok(Json(List {
        items: uc::announcements(&app, &a.principal, facility_id).await?,
    }))
}

/// Writes an announcement
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/portal/announcements", operation_id = "createAnnouncement", tag = "portal",
    params(("facility_id" = Uuid, Path)), request_body = AnnouncementInput,
    responses((status = 201, body = Announcement), (status = 403, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn announce(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Json(req): Json<AnnouncementInput>,
) -> ApiResult<(StatusCode, Json<Announcement>)> {
    Ok((
        StatusCode::CREATED,
        Json(uc::announce(&app, &meta, &a.principal, facility_id, &req).await?),
    ))
}

/// Changes an announcement
#[utoipa::path(put, path = "/api/v1/facilities/{facility_id}/portal/announcements/{announcement_id}", operation_id = "updateAnnouncement", tag = "portal",
    params(("facility_id" = Uuid, Path), ("announcement_id" = Uuid, Path)), request_body = AnnouncementInput,
    responses((status = 200, body = Announcement), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn update_announcement(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, announcement_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<AnnouncementInput>,
) -> ApiResult<Json<Announcement>> {
    Ok(Json(
        uc::update_announcement(
            &app,
            &meta,
            &a.principal,
            facility_id,
            announcement_id,
            &req,
        )
        .await?,
    ))
}

/// Takes an announcement away
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/portal/announcements/{announcement_id}/remove", operation_id = "removeAnnouncement", tag = "portal",
    params(("facility_id" = Uuid, Path), ("announcement_id" = Uuid, Path)),
    responses((status = 204), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn remove_announcement(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, announcement_id)): Path<(Uuid, Uuid)>,
) -> ApiResult<StatusCode> {
    uc::remove_announcement(&app, &meta, &a.principal, facility_id, announcement_id).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Conversations with patients, those that wait first
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/portal/conversations", operation_id = "listConversations", tag = "portal",
    params(("facility_id" = Uuid, Path), ConversationQuery),
    responses((status = 200, body = List<Conversation>), (status = 403, body = ErrorBody)))]
pub async fn conversations(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Query(q): Query<ConversationQuery>,
) -> ApiResult<Json<List<Conversation>>> {
    Ok(Json(List {
        items: uc::conversations(&app, &a.principal, facility_id, &q).await?,
    }))
}

/// A conversation; opening it marks it as read
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/portal/conversations/{conversation_id}", operation_id = "getConversation", tag = "portal",
    params(("facility_id" = Uuid, Path), ("conversation_id" = Uuid, Path)),
    responses((status = 200, body = Conversation), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody)))]
pub async fn conversation(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, conversation_id)): Path<(Uuid, Uuid)>,
) -> ApiResult<Json<Conversation>> {
    Ok(Json(
        uc::conversation(&app, &meta, &a.principal, facility_id, conversation_id).await?,
    ))
}

/// Answers a patient
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/portal/conversations/{conversation_id}/messages", operation_id = "answerConversation", tag = "portal",
    params(("facility_id" = Uuid, Path), ("conversation_id" = Uuid, Path)), request_body = MessageInput,
    responses((status = 201, body = Conversation), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn answer(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, conversation_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<MessageInput>,
) -> ApiResult<(StatusCode, Json<Conversation>)> {
    Ok((
        StatusCode::CREATED,
        Json(
            uc::answer(
                &app,
                &meta,
                &a.principal,
                facility_id,
                conversation_id,
                &req,
            )
            .await?,
        ),
    ))
}

/// Closes a conversation
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/portal/conversations/{conversation_id}/close", operation_id = "closeConversation", tag = "portal",
    params(("facility_id" = Uuid, Path), ("conversation_id" = Uuid, Path)),
    responses((status = 200, body = Conversation), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn close(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, conversation_id)): Path<(Uuid, Uuid)>,
) -> ApiResult<Json<Conversation>> {
    Ok(Json(
        uc::close(&app, &meta, &a.principal, facility_id, conversation_id).await?,
    ))
}

/// Announcements that show today
#[utoipa::path(get, path = "/api/v1/portal/announcements", operation_id = "portalAnnouncements", tag = "portal",
    responses((status = 200, body = List<PortalAnnouncement>), (status = 401, body = ErrorBody)))]
pub async fn current(
    State(app): State<App>,
    a: PortalAuth,
) -> ApiResult<Json<List<PortalAnnouncement>>> {
    Ok(Json(List {
        items: uc::current(&app, &a.session).await?,
    }))
}

/// The patient's own conversations; opening them marks the answers as read
#[utoipa::path(get, path = "/api/v1/portal/conversations", operation_id = "portalConversations", tag = "portal",
    responses((status = 200, body = List<Conversation>), (status = 401, body = ErrorBody)))]
pub async fn mine(State(app): State<App>, a: PortalAuth) -> ApiResult<Json<List<Conversation>>> {
    Ok(Json(List {
        items: uc::mine(&app, &a.session).await?,
    }))
}

/// Starts a conversation with the facility
#[utoipa::path(post, path = "/api/v1/portal/conversations", operation_id = "portalStartConversation", tag = "portal",
    request_body = NewConversation,
    responses((status = 204), (status = 401, body = ErrorBody), (status = 403, body = ErrorBody), (status = 422, body = ErrorBody), (status = 429, body = ErrorBody)))]
pub async fn start(
    State(app): State<App>,
    Meta(meta): Meta,
    a: PortalAuth,
    Json(req): Json<NewConversation>,
) -> ApiResult<StatusCode> {
    uc::start(&app, &meta, &a.session, &req).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Adds a message to one of the patient's own conversations
#[utoipa::path(post, path = "/api/v1/portal/conversations/{conversation_id}/messages", operation_id = "portalWriteMessage", tag = "portal",
    params(("conversation_id" = Uuid, Path)), request_body = MessageInput,
    responses((status = 204), (status = 401, body = ErrorBody), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody), (status = 429, body = ErrorBody)))]
pub async fn write(
    State(app): State<App>,
    Meta(meta): Meta,
    a: PortalAuth,
    Path(conversation_id): Path<Uuid>,
    Json(req): Json<MessageInput>,
) -> ApiResult<StatusCode> {
    uc::write(&app, &meta, &a.session, conversation_id, &req).await?;
    Ok(StatusCode::NO_CONTENT)
}
