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
    ConnectionCheck, List, LocationInput, SatusehatLocation, SatusehatSettings,
    SatusehatSettingsInput, Submission, SubmissionQuery,
};
use rosela_app::usecase::satusehat as uc;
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
