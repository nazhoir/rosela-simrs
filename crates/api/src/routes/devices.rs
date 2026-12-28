// SPDX-License-Identifier: AGPL-3.0-or-later
//! Kiosk and queue display devices: managed by admins, paired with a
//! one-time code, then signed in with their own device token.

use crate::error::{ApiResult, ErrorBody};
use crate::extract::{Auth, DeviceAuth, Meta};
use axum::extract::{Path, State};
use axum::routing::{delete, get, post, put};
use axum::{Json, Router};
use http::StatusCode;
use rosela_app::App;
use rosela_app::dto::{
    Device, DevicePaired, DevicePairing, DevicePlacement, DeviceSelf, List, NewDevice, PairRequest,
};
use rosela_app::usecase::devices as uc;
use uuid::Uuid;

pub fn routes() -> Router<App> {
    Router::new()
        .route("/facilities/{facility_id}/devices", get(list).post(create))
        .route(
            "/facilities/{facility_id}/devices/{device_id}",
            delete(revoke),
        )
        .route(
            "/facilities/{facility_id}/devices/{device_id}/pairing-code",
            post(renew),
        )
        .route(
            "/facilities/{facility_id}/devices/{device_id}/placement",
            put(place),
        )
        .route("/devices/pair", post(pair))
        .route("/devices/me", get(me))
}

#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/devices", operation_id = "listDevices", tag = "devices",
    params(("facility_id" = Uuid, Path)), responses((status = 200, body = List<Device>), (status = 403, body = ErrorBody)))]
pub async fn list(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
) -> ApiResult<Json<List<Device>>> {
    Ok(Json(List {
        items: uc::list(&app, &a.principal, facility_id).await?,
    }))
}

/// Adds a device and returns its one-time pairing code
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/devices", operation_id = "createDevice", tag = "devices",
    params(("facility_id" = Uuid, Path)), request_body = NewDevice,
    responses((status = 201, body = DevicePairing), (status = 403, body = ErrorBody)))]
pub async fn create(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Json(req): Json<NewDevice>,
) -> ApiResult<(StatusCode, Json<DevicePairing>)> {
    Ok((
        StatusCode::CREATED,
        Json(uc::create(&app, &meta, &a.principal, facility_id, &req).await?),
    ))
}

/// A new pairing code; the device's current token stops working
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/devices/{device_id}/pairing-code", operation_id = "renewDevicePairing", tag = "devices",
    params(("facility_id" = Uuid, Path), ("device_id" = Uuid, Path)),
    responses((status = 200, body = DevicePairing), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody)))]
pub async fn renew(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, device_id)): Path<(Uuid, Uuid)>,
) -> ApiResult<Json<DevicePairing>> {
    Ok(Json(
        uc::renew(&app, &meta, &a.principal, facility_id, device_id).await?,
    ))
}

/// Sets the units a device serves and, for a queue display, its mode
#[utoipa::path(put, path = "/api/v1/facilities/{facility_id}/devices/{device_id}/placement", operation_id = "placeDevice", tag = "devices",
    params(("facility_id" = Uuid, Path), ("device_id" = Uuid, Path)), request_body = DevicePlacement,
    responses((status = 200, body = Device), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn place(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, device_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<DevicePlacement>,
) -> ApiResult<Json<Device>> {
    Ok(Json(
        uc::place(&app, &meta, &a.principal, facility_id, device_id, &req).await?,
    ))
}

/// Signs the device out for good
#[utoipa::path(delete, path = "/api/v1/facilities/{facility_id}/devices/{device_id}", operation_id = "revokeDevice", tag = "devices",
    params(("facility_id" = Uuid, Path), ("device_id" = Uuid, Path)),
    responses((status = 204), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody)))]
pub async fn revoke(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, device_id)): Path<(Uuid, Uuid)>,
) -> ApiResult<StatusCode> {
    uc::revoke(&app, &meta, &a.principal, facility_id, device_id).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Called by the device: exchanges the pairing code for a device token
#[utoipa::path(post, path = "/api/v1/devices/pair", operation_id = "pairDevice", tag = "devices", request_body = PairRequest,
    responses((status = 200, body = DevicePaired), (status = 422, body = ErrorBody), (status = 429, body = ErrorBody)))]
pub async fn pair(
    State(app): State<App>,
    Meta(meta): Meta,
    Json(req): Json<PairRequest>,
) -> ApiResult<Json<DevicePaired>> {
    Ok(Json(uc::pair(&app, &meta, &req.pairing_code).await?))
}

/// Called by the device: who it is, which facility and units it serves and its mode
#[utoipa::path(get, path = "/api/v1/devices/me", operation_id = "deviceSelf", tag = "devices",
    responses((status = 200, body = DeviceSelf), (status = 401, body = ErrorBody)))]
pub async fn me(DeviceAuth(device): DeviceAuth) -> Json<DeviceSelf> {
    Json(device)
}
