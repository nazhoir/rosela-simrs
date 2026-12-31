// SPDX-License-Identifier: AGPL-3.0-or-later
//! The Mobile JKN online queue: its settings, and the web service Mobile
//! JKN calls. The web service signs in with its own user name and password
//! (headers `x-username`, `x-password`, then `x-token`), not a Rosela
//! session, and answers in BPJS's envelope: `metadata` with `code` 200,
//! 201 or 202 and a `message`, and `response`.

use crate::error::{ApiResult, ErrorBody};
use crate::extract::{Auth, Meta};
use axum::extract::{Path, State};
use axum::routing::{get, post};
use axum::{Json, Router};
use http::HeaderMap;
use rosela_app::App;
use rosela_app::dto::{
    AntreanSettings, AntreanSettingsInput, JknBookRequest, JknBookingRequest, JknStatusRequest,
};
use rosela_app::usecase::jkn::{self as uc, WsReply};
use serde_json::{Value, json};
use uuid::Uuid;

pub fn routes() -> Router<App> {
    Router::new()
        .route(
            "/facilities/{facility_id}/bpjs/antrean",
            get(settings).put(save_settings),
        )
        .route("/jkn/{facility_id}/token", get(token))
        .route("/jkn/{facility_id}/antrean/status", post(status))
        .route("/jkn/{facility_id}/antrean", post(book))
        .route("/jkn/{facility_id}/antrean/sisa", post(remaining))
        .route("/jkn/{facility_id}/antrean/batal", post(cancel))
        .route("/jkn/{facility_id}/antrean/checkin", post(checkin))
}

#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/bpjs/antrean", operation_id = "getAntreanSettings", tag = "bpjs",
    params(("facility_id" = Uuid, Path)),
    responses((status = 200, body = AntreanSettings), (status = 403, body = ErrorBody)))]
pub async fn settings(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
) -> ApiResult<Json<AntreanSettings>> {
    Ok(Json(uc::settings(&app, &a.principal, facility_id).await?))
}

/// Saves the Mobile JKN queue settings; the user key and password are kept when left empty
#[utoipa::path(put, path = "/api/v1/facilities/{facility_id}/bpjs/antrean", operation_id = "saveAntreanSettings", tag = "bpjs",
    params(("facility_id" = Uuid, Path)), request_body = AntreanSettingsInput,
    responses((status = 200, body = AntreanSettings), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn save_settings(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Json(req): Json<AntreanSettingsInput>,
) -> ApiResult<Json<AntreanSettings>> {
    Ok(Json(
        uc::save_settings(&app, &meta, &a.principal, facility_id, &req).await?,
    ))
}

fn reply(r: WsReply) -> Json<Value> {
    let mut body = json!({ "metadata": { "message": r.message, "code": r.code } });
    if let Some(response) = r.response {
        body["response"] = response;
    }
    Json(body)
}

fn header<'a>(h: &'a HeaderMap, name: &str) -> &'a str {
    h.get(name)
        .and_then(|v| v.to_str().ok())
        .unwrap_or_default()
}

fn signed_in(app: &App, facility: Uuid, h: &HeaderMap) -> Result<(), Json<Value>> {
    uc::ws_check(app, facility, header(h, "x-username"), header(h, "x-token")).map_err(reply)
}

/// The token Mobile JKN signs its calls with, valid for an hour.
pub async fn token(
    State(app): State<App>,
    Meta(meta): Meta,
    Path(facility_id): Path<Uuid>,
    headers: HeaderMap,
) -> Json<Value> {
    reply(
        uc::ws_token(
            &app,
            &meta,
            facility_id,
            header(&headers, "x-username"),
            header(&headers, "x-password"),
        )
        .await,
    )
}

pub async fn status(
    State(app): State<App>,
    Path(facility_id): Path<Uuid>,
    headers: HeaderMap,
    Json(req): Json<JknStatusRequest>,
) -> Json<Value> {
    match signed_in(&app, facility_id, &headers) {
        Ok(()) => reply(uc::ws_status(&app, facility_id, &req).await),
        Err(r) => r,
    }
}

pub async fn book(
    State(app): State<App>,
    Path(facility_id): Path<Uuid>,
    headers: HeaderMap,
    Json(req): Json<JknBookRequest>,
) -> Json<Value> {
    match signed_in(&app, facility_id, &headers) {
        Ok(()) => reply(uc::ws_book(&app, facility_id, &req).await),
        Err(r) => r,
    }
}

pub async fn remaining(
    State(app): State<App>,
    Path(facility_id): Path<Uuid>,
    headers: HeaderMap,
    Json(req): Json<JknBookingRequest>,
) -> Json<Value> {
    match signed_in(&app, facility_id, &headers) {
        Ok(()) => reply(uc::ws_remaining(&app, facility_id, &req).await),
        Err(r) => r,
    }
}

pub async fn cancel(
    State(app): State<App>,
    Path(facility_id): Path<Uuid>,
    headers: HeaderMap,
    Json(req): Json<JknBookingRequest>,
) -> Json<Value> {
    match signed_in(&app, facility_id, &headers) {
        Ok(()) => reply(uc::ws_cancel(&app, facility_id, &req).await),
        Err(r) => r,
    }
}

pub async fn checkin(
    State(app): State<App>,
    Path(facility_id): Path<Uuid>,
    headers: HeaderMap,
    Json(req): Json<JknBookingRequest>,
) -> Json<Value> {
    match signed_in(&app, facility_id, &headers) {
        Ok(()) => reply(uc::ws_checkin(&app, facility_id, &req).await),
        Err(r) => r,
    }
}
