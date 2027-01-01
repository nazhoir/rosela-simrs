// SPDX-License-Identifier: AGPL-3.0-or-later
//! Attendance cards and attendance machines, for HR, for the station where
//! cards are scanned, and for the machines themselves.

use crate::error::{ApiError, ApiResult, ErrorBody};
use crate::extract::{Auth, DeviceAuth, Meta};
use axum::body::Body;
use axum::extract::{Path, Query, State};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post, put};
use axum::{Json, Router};
use futures_util::StreamExt;
use http::{StatusCode, header};
use rosela_app::App;
use rosela_app::dto::{
    CardScan, CardScanned, ClockCardInput, ClockIdentity, ClockLogInput, ClockLogRead,
    ClockMachine, ClockMachineInput, ClockPinInput, ClockPunch, ClockPunchQuery, List, UnknownPin,
};
use rosela_app::usecase::clock as uc;
use serde::Deserialize;
use uuid::Uuid;

pub fn routes() -> Router<App> {
    Router::new()
        .route("/facilities/{facility_id}/hr/clock/staff", get(identities))
        .route(
            "/facilities/{facility_id}/hr/clock/staff/{employee_id}/pin",
            put(save_pin),
        )
        .route(
            "/facilities/{facility_id}/hr/clock/staff/{employee_id}/card",
            post(save_card),
        )
        .route(
            "/facilities/{facility_id}/hr/clock/machines",
            get(machines).post(add_machine),
        )
        .route(
            "/facilities/{facility_id}/hr/clock/machines/{machine_id}",
            put(save_machine),
        )
        .route(
            "/facilities/{facility_id}/hr/clock/machines/{machine_id}/log",
            post(import_log),
        )
        .route("/facilities/{facility_id}/hr/clock/punches", get(punches))
        .route(
            "/facilities/{facility_id}/hr/clock/unknown-pins",
            get(unknown_pins),
        )
        .route("/devices/attendance/scan", post(scan))
}

/// Cards and machine numbers of the staff
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/hr/clock/staff", operation_id = "listClockIdentities", tag = "hr",
    params(("facility_id" = Uuid, Path)),
    responses((status = 200, body = List<ClockIdentity>), (status = 403, body = ErrorBody)))]
pub async fn identities(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
) -> ApiResult<Json<List<ClockIdentity>>> {
    Ok(Json(List {
        items: uc::identities(&app, &a.principal, facility_id).await?,
    }))
}

/// Sets the number of an employee in the attendance machines
#[utoipa::path(put, path = "/api/v1/facilities/{facility_id}/hr/clock/staff/{employee_id}/pin", operation_id = "updateClockPin", tag = "hr",
    params(("facility_id" = Uuid, Path), ("employee_id" = Uuid, Path)), request_body = ClockPinInput,
    responses((status = 200, body = ClockIdentity), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn save_pin(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, employee_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<ClockPinInput>,
) -> ApiResult<Json<ClockIdentity>> {
    Ok(Json(
        uc::save_pin(&app, &meta, &a.principal, facility_id, employee_id, &req).await?,
    ))
}

/// Issues a new attendance card, or ends the one there is
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/hr/clock/staff/{employee_id}/card", operation_id = "updateClockCard", tag = "hr",
    params(("facility_id" = Uuid, Path), ("employee_id" = Uuid, Path)), request_body = ClockCardInput,
    responses((status = 200, body = ClockIdentity), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn save_card(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, employee_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<ClockCardInput>,
) -> ApiResult<Json<ClockIdentity>> {
    Ok(Json(
        uc::save_card(&app, &meta, &a.principal, facility_id, employee_id, &req).await?,
    ))
}

/// Attendance machines
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/hr/clock/machines", operation_id = "listClockMachines", tag = "hr",
    params(("facility_id" = Uuid, Path)),
    responses((status = 200, body = List<ClockMachine>), (status = 403, body = ErrorBody)))]
pub async fn machines(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
) -> ApiResult<Json<List<ClockMachine>>> {
    Ok(Json(List {
        items: uc::machines(&app, &a.principal, facility_id).await?,
    }))
}

