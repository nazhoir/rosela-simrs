// SPDX-License-Identifier: AGPL-3.0-or-later
//! The polyclinic queue for staff, and the queue display and kiosk
//! endpoints for paired devices.

use crate::error::{ApiError, ApiResult, ErrorBody};
use crate::extract::{Auth, DeviceAuth, Meta, authorization};
use crate::stream::{device_events, staff_events};
use axum::extract::{Path, Query, State};
use axum::response::sse::{Event, Sse};
use axum::routing::{get, post};
use axum::{Json, Router};
use futures_util::Stream;
use http::StatusCode;
use rosela_app::App;
use rosela_app::dto::{
    BoardUnit, CallNext, KioskIdentify, KioskPatient, KioskService, KioskTicket, KioskVisitRequest,
    List, QueueEntry, QueueQuery, Visit, VitalSigns, VitalSignsInput,
};
use rosela_app::usecase::queue::{self as uc, Step};
use std::convert::Infallible;
use uuid::Uuid;

pub fn routes() -> Router<App> {
    Router::new()
        .route("/facilities/{facility_id}/queue", get(list))
        .route("/facilities/{facility_id}/queue/events", get(events))
        .route("/facilities/{facility_id}/queue/call-next", post(call_next))
        .route(
            "/facilities/{facility_id}/visits/{visit_id}/call",
            post(call),
        )
        .route(
            "/facilities/{facility_id}/visits/{visit_id}/skip",
            post(skip),
        )
        .route(
            "/facilities/{facility_id}/visits/{visit_id}/start",
            post(start),
        )
        .route(
            "/facilities/{facility_id}/visits/{visit_id}/finish",
            post(finish),
        )
        .route(
            "/facilities/{facility_id}/visits/{visit_id}/vitals",
            get(list_vitals).post(record_vitals),
        )
        .route("/devices/display/board", get(board))
        .route("/devices/display/events", get(display_events))
        .route("/devices/kiosk/services", get(kiosk_services))
        .route("/devices/kiosk/identify", post(kiosk_identify))
        .route("/devices/kiosk/visits", post(kiosk_register))
}

/// Today's queue of one polyclinic, in queue order
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/queue", operation_id = "listQueue", tag = "queue",
    params(("facility_id" = Uuid, Path), QueueQuery),
    responses((status = 200, body = List<QueueEntry>), (status = 403, body = ErrorBody)))]
pub async fn list(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Query(q): Query<QueueQuery>,
) -> ApiResult<Json<List<QueueEntry>>> {
    Ok(Json(List {
        items: uc::list(
            &app,
            &a.principal,
            facility_id,
            q.unit_id,
            q.practitioner_id,
        )
        .await?,
    }))
}

/// Live queue changes of the facility
///
/// `queue.changed` carries `unit_id`, `visit_id` and `status`: reload that
/// unit's queue. `queue.called` carries the number and initials of a call.
/// Events missed while disconnected are not repeated.
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/queue/events", operation_id = "queueEvents", tag = "queue",
    params(("facility_id" = Uuid, Path)),
    responses((status = 200, description = "Event stream", content_type = "text/event-stream"), (status = 403, body = ErrorBody)))]
pub async fn events(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
) -> Result<Sse<impl Stream<Item = Result<Event, Infallible>>>, ApiError> {
    let subscription = uc::subscribe_staff(&app, &a.principal, facility_id).await?;
    Ok(staff_events(app, &a, subscription))
}

/// Calls the next patient: the first ready for the doctor, else the first waiting
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/queue/call-next", operation_id = "callNext", tag = "queue",
    params(("facility_id" = Uuid, Path)), request_body = CallNext,
    responses((status = 200, body = Visit), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody)))]
pub async fn call_next(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Json(req): Json<CallNext>,
) -> ApiResult<Json<Visit>> {
    Ok(Json(
        uc::call_next(
            &app,
            &meta,
            &a.principal,
            facility_id,
            req.unit_id,
            req.practitioner_id,
        )
        .await?,
    ))
}

async fn step(
    app: App,
    meta: rosela_app::RequestMeta,
    a: Auth,
    facility_id: Uuid,
    visit_id: Uuid,
    s: Step,
) -> ApiResult<Json<Visit>> {
    Ok(Json(
        uc::step(&app, &meta, &a.principal, facility_id, visit_id, s).await?,
    ))
}

/// Calls the patient (again)
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/visits/{visit_id}/call", operation_id = "callVisit", tag = "queue",
    params(("facility_id" = Uuid, Path), ("visit_id" = Uuid, Path)),
    responses((status = 200, body = Visit), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn call(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, visit_id)): Path<(Uuid, Uuid)>,
) -> ApiResult<Json<Visit>> {
    step(app, meta, a, facility_id, visit_id, Step::Call).await
}

/// Skips a called patient who did not come; they can be called back later
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/visits/{visit_id}/skip", operation_id = "skipVisit", tag = "queue",
    params(("facility_id" = Uuid, Path), ("visit_id" = Uuid, Path)),
    responses((status = 200, body = Visit), (status = 404, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn skip(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, visit_id)): Path<(Uuid, Uuid)>,
) -> ApiResult<Json<Visit>> {
    step(app, meta, a, facility_id, visit_id, Step::Skip).await
}

/// The patient is with the doctor
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/visits/{visit_id}/start", operation_id = "startVisit", tag = "queue",
    params(("facility_id" = Uuid, Path), ("visit_id" = Uuid, Path)),
    responses((status = 200, body = Visit), (status = 404, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn start(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, visit_id)): Path<(Uuid, Uuid)>,
) -> ApiResult<Json<Visit>> {
    step(app, meta, a, facility_id, visit_id, Step::Start).await
}

