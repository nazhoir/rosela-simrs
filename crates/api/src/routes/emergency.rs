// SPDX-License-Identifier: AGPL-3.0-or-later
//! The emergency department: arrivals, the board, triage and dispositions.

use crate::error::{ApiResult, ErrorBody};
use crate::extract::{Auth, Meta};
use axum::extract::{Path, Query, State};
use axum::routing::{get, post};
use axum::{Json, Router};
use http::StatusCode;
use rosela_app::App;
use rosela_app::dto::{
    ArrivalInput, DispositionInput, EmergencyBoardQuery, EmergencyVisit, List, TriageInput,
};
use rosela_app::usecase::emergency as uc;
use uuid::Uuid;

pub fn routes() -> Router<App> {
    Router::new()
        .route("/facilities/{facility_id}/emergency/arrivals", post(arrive))
        .route("/facilities/{facility_id}/emergency/board", get(board))
        .route(
            "/facilities/{facility_id}/emergency/visits/{visit_id}",
            get(get_one),
        )
        .route(
            "/facilities/{facility_id}/emergency/visits/{visit_id}/triage",
            post(triage),
        )
        .route(
            "/facilities/{facility_id}/emergency/visits/{visit_id}/disposition",
            post(dispose),
        )
}

/// Registers an arrival at the emergency department
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/emergency/arrivals", operation_id = "registerEmergencyArrival", tag = "emergency",
    params(("facility_id" = Uuid, Path)), request_body = ArrivalInput,
    responses((status = 201, body = EmergencyVisit), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn arrive(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Json(req): Json<ArrivalInput>,
) -> ApiResult<(StatusCode, Json<EmergencyVisit>)> {
    Ok((
        StatusCode::CREATED,
        Json(uc::arrive(&app, &meta, &a.principal, facility_id, &req).await?),
    ))
}

/// Patients in the emergency department, most urgent first
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/emergency/board", operation_id = "emergencyBoard", tag = "emergency",
    params(("facility_id" = Uuid, Path), EmergencyBoardQuery),
    responses((status = 200, body = List<EmergencyVisit>), (status = 403, body = ErrorBody)))]
pub async fn board(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Query(q): Query<EmergencyBoardQuery>,
) -> ApiResult<Json<List<EmergencyVisit>>> {
    Ok(Json(List {
        items: uc::board(&app, &a.principal, facility_id, &q).await?,
    }))
}

#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/emergency/visits/{visit_id}", operation_id = "getEmergencyVisit", tag = "emergency",
    params(("facility_id" = Uuid, Path), ("visit_id" = Uuid, Path)),
    responses((status = 200, body = EmergencyVisit), (status = 404, body = ErrorBody)))]
pub async fn get_one(
    State(app): State<App>,
    a: Auth,
    Path((facility_id, id)): Path<(Uuid, Uuid)>,
) -> ApiResult<Json<EmergencyVisit>> {
    Ok(Json(uc::get(&app, &a.principal, facility_id, id).await?))
}

#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/emergency/visits/{visit_id}/triage", operation_id = "recordEmergencyTriage", tag = "emergency",
    params(("facility_id" = Uuid, Path), ("visit_id" = Uuid, Path)), request_body = TriageInput,
    responses((status = 200, body = EmergencyVisit), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn triage(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, id)): Path<(Uuid, Uuid)>,
    Json(req): Json<TriageInput>,
) -> ApiResult<Json<EmergencyVisit>> {
    Ok(Json(
        uc::triage(&app, &meta, &a.principal, facility_id, id, &req).await?,
    ))
}

/// Ends an emergency visit with its disposition
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/emergency/visits/{visit_id}/disposition", operation_id = "recordEmergencyDisposition", tag = "emergency",
    params(("facility_id" = Uuid, Path), ("visit_id" = Uuid, Path)), request_body = DispositionInput,
    responses((status = 200, body = EmergencyVisit), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn dispose(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, id)): Path<(Uuid, Uuid)>,
    Json(req): Json<DispositionInput>,
) -> ApiResult<Json<EmergencyVisit>> {
    Ok(Json(
        uc::dispose(&app, &meta, &a.principal, facility_id, id, &req).await?,
    ))
}
