// SPDX-License-Identifier: AGPL-3.0-or-later
//! PCare: codes of what is here, visits and group activities sent there.

use crate::error::{ApiResult, ErrorBody};
use crate::extract::{Auth, Meta};
use axum::extract::{Path, Query, State};
use axum::routing::{delete, get, post, put};
use axum::{Json, Router};
use http::StatusCode;
use rosela_app::App;
use rosela_app::dto::{
    List, PcareActivity, PcareActivityInput, PcareParticipantInput, PcareRegistrationInput,
    PcareVisit, PeriodQuery, SepDeleteInput, ServiceCode, ServiceCodeInput, ServiceCodeQuery,
};
use rosela_app::usecase::{pcare, pcare_activity, service_code};
use rosela_domain::bpjs::BpjsService;
use rosela_domain::pcare::{Examination, MappedKind};
use uuid::Uuid;

pub fn routes() -> Router<App> {
    Router::new()
        .route(
            "/facilities/{facility_id}/bpjs/codes/{service}/{kind}",
            get(service_codes),
        )
        .route(
            "/facilities/{facility_id}/bpjs/codes/{service}/{kind}/{local_id}",
            put(set_service_code),
        )
        .route(
            "/facilities/{facility_id}/visits/{visit_id}/bpjs/pcare",
            get(of_visit),
        )
        .route(
            "/facilities/{facility_id}/visits/{visit_id}/bpjs/pcare/registration",
            post(register),
        )
        .route(
            "/facilities/{facility_id}/visits/{visit_id}/bpjs/pcare/examination",
            post(send),
        )
        .route(
            "/facilities/{facility_id}/visits/{visit_id}/bpjs/pcare/cancel",
            post(cancel),
        )
        .route(
            "/facilities/{facility_id}/bpjs/activities",
            get(activities).post(create_activity),
        )
        .route(
            "/facilities/{facility_id}/bpjs/activities/{activity_id}",
            delete(delete_activity),
        )
        .route(
            "/facilities/{facility_id}/bpjs/activities/{activity_id}/participants",
            post(add_participant),
        )
        .route(
            "/facilities/{facility_id}/bpjs/activities/{activity_id}/participants/{card_number}",
            delete(remove_participant),
        )
}

/// Doctors, polyclinics, drugs or tariffs with their code at a BPJS service
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/bpjs/codes/{service}/{kind}", operation_id = "listServiceCodes", tag = "bpjs",
    params(("facility_id" = Uuid, Path), ("service" = BpjsService, Path), ("kind" = MappedKind, Path), ServiceCodeQuery),
    responses((status = 200, body = List<ServiceCode>), (status = 403, body = ErrorBody), (status = 409, body = ErrorBody)))]
pub async fn service_codes(
    State(app): State<App>,
    a: Auth,
    Path((facility_id, service, kind)): Path<(Uuid, BpjsService, MappedKind)>,
    Query(q): Query<ServiceCodeQuery>,
) -> ApiResult<Json<List<ServiceCode>>> {
    Ok(Json(List {
        items: service_code::list(&app, &a.principal, facility_id, service, kind, &q).await?,
    }))
}

/// Sets or removes the code of one of them
#[utoipa::path(put, path = "/api/v1/facilities/{facility_id}/bpjs/codes/{service}/{kind}/{local_id}", operation_id = "setServiceCode", tag = "bpjs",
    params(("facility_id" = Uuid, Path), ("service" = BpjsService, Path), ("kind" = MappedKind, Path), ("local_id" = Uuid, Path)), request_body = ServiceCodeInput,
    responses((status = 204), (status = 404, body = ErrorBody), (status = 403, body = ErrorBody), (status = 409, body = ErrorBody)))]
pub async fn set_service_code(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, service, kind, local_id)): Path<(Uuid, BpjsService, MappedKind, Uuid)>,
    Json(input): Json<ServiceCodeInput>,
) -> ApiResult<StatusCode> {
    service_code::set(
        &app,
        &meta,
        &a.principal,
        facility_id,
        (service, kind, local_id),
        &input,
    )
    .await?;
    Ok(StatusCode::NO_CONTENT)
}

/// The visit at PCare
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/visits/{visit_id}/bpjs/pcare", operation_id = "getPcareVisit", tag = "bpjs",
    params(("facility_id" = Uuid, Path), ("visit_id" = Uuid, Path)),
    responses((status = 200, body = PcareVisit), (status = 403, body = ErrorBody), (status = 409, body = ErrorBody)))]
pub async fn of_visit(
    State(app): State<App>,
    a: Auth,
    Path((facility_id, visit_id)): Path<(Uuid, Uuid)>,
) -> ApiResult<Json<PcareVisit>> {
    Ok(Json(
        pcare::of_visit(&app, &a.principal, facility_id, visit_id).await?,
    ))
}

/// Registers the visit at PCare
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/visits/{visit_id}/bpjs/pcare/registration", operation_id = "registerAtPcare", tag = "bpjs",
    params(("facility_id" = Uuid, Path), ("visit_id" = Uuid, Path)), request_body = PcareRegistrationInput,
    responses((status = 200, body = PcareVisit), (status = 422, body = ErrorBody), (status = 403, body = ErrorBody), (status = 409, body = ErrorBody)))]
