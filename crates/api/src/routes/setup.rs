// SPDX-License-Identifier: AGPL-3.0-or-later
use crate::error::{ApiResult, ErrorBody};
use crate::extract::Meta;
use axum::extract::State;
use axum::routing::{get, post};
use axum::{Json, Router};
use http::StatusCode;
use rosela_app::App;
use rosela_app::dto::{SetupRequest, SetupStatus, TelemetryPreview, TelemetryPreviewRequest};
use rosela_app::usecase::setup;

pub fn routes() -> Router<App> {
    Router::new()
        .route("/setup/status", get(status))
        .route("/setup", post(initialize))
        .route("/setup/telemetry-preview", post(telemetry_preview))
}

#[utoipa::path(get, path = "/api/v1/setup/status", operation_id = "getSetupStatus", tag = "setup", responses((status = 200, body = SetupStatus)))]
pub async fn status(State(app): State<App>) -> ApiResult<Json<SetupStatus>> {
    Ok(Json(setup::status(&app).await?))
}

/// First-run wizard. Works only while no user exists, and only with the
/// setup token from the API log or configuration.
#[utoipa::path(post, path = "/api/v1/setup", operation_id = "runSetup", tag = "setup", request_body = SetupRequest,
    responses((status = 204), (status = 401, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn initialize(
    State(app): State<App>,
    Meta(meta): Meta,
    Json(req): Json<SetupRequest>,
) -> ApiResult<StatusCode> {
    setup::initialize(&app, &meta, &req).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// The exact data that the chosen options would send. Nothing is stored.
#[utoipa::path(post, path = "/api/v1/setup/telemetry-preview", operation_id = "previewSetupTelemetry", tag = "setup", request_body = TelemetryPreviewRequest,
    responses((status = 200, body = TelemetryPreview), (status = 401, body = ErrorBody)))]
pub async fn telemetry_preview(
    State(app): State<App>,
    Json(req): Json<TelemetryPreviewRequest>,
) -> ApiResult<Json<TelemetryPreview>> {
    Ok(Json(setup::preview_telemetry(&app, &req).await?))
}
