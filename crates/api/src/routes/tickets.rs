// SPDX-License-Identifier: AGPL-3.0-or-later
//! Queue numbers of the cashier, pharmacy and laboratory, for staff and
//! for kiosks.

use crate::error::{ApiResult, ErrorBody};
use crate::extract::{Auth, DeviceAuth, Meta};
use axum::extract::{Path, Query, State};
use axum::routing::{get, post};
use axum::{Json, Router};
use http::StatusCode;
use rosela_app::App;
use rosela_app::dto::{
    KioskMenu, KioskServiceTicket, KioskTicketRequest, List, NewServiceTicket, ServiceTicket,
    TicketCall, TicketCallNext, TicketQuery, TicketStatus,
};
use rosela_app::usecase::tickets as uc;
use uuid::Uuid;

pub fn routes() -> Router<App> {
    Router::new()
        .route("/devices/kiosk/menu", get(kiosk_menu))
        .route("/devices/kiosk/service-tickets", post(kiosk_issue))
        .route(
            "/facilities/{facility_id}/service-tickets",
            get(list).post(create),
        )
        .route(
            "/facilities/{facility_id}/service-tickets/call-next",
            post(call_next),
        )
        .route(
            "/facilities/{facility_id}/service-tickets/{ticket_id}/call",
            post(call),
        )
        .route(
            "/facilities/{facility_id}/service-tickets/{ticket_id}/skip",
            post(skip),
        )
        .route(
            "/facilities/{facility_id}/service-tickets/{ticket_id}/serve",
            post(serve),
        )
}

/// Today's queue numbers of a service unit
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/service-tickets", operation_id = "listServiceTickets", tag = "queue",
    params(("facility_id" = Uuid, Path), TicketQuery),
    responses((status = 200, body = List<ServiceTicket>), (status = 403, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn list(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Query(q): Query<TicketQuery>,
) -> ApiResult<Json<List<ServiceTicket>>> {
    Ok(Json(List {
        items: uc::list(&app, &a.principal, facility_id, q.unit_id).await?,
    }))
}

/// Gives a new number of a service unit
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/service-tickets", operation_id = "createServiceTicket", tag = "queue",
    params(("facility_id" = Uuid, Path)), request_body = NewServiceTicket,
    responses((status = 201, body = ServiceTicket), (status = 403, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn create(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Json(req): Json<NewServiceTicket>,
) -> ApiResult<(StatusCode, Json<ServiceTicket>)> {
    Ok((
        StatusCode::CREATED,
        Json(uc::issue(&app, &meta, &a.principal, facility_id, &req).await?),
    ))
}

/// Calls the first waiting number of a service unit to a counter
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/service-tickets/call-next", operation_id = "callNextServiceTicket", tag = "queue",
    params(("facility_id" = Uuid, Path)), request_body = TicketCallNext,
    responses((status = 200, body = ServiceTicket), (status = 404, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn call_next(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Json(req): Json<TicketCallNext>,
) -> ApiResult<Json<ServiceTicket>> {
    Ok(Json(
        uc::call_next(&app, &meta, &a.principal, facility_id, &req).await?,
    ))
}

/// Calls a number (again), also one that was skipped
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/service-tickets/{ticket_id}/call", operation_id = "callServiceTicket", tag = "queue",
    params(("facility_id" = Uuid, Path), ("ticket_id" = Uuid, Path)), request_body = TicketCall,
    responses((status = 200, body = ServiceTicket), (status = 422, body = ErrorBody)))]
pub async fn call(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, ticket_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<TicketCall>,
) -> ApiResult<Json<ServiceTicket>> {
    Ok(Json(
        uc::call(&app, &meta, &a.principal, facility_id, ticket_id, &req).await?,
    ))
}

/// Nobody came to a called number; it can be called again later
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/service-tickets/{ticket_id}/skip", operation_id = "skipServiceTicket", tag = "queue",
    params(("facility_id" = Uuid, Path), ("ticket_id" = Uuid, Path)),
    responses((status = 200, body = ServiceTicket), (status = 422, body = ErrorBody)))]
pub async fn skip(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, ticket_id)): Path<(Uuid, Uuid)>,
) -> ApiResult<Json<ServiceTicket>> {
    Ok(Json(
        uc::finish(
            &app,
            &meta,
            &a.principal,
            facility_id,
            ticket_id,
            TicketStatus::Skipped,
        )
        .await?,
    ))
}

/// The patient of a called number was served
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/service-tickets/{ticket_id}/serve", operation_id = "serveServiceTicket", tag = "queue",
    params(("facility_id" = Uuid, Path), ("ticket_id" = Uuid, Path)),
    responses((status = 200, body = ServiceTicket), (status = 422, body = ErrorBody)))]
pub async fn serve(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, ticket_id)): Path<(Uuid, Uuid)>,
) -> ApiResult<Json<ServiceTicket>> {
    Ok(Json(
        uc::finish(
            &app,
            &meta,
            &a.principal,
            facility_id,
            ticket_id,
            TicketStatus::Served,
        )
        .await?,
    ))
}

/// What the kiosk offers on its start screen
#[utoipa::path(get, path = "/api/v1/devices/kiosk/menu", operation_id = "kioskMenu", tag = "devices",
    responses((status = 200, body = KioskMenu), (status = 401, body = ErrorBody), (status = 403, body = ErrorBody)),
    security(("device" = [])))]
pub async fn kiosk_menu(State(app): State<App>, d: DeviceAuth) -> ApiResult<Json<KioskMenu>> {
    Ok(Json(uc::kiosk_menu(&app, &d.0).await?))
}

/// A patient takes a number of the cashier, pharmacy or laboratory
#[utoipa::path(post, path = "/api/v1/devices/kiosk/service-tickets", operation_id = "kioskServiceTicket", tag = "devices",
    request_body = KioskTicketRequest,
    responses((status = 201, body = KioskServiceTicket), (status = 422, body = ErrorBody), (status = 429, body = ErrorBody)),
    security(("device" = [])))]
pub async fn kiosk_issue(
    State(app): State<App>,
    Meta(meta): Meta,
    d: DeviceAuth,
    Json(req): Json<KioskTicketRequest>,
) -> ApiResult<(StatusCode, Json<KioskServiceTicket>)> {
    Ok((
        StatusCode::CREATED,
        Json(uc::kiosk_issue(&app, &meta, &d.0, req.unit_id).await?),
    ))
}