pub async fn register(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, visit_id)): Path<(Uuid, Uuid)>,
    Json(input): Json<PcareRegistrationInput>,
) -> ApiResult<Json<PcareVisit>> {
    Ok(Json(
        pcare::register(&app, &meta, &a.principal, facility_id, visit_id, &input).await?,
    ))
}

/// Sends the examination with its medicines and procedures, or corrects it
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/visits/{visit_id}/bpjs/pcare/examination", operation_id = "sendToPcare", tag = "bpjs",
    params(("facility_id" = Uuid, Path), ("visit_id" = Uuid, Path)), request_body = Examination,
    responses((status = 200, body = PcareVisit), (status = 422, body = ErrorBody), (status = 403, body = ErrorBody), (status = 409, body = ErrorBody)))]
pub async fn send(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, visit_id)): Path<(Uuid, Uuid)>,
    Json(input): Json<Examination>,
) -> ApiResult<Json<PcareVisit>> {
    Ok(Json(
        pcare::send(&app, &meta, &a.principal, facility_id, visit_id, &input).await?,
    ))
}

/// Cancels the visit at PCare
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/visits/{visit_id}/bpjs/pcare/cancel", operation_id = "cancelAtPcare", tag = "bpjs",
    params(("facility_id" = Uuid, Path), ("visit_id" = Uuid, Path)), request_body = SepDeleteInput,
    responses((status = 200, body = PcareVisit), (status = 422, body = ErrorBody), (status = 403, body = ErrorBody), (status = 409, body = ErrorBody)))]
pub async fn cancel(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, visit_id)): Path<(Uuid, Uuid)>,
    Json(input): Json<SepDeleteInput>,
) -> ApiResult<Json<PcareVisit>> {
    Ok(Json(
        pcare::cancel(&app, &meta, &a.principal, facility_id, visit_id, &input).await?,
    ))
}

/// Group activities of the chronic disease programme
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/bpjs/activities", operation_id = "listPcareActivities", tag = "bpjs",
    params(("facility_id" = Uuid, Path), PeriodQuery),
    responses((status = 200, body = List<PcareActivity>), (status = 403, body = ErrorBody), (status = 409, body = ErrorBody)))]
pub async fn activities(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Query(q): Query<PeriodQuery>,
) -> ApiResult<Json<List<PcareActivity>>> {
    Ok(Json(List {
        items: pcare_activity::list(&app, &a.principal, facility_id, &q).await?,
    }))
}

/// Records a group activity at PCare
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/bpjs/activities", operation_id = "createPcareActivity", tag = "bpjs",
    params(("facility_id" = Uuid, Path)), request_body = PcareActivityInput,
    responses((status = 201, body = PcareActivity), (status = 422, body = ErrorBody), (status = 403, body = ErrorBody), (status = 409, body = ErrorBody)))]
pub async fn create_activity(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Json(input): Json<PcareActivityInput>,
) -> ApiResult<(StatusCode, Json<PcareActivity>)> {
    let made = pcare_activity::create(&app, &meta, &a.principal, facility_id, &input).await?;
    Ok((StatusCode::CREATED, Json(made)))
}

/// Deletes a group activity at PCare and here
#[utoipa::path(delete, path = "/api/v1/facilities/{facility_id}/bpjs/activities/{activity_id}", operation_id = "deletePcareActivity", tag = "bpjs",
    params(("facility_id" = Uuid, Path), ("activity_id" = Uuid, Path)),
    responses((status = 204), (status = 404, body = ErrorBody), (status = 403, body = ErrorBody), (status = 409, body = ErrorBody)))]
pub async fn delete_activity(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, activity_id)): Path<(Uuid, Uuid)>,
) -> ApiResult<StatusCode> {
    pcare_activity::delete(&app, &meta, &a.principal, facility_id, activity_id).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Adds a participant by card number
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/bpjs/activities/{activity_id}/participants", operation_id = "addPcareParticipant", tag = "bpjs",
    params(("facility_id" = Uuid, Path), ("activity_id" = Uuid, Path)), request_body = PcareParticipantInput,
    responses((status = 200, body = PcareActivity), (status = 422, body = ErrorBody), (status = 403, body = ErrorBody), (status = 409, body = ErrorBody)))]
pub async fn add_participant(
    State(app): State<App>,
    a: Auth,
    Path((facility_id, activity_id)): Path<(Uuid, Uuid)>,
    Json(input): Json<PcareParticipantInput>,
) -> ApiResult<Json<PcareActivity>> {
    Ok(Json(
        pcare_activity::add_participant(&app, &a.principal, facility_id, activity_id, &input)
            .await?,
    ))
}

/// Removes a participant
#[utoipa::path(delete, path = "/api/v1/facilities/{facility_id}/bpjs/activities/{activity_id}/participants/{card_number}", operation_id = "removePcareParticipant", tag = "bpjs",
    params(("facility_id" = Uuid, Path), ("activity_id" = Uuid, Path), ("card_number" = String, Path)),
    responses((status = 200, body = PcareActivity), (status = 403, body = ErrorBody), (status = 409, body = ErrorBody)))]
pub async fn remove_participant(
    State(app): State<App>,
    a: Auth,
    Path((facility_id, activity_id, card_number)): Path<(Uuid, Uuid, String)>,
) -> ApiResult<Json<PcareActivity>> {
    Ok(Json(
        pcare_activity::remove_participant(
            &app,
            &a.principal,
            facility_id,
            activity_id,
            &card_number,
        )
        .await?,
    ))
}
