// SPDX-License-Identifier: AGPL-3.0-or-later
use crate::error::{ApiResult, ErrorBody};
use crate::extract::{Auth, Meta};
use axum::Json;
use axum::extract::{Path, State};
use rosela_app::App;
use rosela_app::dto::{TelemetryPreview, TelemetrySettingsInput, TelemetrySettingsView};
use rosela_app::usecase::telemetry as uc;
use uuid::Uuid;

#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/telemetry", operation_id = "getTelemetrySettings", tag = "telemetry",
    params(("facility_id" = Uuid, Path)), responses((status = 200, body = TelemetrySettingsView), (status = 403, body = ErrorBody)))]
pub async fn get_settings(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
) -> ApiResult<Json<TelemetrySettingsView>> {
    Ok(Json(
        uc::get_settings(&app, &a.principal, facility_id).await?,
    ))
}

#[utoipa::path(put, path = "/api/v1/facilities/{facility_id}/telemetry", operation_id = "updateTelemetrySettings", tag = "telemetry",
    params(("facility_id" = Uuid, Path)), request_body = TelemetrySettingsInput,
    responses((status = 200, body = TelemetrySettingsView), (status = 403, body = ErrorBody)))]
pub async fn update_settings(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Json(req): Json<TelemetrySettingsInput>,
) -> ApiResult<Json<TelemetrySettingsView>> {
    Ok(Json(
        uc::update_settings(&app, &meta, &a.principal, facility_id, &req).await?,
    ))
}

/// What the current settings would send ("Lihat contoh data").
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/telemetry/preview", operation_id = "previewTelemetry", tag = "telemetry",
    params(("facility_id" = Uuid, Path)), responses((status = 200, body = TelemetryPreview)))]
pub async fn preview(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
) -> ApiResult<Json<TelemetryPreview>> {
    Ok(Json(uc::preview(&app, &a.principal, facility_id).await?))
}
