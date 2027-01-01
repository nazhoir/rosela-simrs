// SPDX-License-Identifier: AGPL-3.0-or-later
use crate::error::{ApiResult, ErrorBody};
use crate::extract::{Auth, Meta};
use axum::extract::State;
use axum::routing::{get, post};
use axum::{Json, Router};
use rosela_app::App;
use rosela_app::dto::{StartUpdate, SystemUpdate, UpdateNotice};
use rosela_app::usecase::system_update as uc;

pub fn routes() -> Router<App> {
    Router::new()
        .route("/system/update", get(status))
        .route("/system/update/check", post(check))
        .route("/system/update/start", post(start))
        .route("/system/update/cancel", post(cancel))
        .route("/system/update/notice", get(notice))
}

/// The installed version, the newer release found by the last check, and the
/// running or last update
#[utoipa::path(get, path = "/api/v1/system/update", operation_id = "getSystemUpdate", tag = "system",
    responses((status = 200, body = SystemUpdate), (status = 403, body = ErrorBody), (status = 409, body = ErrorBody)))]
pub async fn status(State(app): State<App>, a: Auth) -> ApiResult<Json<SystemUpdate>> {
    Ok(Json(uc::status(&app, &a.principal).await?))
}

/// Looks for a newer release
#[utoipa::path(post, path = "/api/v1/system/update/check", operation_id = "checkSystemUpdate", tag = "system",
    responses((status = 200, body = SystemUpdate), (status = 403, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn check(State(app): State<App>, a: Auth) -> ApiResult<Json<SystemUpdate>> {
    Ok(Json(uc::check(&app, &a.principal).await?))
}

/// Updates the whole installation to the offered release
#[utoipa::path(post, path = "/api/v1/system/update/start", operation_id = "startSystemUpdate", tag = "system",
    request_body = StartUpdate,
    responses((status = 200, body = SystemUpdate), (status = 403, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn start(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Json(req): Json<StartUpdate>,
) -> ApiResult<Json<SystemUpdate>> {
    Ok(Json(
        uc::start(&app, &meta, &a.principal, &req.version, req.delay_minutes).await?,
    ))
}

/// Calls off an update that has not stopped the server yet
#[utoipa::path(post, path = "/api/v1/system/update/cancel", operation_id = "cancelSystemUpdate", tag = "system",
    responses((status = 200, body = SystemUpdate), (status = 403, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn cancel(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
) -> ApiResult<Json<SystemUpdate>> {
    Ok(Json(uc::cancel(&app, &meta, &a.principal).await?))
}

/// When the server will stop for an update; null when none is planned
#[utoipa::path(get, path = "/api/v1/system/update/notice", operation_id = "getUpdateNotice", tag = "system",
    responses((status = 200, body = Option<UpdateNotice>), (status = 401, body = ErrorBody)))]
pub async fn notice(State(app): State<App>, _a: Auth) -> Json<Option<UpdateNotice>> {
    Json(uc::notice(&app).await)
}
