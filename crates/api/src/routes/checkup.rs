// SPDX-License-Identifier: AGPL-3.0-or-later
//! Check-ups that a company books for its people.

use crate::error::{ApiResult, ErrorBody};
use crate::extract::{Auth, Meta};
use axum::extract::{Path, Query, State};
use axum::routing::{get, post};
use axum::{Json, Router};
use http::StatusCode;
use rosela_app::App;
use rosela_app::dto::{
    Checkup, CheckupDetail, CheckupInput, CheckupPeopleInput, CheckupQuery, CheckupResults, List,
};
use rosela_app::usecase::checkup;
use uuid::Uuid;

pub fn routes() -> Router<App> {
    Router::new()
        .route("/facilities/{facility_id}/checkups", get(list).post(create))
        .route("/facilities/{facility_id}/checkups/{checkup_id}", get(one))
        .route(
            "/facilities/{facility_id}/checkups/{checkup_id}/people",
            post(add_people),
        )
        .route(
            "/facilities/{facility_id}/checkups/{checkup_id}/people/{appointment_id}/results",
            post(set_ready),
        )
}

/// Check-ups booked by companies
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/checkups", operation_id = "listCheckups", tag = "planning",
    params(("facility_id" = Uuid, Path), CheckupQuery),
    responses((status = 200, body = List<Checkup>), (status = 403, body = ErrorBody)))]
pub async fn list(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Query(q): Query<CheckupQuery>,
) -> ApiResult<Json<List<Checkup>>> {
    Ok(Json(List {
        items: checkup::list(&app, &a.principal, facility_id, &q).await?,
    }))
}

/// Books a check-up for the people of a company
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/checkups", operation_id = "createCheckup", tag = "planning",
    params(("facility_id" = Uuid, Path)), request_body = CheckupInput,
    responses((status = 201, body = CheckupDetail), (status = 403, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn create(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Json(input): Json<CheckupInput>,
) -> ApiResult<(StatusCode, Json<CheckupDetail>)> {
    let made = checkup::create(&app, &meta, &a.principal, facility_id, &input).await?;
    Ok((StatusCode::CREATED, Json(made)))
}

/// A check-up with its people
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/checkups/{checkup_id}", operation_id = "getCheckup", tag = "planning",
    params(("facility_id" = Uuid, Path), ("checkup_id" = Uuid, Path)),
    responses((status = 200, body = CheckupDetail), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody)))]
pub async fn one(
    State(app): State<App>,
    a: Auth,
    Path((facility_id, checkup_id)): Path<(Uuid, Uuid)>,
) -> ApiResult<Json<CheckupDetail>> {
    Ok(Json(
        checkup::one(&app, &a.principal, facility_id, checkup_id).await?,
    ))
}

/// Adds people to a check-up
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/checkups/{checkup_id}/people", operation_id = "addCheckupPeople", tag = "planning",
    params(("facility_id" = Uuid, Path), ("checkup_id" = Uuid, Path)), request_body = CheckupPeopleInput,
    responses((status = 200, body = CheckupDetail), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn add_people(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, checkup_id)): Path<(Uuid, Uuid)>,
    Json(input): Json<CheckupPeopleInput>,
) -> ApiResult<Json<CheckupDetail>> {
    Ok(Json(
        checkup::add_people(&app, &meta, &a.principal, facility_id, checkup_id, &input).await?,
    ))
}

/// The results of a person are ready, or not after all
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/checkups/{checkup_id}/people/{appointment_id}/results", operation_id = "setCheckupResults", tag = "planning",
    params(("facility_id" = Uuid, Path), ("checkup_id" = Uuid, Path), ("appointment_id" = Uuid, Path)), request_body = CheckupResults,
    responses((status = 200, body = CheckupDetail), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn set_ready(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, checkup_id, appointment_id)): Path<(Uuid, Uuid, Uuid)>,
    Json(input): Json<CheckupResults>,
) -> ApiResult<Json<CheckupDetail>> {
    Ok(Json(
        checkup::set_ready(
            &app,
            &meta,
            &a.principal,
            facility_id,
            checkup_id,
            appointment_id,
            &input,
        )
        .await?,
    ))
}