/// Registers an attendance machine
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/hr/clock/machines", operation_id = "createClockMachine", tag = "hr",
    params(("facility_id" = Uuid, Path)), request_body = ClockMachineInput,
    responses((status = 201, body = ClockMachine), (status = 403, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn add_machine(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Json(req): Json<ClockMachineInput>,
) -> ApiResult<(StatusCode, Json<ClockMachine>)> {
    Ok((
        StatusCode::CREATED,
        Json(uc::add_machine(&app, &meta, &a.principal, facility_id, &req).await?),
    ))
}

/// Changes an attendance machine
#[utoipa::path(put, path = "/api/v1/facilities/{facility_id}/hr/clock/machines/{machine_id}", operation_id = "updateClockMachine", tag = "hr",
    params(("facility_id" = Uuid, Path), ("machine_id" = Uuid, Path)), request_body = ClockMachineInput,
    responses((status = 200, body = ClockMachine), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn save_machine(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, machine_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<ClockMachineInput>,
) -> ApiResult<Json<ClockMachine>> {
    Ok(Json(
        uc::save_machine(&app, &meta, &a.principal, facility_id, machine_id, &req).await?,
    ))
}

/// Reads an attendance log taken from a machine
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/hr/clock/machines/{machine_id}/log", operation_id = "importClockLog", tag = "hr",
    params(("facility_id" = Uuid, Path), ("machine_id" = Uuid, Path)), request_body = ClockLogInput,
    responses((status = 200, body = ClockLogRead), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn import_log(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, machine_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<ClockLogInput>,
) -> ApiResult<Json<ClockLogRead>> {
    Ok(Json(
        uc::import_log(&app, &meta, &a.principal, facility_id, machine_id, &req).await?,
    ))
}

/// Scans of cards and machines
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/hr/clock/punches", operation_id = "listClockPunches", tag = "hr",
    params(("facility_id" = Uuid, Path), ClockPunchQuery),
    responses((status = 200, body = List<ClockPunch>), (status = 403, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn punches(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Query(q): Query<ClockPunchQuery>,
) -> ApiResult<Json<List<ClockPunch>>> {
    Ok(Json(List {
        items: uc::punches(&app, &a.principal, facility_id, &q).await?,
    }))
}

/// Numbers machines sent that belong to nobody
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/hr/clock/unknown-pins", operation_id = "listUnknownClockPins", tag = "hr",
    params(("facility_id" = Uuid, Path)),
    responses((status = 200, body = List<UnknownPin>), (status = 403, body = ErrorBody)))]
pub async fn unknown_pins(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
) -> ApiResult<Json<List<UnknownPin>>> {
    Ok(Json(List {
        items: uc::unknown_pins(&app, &a.principal, facility_id).await?,
    }))
}

/// A card scanned at a paired attendance station
#[utoipa::path(post, path = "/api/v1/devices/attendance/scan", operation_id = "stationScan", tag = "devices",
    request_body = CardScan,
    responses((status = 200, body = CardScanned), (status = 401, body = ErrorBody), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody)),
    security(("device" = [])))]
pub async fn scan(
    State(app): State<App>,
    DeviceAuth(d): DeviceAuth,
    Json(req): Json<CardScan>,
) -> ApiResult<Json<CardScanned>> {
    Ok(Json(uc::scan_card(&app, &d, &req.code).await?))
}

// ----- the machines themselves ------------------------------------------------------
//
// Many attendance machines push what they record over plain HTTP, in a
// format of their own that other makers copied. They ask for settings, post
// tables of text and ask for commands. The serial number is all they say
// about who they are. Not part of the API: no JSON and not in OpenAPI.

/// More than this in one post is not an attendance log.
const MAX_LOG: usize = 2 * 1024 * 1024;

pub fn machine_routes() -> Router<App> {
    Router::new()
        .route("/cdata", get(greet).post(receive))
        .route("/cdata.aspx", get(greet).post(receive))
        .route("/getrequest", get(ask))
        .route("/getrequest.aspx", get(ask))
        .route("/devicecmd", post(ignore))
        .route("/devicecmd.aspx", post(ignore))
        .route("/ping", get(ask))
}

#[derive(Debug, Deserialize)]
pub struct MachineQuery {
    #[serde(rename = "SN", default)]
    sn: String,
    #[serde(default)]
    table: String,
    #[serde(rename = "Stamp")]
    stamp: Option<String>,
}

fn text(status: StatusCode, body: String) -> Response {
    let plain = [(header::CONTENT_TYPE, "text/plain; charset=utf-8")];
    (status, plain, body).into_response()
}

fn stranger() -> Response {
    text(StatusCode::FORBIDDEN, "ERROR: unknown device".into())
}

/// First contact: asks the machine for attendance records alone, as they
/// happen, from where it stopped.
async fn greet(
    State(app): State<App>,
    Meta(meta): Meta,
    Query(q): Query<MachineQuery>,
) -> Result<Response, ApiError> {
    let Some(m) = uc::known_machine(&app, &meta, &q.sn).await? else {
        return Ok(stranger());
    };
    let stamp = m.last_stamp.as_deref().unwrap_or("0");
    let zone = uc::machine_offset(&app, &m).await?;
    let lines = [
        format!("GET OPTION FROM: {}", m.serial_number),
        format!("Stamp={stamp}"),
        format!("ATTLOGStamp={stamp}"),
        "OpStamp=9999".into(),
        "OPERLOGStamp=9999".into(),
        "PhotoStamp=9999".into(),
        "ATTPHOTOStamp=9999".into(),
        "ErrorDelay=60".into(),
        "Delay=30".into(),
        "TransTimes=00:00;14:05".into(),
        "TransInterval=1".into(),
        "TransFlag=1000000000".into(),
        format!("TimeZone={zone}"),
        "Realtime=1".into(),
        "Encrypt=0".into(),
    ];
    Ok(text(StatusCode::OK, lines.join("\n") + "\n"))
}

/// Attendance records are read. Everything else, such as fingerprints, faces,
/// photos and names, is thrown away as it comes in: a machine that is not
/// told OK sends it forever.
async fn receive(
    State(app): State<App>,
    Meta(meta): Meta,
    Query(q): Query<MachineQuery>,
    body: Body,
) -> Result<Response, ApiError> {
    let Some(m) = uc::known_machine(&app, &meta, &q.sn).await? else {
        return Ok(stranger());
    };
    if !q.table.eq_ignore_ascii_case("ATTLOG") {
        discard(body).await;
        return Ok(text(StatusCode::OK, "OK".into()));
    }
    let Ok(bytes) = axum::body::to_bytes(body, MAX_LOG).await else {
        return Ok(text(
            StatusCode::PAYLOAD_TOO_LARGE,
            "ERROR: too large".into(),
        ));
    };
    let log = String::from_utf8_lossy(&bytes);
    let lines = uc::receive_log(&app, &m, q.stamp.as_deref(), &log).await?;
    Ok(text(StatusCode::OK, format!("OK: {lines}")))
}

/// Rosela never sends a machine a command.
async fn ask(
    State(app): State<App>,
    Meta(meta): Meta,
    Query(q): Query<MachineQuery>,
) -> Result<Response, ApiError> {
    let Some(m) = uc::known_machine(&app, &meta, &q.sn).await? else {
        return Ok(stranger());
    };
    uc::settle_some(&app, &m).await?;
    Ok(text(StatusCode::OK, "OK".into()))
}

async fn ignore(
    State(app): State<App>,
    Meta(meta): Meta,
    Query(q): Query<MachineQuery>,
    body: Body,
) -> Result<Response, ApiError> {
    if uc::known_machine(&app, &meta, &q.sn).await?.is_none() {
        return Ok(stranger());
    }
    discard(body).await;
    Ok(text(StatusCode::OK, "OK".into()))
}

/// Reads a body to its end without keeping any of it.
async fn discard(body: Body) {
    let mut parts = body.into_data_stream();
    while let Some(Ok(_)) = parts.next().await {}
}
