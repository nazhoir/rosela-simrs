// SPDX-License-Identifier: AGPL-3.0-or-later
//! Bed availability: BPJS Aplicares settings and rooms, counts per care
//! class for staff and for the lobby display.

use crate::error::{ApiResult, ErrorBody};
use crate::extract::{Auth, DeviceAuth, Meta};
use axum::extract::{Path, State};
use axum::routing::{get, post};
use axum::{Json, Router};
use rosela_app::App;
use rosela_app::dto::{
    AplicaresRoom, AplicaresSettings, AplicaresSettingsInput, BedAvailability, List,
};
use rosela_app::usecase::aplicares as uc;
use uuid::Uuid;

pub fn routes() -> Router<App> {
    Router::new()
        .route("/devices/display/beds", get(display))
        .route(
            "/facilities/{facility_id}/inpatient/availability",
            get(availability),
        )
        .route(
            "/facilities/{facility_id}/bpjs/aplicares",
            get(settings).put(save_settings),
        )
        .route("/facilities/{facility_id}/bpjs/aplicares/rooms", get(rooms))
        .route(
            "/facilities/{facility_id}/bpjs/aplicares/send",
            post(send_all),
        )
}

#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/bpjs/aplicares", operation_id = "getAplicaresSettings", tag = "bpjs",
    params(("facility_id" = Uuid, Path)),
    responses((status = 200, body = AplicaresSettings), (status = 403, body = ErrorBody)))]
pub async fn settings(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
) -> ApiResult<Json<AplicaresSettings>> {
    Ok(Json(uc::settings(&app, &a.principal, facility_id).await?))
}

/// Turns bed availability for BPJS on or off and sets the class codes
#[utoipa::path(put, path = "/api/v1/facilities/{facility_id}/bpjs/aplicares", operation_id = "saveAplicaresSettings", tag = "bpjs",
    params(("facility_id" = Uuid, Path)), request_body = AplicaresSettingsInput,
    responses((status = 200, body = AplicaresSettings), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn save_settings(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Json(req): Json<AplicaresSettingsInput>,
) -> ApiResult<Json<AplicaresSettings>> {
    Ok(Json(
        uc::save_settings(&app, &meta, &a.principal, facility_id, &req).await?,
    ))
}

/// Every room with what BPJS was last told
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/bpjs/aplicares/rooms", operation_id = "listAplicaresRooms", tag = "bpjs",
    params(("facility_id" = Uuid, Path)),
    responses((status = 200, body = List<AplicaresRoom>), (status = 403, body = ErrorBody)))]
pub async fn rooms(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
) -> ApiResult<Json<List<AplicaresRoom>>> {
    Ok(Json(List {
        items: uc::rooms(&app, &a.principal, facility_id).await?,
    }))
}

/// Sends every room to BPJS again
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/bpjs/aplicares/send", operation_id = "sendAplicaresRooms", tag = "bpjs",
    params(("facility_id" = Uuid, Path)),
    responses((status = 200, body = List<AplicaresRoom>), (status = 409, body = ErrorBody)))]
pub async fn send_all(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path(facility_id): Path<Uuid>,
) -> ApiResult<Json<List<AplicaresRoom>>> {
    Ok(Json(List {
        items: uc::send_all(&app, &meta, &a.principal, facility_id).await?,
    }))
}

/// Beds per care class: capacity, free and occupied
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/inpatient/availability", operation_id = "bedAvailability", tag = "inpatient",
    params(("facility_id" = Uuid, Path)),
    responses((status = 200, body = List<BedAvailability>), (status = 403, body = ErrorBody)))]
pub async fn availability(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
) -> ApiResult<Json<List<BedAvailability>>> {
    Ok(Json(List {
        items: uc::availability(&app, &a.principal, facility_id).await?,
    }))
}

/// Beds per care class for the lobby display (counts only)
#[utoipa::path(get, path = "/api/v1/devices/display/beds", operation_id = "displayBeds", tag = "devices",
    responses((status = 200, body = List<BedAvailability>), (status = 401, body = ErrorBody), (status = 403, body = ErrorBody)),
    security(("device" = [])))]
pub async fn display(
    State(app): State<App>,
    d: DeviceAuth,
) -> ApiResult<Json<List<BedAvailability>>> {
    Ok(Json(List {
        items: uc::display(&app, &d.0).await?,
    }))
}
