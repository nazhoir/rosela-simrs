// SPDX-License-Identifier: AGPL-3.0-or-later
//! The operating theatre: theatres, the operation schedule, the surgical
//! safety checklist and operation reports.

use crate::error::{ApiResult, ErrorBody};
use crate::extract::{Auth, Meta};
use axum::extract::{Path, Query, State};
use axum::routing::{get, post, put};
use axum::{Json, Router};
use http::StatusCode;
use rosela_app::App;
use rosela_app::dto::{
    BookingInput, CancelBookingInput, ChecklistInput, ChecklistPhaseItems, List,
    OperationReportInput, RescheduleInput, SurgeryBooking, SurgeryQuery, Theatre, TheatreInput,
};
use rosela_app::usecase::surgery as uc;
use uuid::Uuid;

pub fn routes() -> Router<App> {
    Router::new()
        .route(
            "/facilities/{facility_id}/surgery/theatres",
            get(list_theatres).post(create_theatre),
        )
        .route(
            "/facilities/{facility_id}/surgery/theatres/{theatre_id}",
            put(update_theatre),
        )
        .route("/surgery/checklist", get(checklist_items))
        .route(
            "/facilities/{facility_id}/surgery/bookings",
            get(list).post(book),
        )
        .route(
            "/facilities/{facility_id}/surgery/bookings/{booking_id}",
            get(get_one),
        )
        .route(
            "/facilities/{facility_id}/surgery/bookings/{booking_id}/schedule",
            put(reschedule),
        )
        .route(
            "/facilities/{facility_id}/surgery/bookings/{booking_id}/checklist",
            post(checklist),
        )
        .route(
            "/facilities/{facility_id}/surgery/bookings/{booking_id}/start",
            post(start),
        )
        .route(
            "/facilities/{facility_id}/surgery/bookings/{booking_id}/report",
            post(report),
        )
        .route(
            "/facilities/{facility_id}/surgery/bookings/{booking_id}/complete",
            post(complete),
        )
        .route(
            "/facilities/{facility_id}/surgery/bookings/{booking_id}/cancel",
            post(cancel),
        )
}

#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/surgery/theatres", operation_id = "listTheatres", tag = "surgery",
    params(("facility_id" = Uuid, Path)),
    responses((status = 200, body = List<Theatre>), (status = 403, body = ErrorBody)))]
pub async fn list_theatres(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
) -> ApiResult<Json<List<Theatre>>> {
    Ok(Json(List {
        items: uc::theatres(&app, &a.principal, facility_id).await?,
    }))
}

#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/surgery/theatres", operation_id = "createTheatre", tag = "surgery",
    params(("facility_id" = Uuid, Path)), request_body = TheatreInput,
    responses((status = 201, body = Theatre), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn create_theatre(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Json(req): Json<TheatreInput>,
) -> ApiResult<(StatusCode, Json<Theatre>)> {
    Ok((
        StatusCode::CREATED,
        Json(uc::create_theatre(&app, &meta, &a.principal, facility_id, &req).await?),
    ))
}

#[utoipa::path(put, path = "/api/v1/facilities/{facility_id}/surgery/theatres/{theatre_id}", operation_id = "updateTheatre", tag = "surgery",
    params(("facility_id" = Uuid, Path), ("theatre_id" = Uuid, Path)), request_body = TheatreInput,
    responses((status = 200, body = Theatre), (status = 404, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn update_theatre(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, id)): Path<(Uuid, Uuid)>,
    Json(req): Json<TheatreInput>,
) -> ApiResult<Json<Theatre>> {
    Ok(Json(
        uc::update_theatre(&app, &meta, &a.principal, facility_id, id, &req).await?,
    ))
}

/// The items of each phase of the WHO Surgical Safety Checklist
#[utoipa::path(get, path = "/api/v1/surgery/checklist", operation_id = "surgeryChecklistItems", tag = "surgery",
    responses((status = 200, body = List<ChecklistPhaseItems>)))]
pub async fn checklist_items(_a: Auth) -> Json<List<ChecklistPhaseItems>> {
    Json(List {
        items: uc::checklist_items(),
    })
}

/// The operations of a day, or of one visit
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/surgery/bookings", operation_id = "listSurgeryBookings", tag = "surgery",
    params(("facility_id" = Uuid, Path), SurgeryQuery),
    responses((status = 200, body = List<SurgeryBooking>), (status = 403, body = ErrorBody)))]
pub async fn list(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Query(q): Query<SurgeryQuery>,
) -> ApiResult<Json<List<SurgeryBooking>>> {
    Ok(Json(List {
        items: uc::schedule(&app, &a.principal, facility_id, &q).await?,
    }))
}

