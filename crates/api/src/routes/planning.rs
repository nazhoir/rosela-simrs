// SPDX-License-Identifier: AGPL-3.0-or-later
//! Appointments for a later day, and referrals.

use crate::error::{ApiResult, ErrorBody};
use crate::extract::{Auth, Meta};
use axum::extract::{Path, Query, State};
use axum::routing::{get, post, put};
use axum::{Json, Router};
use http::StatusCode;
use rosela_app::App;
use rosela_app::dto::{
    Appointment, AppointmentInput, AppointmentQuery, ArriveInput, List, PatientReferral,
    PatientReferralInput, PatientReferralQuery, Visit, VisitCancel,
};
use rosela_app::usecase::planning as uc;
use uuid::Uuid;

pub fn routes() -> Router<App> {
    Router::new()
        .route(
            "/facilities/{facility_id}/appointments",
            get(list).post(create),
        )
        .route(
            "/facilities/{facility_id}/appointments/{appointment_id}",
            put(update),
        )
        .route(
            "/facilities/{facility_id}/appointments/{appointment_id}/arrive",
            post(arrive),
        )
        .route(
            "/facilities/{facility_id}/appointments/{appointment_id}/cancel",
            post(cancel),
        )
        .route("/facilities/{facility_id}/referrals", get(referrals))
        .route(
            "/facilities/{facility_id}/visits/{visit_id}/referrals",
            get(visit_referrals).post(refer),
        )
        .route(
            "/facilities/{facility_id}/referrals/{referral_id}/void",
            post(void_referral),
        )
}

/// Appointments of a day or a period
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/appointments", operation_id = "listAppointments", tag = "planning",
    params(("facility_id" = Uuid, Path), AppointmentQuery),
    responses((status = 200, body = List<Appointment>), (status = 403, body = ErrorBody)))]
pub async fn list(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Query(q): Query<AppointmentQuery>,
) -> ApiResult<Json<List<Appointment>>> {
    Ok(Json(List {
        items: uc::list(&app, &a.principal, facility_id, &q).await?,
    }))
}

/// Makes an appointment
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/appointments", operation_id = "createAppointment", tag = "planning",
    params(("facility_id" = Uuid, Path)), request_body = AppointmentInput,
    responses((status = 201, body = Appointment), (status = 403, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn create(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Json(req): Json<AppointmentInput>,
) -> ApiResult<(StatusCode, Json<Appointment>)> {
    Ok((
        StatusCode::CREATED,
        Json(uc::create(&app, &meta, &a.principal, facility_id, &req).await?),
    ))
}

/// Moves or corrects an appointment
#[utoipa::path(put, path = "/api/v1/facilities/{facility_id}/appointments/{appointment_id}", operation_id = "updateAppointment", tag = "planning",
    params(("facility_id" = Uuid, Path), ("appointment_id" = Uuid, Path)), request_body = AppointmentInput,
    responses((status = 200, body = Appointment), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn update(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, appointment_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<AppointmentInput>,
) -> ApiResult<Json<Appointment>> {
    Ok(Json(
        uc::update(&app, &meta, &a.principal, facility_id, appointment_id, &req).await?,
    ))
}

/// The patient is here: makes the visit
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/appointments/{appointment_id}/arrive", operation_id = "arriveAppointment", tag = "planning",
    params(("facility_id" = Uuid, Path), ("appointment_id" = Uuid, Path)), request_body = ArriveInput,
    responses((status = 201, body = Visit), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn arrive(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, appointment_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<ArriveInput>,
) -> ApiResult<(StatusCode, Json<Visit>)> {
    Ok((
        StatusCode::CREATED,
        Json(uc::arrive(&app, &meta, &a.principal, facility_id, appointment_id, &req).await?),
    ))
}

/// Cancels an appointment
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/appointments/{appointment_id}/cancel", operation_id = "cancelAppointment", tag = "planning",
    params(("facility_id" = Uuid, Path), ("appointment_id" = Uuid, Path)), request_body = VisitCancel,
    responses((status = 200, body = Appointment), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn cancel(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, appointment_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<VisitCancel>,
) -> ApiResult<Json<Appointment>> {
    Ok(Json(
        uc::cancel(
            &app,
            &meta,
            &a.principal,
            facility_id,
            appointment_id,
            &req.reason,
        )
        .await?,
    ))
}

/// Referrals of a period
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/referrals", operation_id = "listPatientReferrals", tag = "planning",
    params(("facility_id" = Uuid, Path), PatientReferralQuery),
    responses((status = 200, body = List<PatientReferral>), (status = 403, body = ErrorBody)))]
pub async fn referrals(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Query(q): Query<PatientReferralQuery>,
) -> ApiResult<Json<List<PatientReferral>>> {
    Ok(Json(List {
        items: uc::referrals(&app, &meta, &a.principal, facility_id, &q).await?,
    }))
}

/// Referrals of a visit
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/visits/{visit_id}/referrals", operation_id = "listVisitReferrals", tag = "planning",
    params(("facility_id" = Uuid, Path), ("visit_id" = Uuid, Path)),
    responses((status = 200, body = List<PatientReferral>), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody)))]
pub async fn visit_referrals(
    State(app): State<App>,
    a: Auth,
    Path((facility_id, visit_id)): Path<(Uuid, Uuid)>,
) -> ApiResult<Json<List<PatientReferral>>> {
    Ok(Json(List {
        items: uc::visit_referrals(&app, &a.principal, facility_id, visit_id).await?,
    }))
}

/// Records a referral from or to another facility
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/visits/{visit_id}/referrals", operation_id = "createPatientReferral", tag = "planning",
    params(("facility_id" = Uuid, Path), ("visit_id" = Uuid, Path)), request_body = PatientReferralInput,
    responses((status = 201, body = PatientReferral), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn refer(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, visit_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<PatientReferralInput>,
) -> ApiResult<(StatusCode, Json<PatientReferral>)> {
    Ok((
        StatusCode::CREATED,
        Json(uc::refer(&app, &meta, &a.principal, facility_id, visit_id, &req).await?),
    ))
}

/// Takes back a referral recorded by mistake
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/referrals/{referral_id}/void", operation_id = "voidReferral", tag = "planning",
    params(("facility_id" = Uuid, Path), ("referral_id" = Uuid, Path)), request_body = VisitCancel,
    responses((status = 204), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn void_referral(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, referral_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<VisitCancel>,
) -> ApiResult<StatusCode> {
    uc::void_referral(
        &app,
        &meta,
        &a.principal,
        facility_id,
        referral_id,
        &req.reason,
    )
    .await?;
    Ok(StatusCode::NO_CONTENT)
}
