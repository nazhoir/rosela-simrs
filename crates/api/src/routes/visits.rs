// SPDX-License-Identifier: AGPL-3.0-or-later
//! Outpatient visits of the day.

use crate::error::{ApiResult, ErrorBody};
use crate::extract::{Auth, Meta};
use axum::extract::{Path, Query, State};
use axum::{Json, Router};
use http::StatusCode;
use rosela_app::App;
use rosela_app::dto::{List, NewVisit, Visit, VisitCancel, VisitQuery};
use rosela_app::usecase::visits as uc;
use uuid::Uuid;

pub fn routes() -> Router<App> {
    use axum::routing::{get, post};

    Router::new()
        .route("/facilities/{facility_id}/visits", get(list).post(create))
        .route(
            "/facilities/{facility_id}/visits/{visit_id}",
            get(self::get),
        )
        .route(
            "/facilities/{facility_id}/visits/{visit_id}/cancel",
            post(cancel),
        )
}

#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/visits", operation_id = "listVisits", tag = "visits",
    params(("facility_id" = Uuid, Path), VisitQuery),
    responses((status = 200, body = List<Visit>), (status = 403, body = ErrorBody)))]
pub async fn list(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Query(q): Query<VisitQuery>,
) -> ApiResult<Json<List<Visit>>> {
    Ok(Json(List {
        items: uc::list(
            &app,
            &a.principal,
            facility_id,
            q.date,
            q.unit_id,
            q.practitioner_id,
        )
        .await?,
    }))
}

/// Registers today's visit and gives out a queue number
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/visits", operation_id = "createVisit", tag = "visits",
    params(("facility_id" = Uuid, Path)), request_body = NewVisit,
    responses((status = 201, body = Visit), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn create(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Json(req): Json<NewVisit>,
) -> ApiResult<(StatusCode, Json<Visit>)> {
    Ok((
        StatusCode::CREATED,
        Json(uc::register(&app, &meta, &a.principal, facility_id, &req).await?),
    ))
}

#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/visits/{visit_id}", operation_id = "getVisit", tag = "visits",
    params(("facility_id" = Uuid, Path), ("visit_id" = Uuid, Path)),
    responses((status = 200, body = Visit), (status = 404, body = ErrorBody)))]
pub async fn get(
    State(app): State<App>,
    a: Auth,
    Path((facility_id, visit_id)): Path<(Uuid, Uuid)>,
) -> ApiResult<Json<Visit>> {
    Ok(Json(
        uc::get(&app, &a.principal, facility_id, visit_id).await?,
    ))
}

/// Cancels a visit that has not reached the doctor yet
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/visits/{visit_id}/cancel", operation_id = "cancelVisit", tag = "visits",
    params(("facility_id" = Uuid, Path), ("visit_id" = Uuid, Path)), request_body = VisitCancel,
    responses((status = 200, body = Visit), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn cancel(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, visit_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<VisitCancel>,
) -> ApiResult<Json<Visit>> {
    Ok(Json(
        uc::cancel(
            &app,
            &meta,
            &a.principal,
            facility_id,
            visit_id,
            &req.reason,
        )
        .await?,
    ))
}