#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/surgery/bookings", operation_id = "bookSurgery", tag = "surgery",
    params(("facility_id" = Uuid, Path)), request_body = BookingInput,
    responses((status = 201, body = SurgeryBooking), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn book(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Json(req): Json<BookingInput>,
) -> ApiResult<(StatusCode, Json<SurgeryBooking>)> {
    Ok((
        StatusCode::CREATED,
        Json(uc::book(&app, &meta, &a.principal, facility_id, &req).await?),
    ))
}

#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/surgery/bookings/{booking_id}", operation_id = "getSurgeryBooking", tag = "surgery",
    params(("facility_id" = Uuid, Path), ("booking_id" = Uuid, Path)),
    responses((status = 200, body = SurgeryBooking), (status = 404, body = ErrorBody)))]
pub async fn get_one(
    State(app): State<App>,
    a: Auth,
    Path((facility_id, id)): Path<(Uuid, Uuid)>,
) -> ApiResult<Json<SurgeryBooking>> {
    Ok(Json(uc::get(&app, &a.principal, facility_id, id).await?))
}

#[utoipa::path(put, path = "/api/v1/facilities/{facility_id}/surgery/bookings/{booking_id}/schedule", operation_id = "rescheduleSurgery", tag = "surgery",
    params(("facility_id" = Uuid, Path), ("booking_id" = Uuid, Path)), request_body = RescheduleInput,
    responses((status = 200, body = SurgeryBooking), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn reschedule(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, id)): Path<(Uuid, Uuid)>,
    Json(req): Json<RescheduleInput>,
) -> ApiResult<Json<SurgeryBooking>> {
    Ok(Json(
        uc::reschedule(&app, &meta, &a.principal, facility_id, id, &req).await?,
    ))
}

/// Records one phase of the surgical safety checklist
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/surgery/bookings/{booking_id}/checklist", operation_id = "recordSurgeryChecklist", tag = "surgery",
    params(("facility_id" = Uuid, Path), ("booking_id" = Uuid, Path)), request_body = ChecklistInput,
    responses((status = 200, body = SurgeryBooking), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn checklist(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, id)): Path<(Uuid, Uuid)>,
    Json(req): Json<ChecklistInput>,
) -> ApiResult<Json<SurgeryBooking>> {
    Ok(Json(
        uc::record_checklist(&app, &meta, &a.principal, facility_id, id, &req).await?,
    ))
}

#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/surgery/bookings/{booking_id}/start", operation_id = "startSurgery", tag = "surgery",
    params(("facility_id" = Uuid, Path), ("booking_id" = Uuid, Path)),
    responses((status = 200, body = SurgeryBooking), (status = 409, body = ErrorBody)))]
pub async fn start(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, id)): Path<(Uuid, Uuid)>,
) -> ApiResult<Json<SurgeryBooking>> {
    Ok(Json(
        uc::start(&app, &meta, &a.principal, facility_id, id).await?,
    ))
}

#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/surgery/bookings/{booking_id}/report", operation_id = "writeOperationReport", tag = "surgery",
    params(("facility_id" = Uuid, Path), ("booking_id" = Uuid, Path)), request_body = OperationReportInput,
    responses((status = 200, body = SurgeryBooking), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn report(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, id)): Path<(Uuid, Uuid)>,
    Json(req): Json<OperationReportInput>,
) -> ApiResult<Json<SurgeryBooking>> {
    Ok(Json(
        uc::write_report(&app, &meta, &a.principal, facility_id, id, &req).await?,
    ))
}

#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/surgery/bookings/{booking_id}/complete", operation_id = "completeSurgery", tag = "surgery",
    params(("facility_id" = Uuid, Path), ("booking_id" = Uuid, Path)),
    responses((status = 200, body = SurgeryBooking), (status = 409, body = ErrorBody)))]
pub async fn complete(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, id)): Path<(Uuid, Uuid)>,
) -> ApiResult<Json<SurgeryBooking>> {
    Ok(Json(
        uc::complete(&app, &meta, &a.principal, facility_id, id).await?,
    ))
}

#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/surgery/bookings/{booking_id}/cancel", operation_id = "cancelSurgery", tag = "surgery",
    params(("facility_id" = Uuid, Path), ("booking_id" = Uuid, Path)), request_body = CancelBookingInput,
    responses((status = 200, body = SurgeryBooking), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn cancel(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, id)): Path<(Uuid, Uuid)>,
    Json(req): Json<CancelBookingInput>,
) -> ApiResult<Json<SurgeryBooking>> {
    Ok(Json(
        uc::cancel(&app, &meta, &a.principal, facility_id, id, &req).await?,
    ))
}