/// The examination is finished
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/visits/{visit_id}/finish", operation_id = "finishVisit", tag = "queue",
    params(("facility_id" = Uuid, Path), ("visit_id" = Uuid, Path)),
    responses((status = 200, body = Visit), (status = 404, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn finish(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, visit_id)): Path<(Uuid, Uuid)>,
) -> ApiResult<Json<Visit>> {
    step(app, meta, a, facility_id, visit_id, Step::Finish).await
}

/// Vital signs of a visit, newest first
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/visits/{visit_id}/vitals", operation_id = "listVitals", tag = "queue",
    params(("facility_id" = Uuid, Path), ("visit_id" = Uuid, Path)),
    responses((status = 200, body = List<VitalSigns>), (status = 403, body = ErrorBody)))]
pub async fn list_vitals(
    State(app): State<App>,
    a: Auth,
    Path((facility_id, visit_id)): Path<(Uuid, Uuid)>,
) -> ApiResult<Json<List<VitalSigns>>> {
    Ok(Json(List {
        items: uc::list_vitals(&app, &a.principal, facility_id, visit_id).await?,
    }))
}

/// Records vital signs at triage; a waiting patient becomes ready
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/visits/{visit_id}/vitals", operation_id = "recordVitals", tag = "queue",
    params(("facility_id" = Uuid, Path), ("visit_id" = Uuid, Path)), request_body = VitalSignsInput,
    responses((status = 201, body = VitalSigns), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn record_vitals(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, visit_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<VitalSignsInput>,
) -> ApiResult<(StatusCode, Json<VitalSigns>)> {
    Ok((
        StatusCode::CREATED,
        Json(uc::record_vitals(&app, &meta, &a.principal, facility_id, visit_id, &req).await?),
    ))
}

// ----- devices -------------------------------------------------------------------

/// What the queue display shows now (numbers and initials only)
#[utoipa::path(get, path = "/api/v1/devices/display/board", operation_id = "displayBoard", tag = "devices",
    responses((status = 200, body = List<BoardUnit>), (status = 401, body = ErrorBody), (status = 403, body = ErrorBody)),
    security(("device" = [])))]
pub async fn board(State(app): State<App>, d: DeviceAuth) -> ApiResult<Json<List<BoardUnit>>> {
    Ok(Json(List {
        items: uc::board(&app, &d.0).await?,
    }))
}

/// Live calls for the queue display
///
/// `queue.called` carries `unit_name`, `queue_code` and `initials`; announce
/// it unless its `call_voice` is `workstation` (the unit's staff computers
/// say it). `queue.changed` means the board should be reloaded. Only events of
/// the units the display serves are sent. `device.changed` means an admin
/// changed this display's units or mode: read `/devices/me` again. The
/// stream sends `stream.ended` and closes when the device is revoked.
#[utoipa::path(get, path = "/api/v1/devices/display/events", operation_id = "displayEvents", tag = "devices",
    responses((status = 200, description = "Event stream", content_type = "text/event-stream"), (status = 401, body = ErrorBody)),
    security(("device" = [])))]
pub async fn display_events(
    State(app): State<App>,
    d: DeviceAuth,
    headers: http::HeaderMap,
) -> Result<Sse<impl Stream<Item = Result<Event, Infallible>>>, ApiError> {
    let subscription = uc::subscribe_display(&app, &d.0).await?;
    let token = authorization(&headers, "Device").unwrap_or_default();
    Ok(device_events(app, token.to_owned(), d.0, subscription))
}

/// Polyclinics with a doctor's schedule today
#[utoipa::path(get, path = "/api/v1/devices/kiosk/services", operation_id = "kioskServices", tag = "devices",
    responses((status = 200, body = List<KioskService>), (status = 401, body = ErrorBody), (status = 403, body = ErrorBody)),
    security(("device" = [])))]
pub async fn kiosk_services(
    State(app): State<App>,
    d: DeviceAuth,
) -> ApiResult<Json<List<KioskService>>> {
    Ok(Json(List {
        items: uc::kiosk_services(&app, &d.0).await?,
    }))
}

/// Checks a returning patient's record number or NIK with their birth date
#[utoipa::path(post, path = "/api/v1/devices/kiosk/identify", operation_id = "kioskIdentify", tag = "devices",
    request_body = KioskIdentify,
    responses((status = 200, body = KioskPatient), (status = 404, body = ErrorBody), (status = 429, body = ErrorBody)),
    security(("device" = [])))]
pub async fn kiosk_identify(
    State(app): State<App>,
    d: DeviceAuth,
    Json(req): Json<KioskIdentify>,
) -> ApiResult<Json<KioskPatient>> {
    Ok(Json(uc::kiosk_identify(&app, &d.0, &req).await?))
}

/// A returning patient takes a queue number
#[utoipa::path(post, path = "/api/v1/devices/kiosk/visits", operation_id = "kioskRegister", tag = "devices",
    request_body = KioskVisitRequest,
    responses((status = 201, body = KioskTicket), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody), (status = 429, body = ErrorBody)),
    security(("device" = [])))]
pub async fn kiosk_register(
    State(app): State<App>,
    Meta(meta): Meta,
    d: DeviceAuth,
    Json(req): Json<KioskVisitRequest>,
) -> ApiResult<(StatusCode, Json<KioskTicket>)> {
    Ok((
        StatusCode::CREATED,
        Json(uc::kiosk_register(&app, &meta, &d.0, &req).await?),
    ))
}
