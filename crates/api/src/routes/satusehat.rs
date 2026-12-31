// SPDX-License-Identifier: AGPL-3.0-or-later
//! SATUSEHAT settings of a facility and what was sent.

use crate::error::{ApiResult, ErrorBody};
use crate::extract::{Auth, Meta};
use axum::extract::{Path, Query, State};
use axum::routing::{get, post, put};
use axum::{Json, Router};
use http::StatusCode;
use rosela_app::App;
use rosela_app::dto::{
    ConnectionCheck, List, LocationInput, SatusehatFollowUp, SatusehatLocation, SatusehatSettings,
    SatusehatSettingsInput, SatusehatTermInput, SatusehatTerms, Submission, SubmissionQuery,
};
use rosela_app::usecase::{followup, satusehat as uc};
use rosela_domain::integration::ReportKind;
use uuid::Uuid;

pub fn routes() -> Router<App> {
    Router::new()
        .route(
            "/facilities/{facility_id}/satusehat/settings",
            get(settings).put(save_settings),
        )
        .route(
            "/facilities/{facility_id}/satusehat/locations/{unit_id}",
            put(set_location),
        )
        .route("/facilities/{facility_id}/satusehat/check", post(check))
        .route(
            "/facilities/{facility_id}/satusehat/submissions",
            get(submissions),
        )
        .route(
            "/facilities/{facility_id}/satusehat/submissions/{visit_id}/resend",
            post(resend),
        )
        .route(
            "/facilities/{facility_id}/satusehat/follow-ups",
            get(follow_ups),
        )
        .route(
            "/facilities/{facility_id}/satusehat/follow-ups/{kind}/{order_id}/resend",
            post(resend_follow_up),
        )
        .route(
            "/facilities/{facility_id}/satusehat/terms",
            get(terms).put(set_term),
        )
}

/// The facility's SATUSEHAT settings (never the client secret) and the
/// Location of each polyclinic
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/satusehat/settings", operation_id = "getSatusehatSettings", tag = "satusehat",
    params(("facility_id" = Uuid, Path)),
    responses((status = 200, body = SatusehatSettings), (status = 403, body = ErrorBody)))]
pub async fn settings(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
) -> ApiResult<Json<SatusehatSettings>> {
    Ok(Json(uc::settings(&app, &a.principal, facility_id).await?))
}

/// Saves the SATUSEHAT settings; the secret is kept when left empty
#[utoipa::path(put, path = "/api/v1/facilities/{facility_id}/satusehat/settings", operation_id = "saveSatusehatSettings", tag = "satusehat",
    params(("facility_id" = Uuid, Path)), request_body = SatusehatSettingsInput,
    responses((status = 200, body = SatusehatSettings), (status = 422, body = ErrorBody)))]
pub async fn save_settings(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Json(req): Json<SatusehatSettingsInput>,
) -> ApiResult<Json<SatusehatSettings>> {
    Ok(Json(
        uc::save_settings(&app, &meta, &a.principal, facility_id, &req).await?,
    ))
}

/// Sets the SATUSEHAT Location of a polyclinic
#[utoipa::path(put, path = "/api/v1/facilities/{facility_id}/satusehat/locations/{unit_id}", operation_id = "setSatusehatLocation", tag = "satusehat",
    params(("facility_id" = Uuid, Path), ("unit_id" = Uuid, Path)), request_body = LocationInput,
    responses((status = 200, body = SatusehatLocation), (status = 404, body = ErrorBody)))]
pub async fn set_location(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, unit_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<LocationInput>,
) -> ApiResult<Json<SatusehatLocation>> {
    Ok(Json(
        uc::set_location(&app, &meta, &a.principal, facility_id, unit_id, &req).await?,
    ))
}

/// Asks SATUSEHAT for an access token with the stored settings
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/satusehat/check", operation_id = "checkSatusehat", tag = "satusehat",
    params(("facility_id" = Uuid, Path)),
    responses((status = 200, body = ConnectionCheck), (status = 409, body = ErrorBody)))]
pub async fn check(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
) -> ApiResult<Json<ConnectionCheck>> {
    Ok(Json(
        uc::check_connection(&app, &a.principal, facility_id).await?,
    ))
}

/// What was sent for the visits of a day
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/satusehat/submissions", operation_id = "listSatusehatSubmissions", tag = "satusehat",
    params(("facility_id" = Uuid, Path), SubmissionQuery),
    responses((status = 200, body = List<Submission>), (status = 403, body = ErrorBody)))]
pub async fn submissions(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Query(q): Query<SubmissionQuery>,
) -> ApiResult<Json<List<Submission>>> {
    Ok(Json(List {
        items: uc::list_day(&app, &a.principal, facility_id, q.date).await?,
    }))
}

/// Sends a visit again once its problem was fixed
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/satusehat/submissions/{visit_id}/resend", operation_id = "resendSatusehat", tag = "satusehat",
    params(("facility_id" = Uuid, Path), ("visit_id" = Uuid, Path)),
    responses((status = 202), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody)))]
pub async fn resend(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, visit_id)): Path<(Uuid, Uuid)>,
) -> ApiResult<StatusCode> {
    uc::resend(&app, &meta, &a.principal, facility_id, visit_id).await?;
    Ok(StatusCode::ACCEPTED)
}

/// What followed the visits of a day: reports and other parts of the record
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/satusehat/follow-ups", operation_id = "listSatusehatFollowUps", tag = "satusehat",
    params(("facility_id" = Uuid, Path), SubmissionQuery),
    responses((status = 200, body = List<SatusehatFollowUp>), (status = 403, body = ErrorBody)))]
pub async fn follow_ups(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Query(q): Query<SubmissionQuery>,
) -> ApiResult<Json<List<SatusehatFollowUp>>> {
    Ok(Json(List {
        items: followup::list_day(&app, &a.principal, facility_id, q.date).await?,
    }))
}

/// Sends a follow-up again once its problem was fixed
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/satusehat/follow-ups/{kind}/{order_id}/resend", operation_id = "resendSatusehatFollowUp", tag = "satusehat",
    params(("facility_id" = Uuid, Path), ("kind" = ReportKind, Path), ("order_id" = Uuid, Path)),
    responses((status = 202), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody)))]
pub async fn resend_follow_up(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, kind, order_id)): Path<(Uuid, ReportKind, Uuid)>,
) -> ApiResult<StatusCode> {
    followup::resend(
        &app,
        &meta,
        &a.principal,
        facility_id,
        kind.as_str(),
        order_id,
    )
    .await?;
    Ok(StatusCode::ACCEPTED)
}

/// The vaccines and diets in use here and their codes at SATUSEHAT
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/satusehat/terms", operation_id = "getSatusehatTerms", tag = "satusehat",
    params(("facility_id" = Uuid, Path)),
    responses((status = 200, body = SatusehatTerms), (status = 403, body = ErrorBody)))]
pub async fn terms(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
) -> ApiResult<Json<SatusehatTerms>> {
    Ok(Json(
        followup::terms(&app, &a.principal, facility_id).await?,
    ))
}

/// Sets the code SATUSEHAT has for a vaccine or a diet
#[utoipa::path(put, path = "/api/v1/facilities/{facility_id}/satusehat/terms", operation_id = "setSatusehatTerm", tag = "satusehat",
    params(("facility_id" = Uuid, Path)), request_body = SatusehatTermInput,
    responses((status = 204), (status = 403, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn set_term(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Json(input): Json<SatusehatTermInput>,
) -> ApiResult<StatusCode> {
    followup::set_term(&app, &meta, &a.principal, facility_id, &input).await?;
    Ok(StatusCode::NO_CONTENT)
}
