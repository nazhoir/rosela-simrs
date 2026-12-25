// SPDX-License-Identifier: AGPL-3.0-or-later
//! The polyclinic queue for staff, and the queue display and kiosk
//! endpoints for paired devices.

use crate::error::{ApiError, ApiResult, ErrorBody};
use crate::extract::{Auth, DeviceAuth, Meta};
use axum::Json;
use axum::extract::{Path, Query, State};
use axum::response::sse::{Event, KeepAlive, Sse};
use futures_util::Stream;
use http::StatusCode;
use rosela_app::App;
use rosela_app::dto::{
    BoardUnit, CallNext, KioskIdentify, KioskPatient, KioskService, KioskTicket, KioskVisitRequest,
    List, QueueEntry, QueueQuery, Visit, VitalSigns, VitalSignsInput,
};
use rosela_app::events::Subscription;
use rosela_app::usecase::queue::{self as uc, Step};
use std::convert::Infallible;
use std::time::Duration;
use uuid::Uuid;

/// How often a stream checks that its session or device is still valid.
const CHECK_EVERY: Duration = Duration::from_secs(60);

/// What keeps a stream open: a staff session, or a device token with the
/// device as it was last read (its units decide which events it hears).
pub(crate) enum Holder {
    Session(Uuid),
    Device(String, Box<rosela_app::dto::DeviceSelf>),
}

pub(crate) struct StreamState {
    pub(crate) app: App,
    pub(crate) holder: Holder,
    pub(crate) subscription: Subscription,
}

async fn still_valid(app: &App, holder: &Holder) -> bool {
    match holder {
        Holder::Session(id) => app.sessions.alive(*id).await.unwrap_or(true),
        Holder::Device(token, _) => rosela_app::usecase::devices::authenticate(app, token)
            .await
            .is_ok(),
    }
}

/// What a device stream does with an event.
enum Pass {
    Send,
    Skip,
    /// This device was changed: read it again, then send the event.
    Reload,
}

fn pass_for_device(
    device: &rosela_app::dto::DeviceSelf,
    event: &rosela_app::events::Event,
) -> Pass {
    let id = |key: &str| {
        event
            .data
            .get(key)
            .and_then(|v| v.as_str())
            .and_then(|v| Uuid::parse_str(v).ok())
    };
    if event.name == "device.changed" {
        return if id("device_id") == Some(device.id) {
            Pass::Reload
        } else {
            Pass::Skip
        };
    }
    match id("unit_id") {
        Some(unit) if !device.serves(unit) => Pass::Skip,
        _ => Pass::Send,
    }
}

pub(crate) fn event_stream(state: StreamState) -> impl Stream<Item = Result<Event, Infallible>> {
    futures_util::stream::unfold(Some(state), |st| async move {
        let mut st = st?;
        loop {
            tokio::select! {
                next = st.subscription.next() => {
                    let event = next?;
                    if let Holder::Device(token, device) = &mut st.holder {
                        match pass_for_device(device, &event) {
                            Pass::Send => {}
                            Pass::Skip => continue,
                            Pass::Reload => {
                                match rosela_app::usecase::devices::authenticate(&st.app, token).await {
                                    Ok(fresh) => **device = fresh,
                                    Err(_) => {
                                        let end = Event::default().event("stream.ended").data("{}");
                                        return Some((Ok(end), None));
                                    }
                                }
                            }
                        }
                    }
                    let sse = Event::default().event(event.name).data(event.data.to_string());
                    return Some((Ok(sse), Some(st)));
                }
                () = tokio::time::sleep(CHECK_EVERY) => {
                    if !still_valid(&st.app, &st.holder).await {
                        let end = Event::default().event("stream.ended").data("{}");
                        return Some((Ok(end), None));
                    }
                }
            }
        }
    })
}

/// Today's queue of one polyclinic, in queue order
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/queue", operation_id = "listQueue", tag = "queue",
    params(("facility_id" = Uuid, Path), QueueQuery),
    responses((status = 200, body = List<QueueEntry>), (status = 403, body = ErrorBody)))]
pub async fn list(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Query(q): Query<QueueQuery>,
) -> ApiResult<Json<List<QueueEntry>>> {
    Ok(Json(List {
        items: uc::list(
            &app,
            &a.principal,
            facility_id,
            q.unit_id,
            q.practitioner_id,
        )
        .await?,
    }))
}

/// Live queue changes of the facility
///
/// `queue.changed` carries `unit_id`, `visit_id` and `status`: reload that
/// unit's queue. `queue.called` carries the number and initials of a call.
/// Events missed while disconnected are not repeated.
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/queue/events", operation_id = "queueEvents", tag = "queue",
    params(("facility_id" = Uuid, Path)),
    responses((status = 200, description = "Event stream", content_type = "text/event-stream"), (status = 403, body = ErrorBody)))]
pub async fn events(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
) -> Result<Sse<impl Stream<Item = Result<Event, Infallible>>>, ApiError> {
    let subscription = uc::subscribe_staff(&app, &a.principal, facility_id).await?;
    let state = StreamState {
        app,
        holder: Holder::Session(a.session.id),
        subscription,
    };
    Ok(
        Sse::new(event_stream(state))
            .keep_alive(KeepAlive::new().interval(Duration::from_secs(25))),
    )
}

/// Calls the next patient: the first ready for the doctor, else the first waiting
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/queue/call-next", operation_id = "callNext", tag = "queue",
    params(("facility_id" = Uuid, Path)), request_body = CallNext,
    responses((status = 200, body = Visit), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody)))]
pub async fn call_next(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Json(req): Json<CallNext>,
) -> ApiResult<Json<Visit>> {
    Ok(Json(
        uc::call_next(
            &app,
            &meta,
            &a.principal,
            facility_id,
            req.unit_id,
            req.practitioner_id,
        )
        .await?,
    ))
}

async fn step(
    app: App,
    meta: rosela_app::RequestMeta,
    a: Auth,
    facility_id: Uuid,
    visit_id: Uuid,
    s: Step,
) -> ApiResult<Json<Visit>> {
    Ok(Json(
        uc::step(&app, &meta, &a.principal, facility_id, visit_id, s).await?,
    ))
}

/// Calls the patient (again)
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/visits/{visit_id}/call", operation_id = "callVisit", tag = "queue",
    params(("facility_id" = Uuid, Path), ("visit_id" = Uuid, Path)),
    responses((status = 200, body = Visit), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn call(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, visit_id)): Path<(Uuid, Uuid)>,
) -> ApiResult<Json<Visit>> {
    step(app, meta, a, facility_id, visit_id, Step::Call).await
}

/// Skips a called patient who did not come; they can be called back later
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/visits/{visit_id}/skip", operation_id = "skipVisit", tag = "queue",
    params(("facility_id" = Uuid, Path), ("visit_id" = Uuid, Path)),
    responses((status = 200, body = Visit), (status = 404, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn skip(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, visit_id)): Path<(Uuid, Uuid)>,
) -> ApiResult<Json<Visit>> {
    step(app, meta, a, facility_id, visit_id, Step::Skip).await
}

/// The patient is with the doctor
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/visits/{visit_id}/start", operation_id = "startVisit", tag = "queue",
    params(("facility_id" = Uuid, Path), ("visit_id" = Uuid, Path)),
    responses((status = 200, body = Visit), (status = 404, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn start(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, visit_id)): Path<(Uuid, Uuid)>,
) -> ApiResult<Json<Visit>> {
    step(app, meta, a, facility_id, visit_id, Step::Start).await
}

/// The examination is finished
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/visits/{visit_id}/finish", operation_id = "finishVisit", tag = "queue",
    params(("facility_id" = Uuid, Path), ("visit_id" = Uuid, Path)),
    responses((status = 200, body = Visit), (status = 404, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn finish(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, visit_id)): Path<(Uuid, Uuid)>,
) -> ApiResult<Json<Visit>> {
    step(app, meta, a, facility_id, visit_id, Step::Finish).await
}

/// Vital signs of a visit, newest first
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/visits/{visit_id}/vitals", operation_id = "listVitals", tag = "queue",
    params(("facility_id" = Uuid, Path), ("visit_id" = Uuid, Path)),
    responses((status = 200, body = List<VitalSigns>), (status = 403, body = ErrorBody)))]
pub async fn list_vitals(
    State(app): State<App>,
    a: Auth,
    Path((facility_id, visit_id)): Path<(Uuid, Uuid)>,
) -> ApiResult<Json<List<VitalSigns>>> {
    Ok(Json(List {
        items: uc::list_vitals(&app, &a.principal, facility_id, visit_id).await?,
    }))
}

/// Records vital signs at triage; a waiting patient becomes ready
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/visits/{visit_id}/vitals", operation_id = "recordVitals", tag = "queue",
    params(("facility_id" = Uuid, Path), ("visit_id" = Uuid, Path)), request_body = VitalSignsInput,
    responses((status = 201, body = VitalSigns), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn record_vitals(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, visit_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<VitalSignsInput>,
) -> ApiResult<(StatusCode, Json<VitalSigns>)> {
    Ok((
        StatusCode::CREATED,
        Json(uc::record_vitals(&app, &meta, &a.principal, facility_id, visit_id, &req).await?),
    ))
}

// ----- devices -------------------------------------------------------------------

/// What the queue display shows now (numbers and initials only)
#[utoipa::path(get, path = "/api/v1/devices/display/board", operation_id = "displayBoard", tag = "devices",
    responses((status = 200, body = List<BoardUnit>), (status = 401, body = ErrorBody), (status = 403, body = ErrorBody)),
    security(("device" = [])))]
pub async fn board(State(app): State<App>, d: DeviceAuth) -> ApiResult<Json<List<BoardUnit>>> {
    Ok(Json(List {
        items: uc::board(&app, &d.0).await?,
    }))
}

/// Live calls for the queue display
///
/// `queue.called` carries `unit_name`, `queue_code` and `initials`; announce
/// it unless its `call_voice` is `workstation` (the unit's staff computers
/// say it). `queue.changed` means the board should be reloaded. Only events of
/// the units the display serves are sent. `device.changed` means an admin
/// changed this display's units or mode: read `/devices/me` again. The
/// stream sends `stream.ended` and closes when the device is revoked.
#[utoipa::path(get, path = "/api/v1/devices/display/events", operation_id = "displayEvents", tag = "devices",
    responses((status = 200, description = "Event stream", content_type = "text/event-stream"), (status = 401, body = ErrorBody)),
    security(("device" = [])))]
pub async fn display_events(
    State(app): State<App>,
    d: DeviceAuth,
    headers: http::HeaderMap,
) -> Result<Sse<impl Stream<Item = Result<Event, Infallible>>>, ApiError> {
    let subscription = uc::subscribe_display(&app, &d.0).await?;
    let token = headers
        .get(http::header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Device "))
        .unwrap_or_default()
        .trim()
        .to_owned();
    let state = StreamState {
        app,
        holder: Holder::Device(token, Box::new(d.0)),
        subscription,
    };
    Ok(
        Sse::new(event_stream(state))
            .keep_alive(KeepAlive::new().interval(Duration::from_secs(25))),
    )
}

/// Polyclinics with a doctor's schedule today
#[utoipa::path(get, path = "/api/v1/devices/kiosk/services", operation_id = "kioskServices", tag = "devices",
    responses((status = 200, body = List<KioskService>), (status = 401, body = ErrorBody), (status = 403, body = ErrorBody)),
    security(("device" = [])))]
pub async fn kiosk_services(
    State(app): State<App>,
    d: DeviceAuth,
) -> ApiResult<Json<List<KioskService>>> {
    Ok(Json(List {
        items: uc::kiosk_services(&app, &d.0).await?,
    }))
}

/// Checks a returning patient's record number or NIK with their birth date
#[utoipa::path(post, path = "/api/v1/devices/kiosk/identify", operation_id = "kioskIdentify", tag = "devices",
    request_body = KioskIdentify,
    responses((status = 200, body = KioskPatient), (status = 404, body = ErrorBody), (status = 429, body = ErrorBody)),
    security(("device" = [])))]
pub async fn kiosk_identify(
    State(app): State<App>,
    d: DeviceAuth,
    Json(req): Json<KioskIdentify>,
) -> ApiResult<Json<KioskPatient>> {
    Ok(Json(uc::kiosk_identify(&app, &d.0, &req).await?))
}

/// A returning patient takes a queue number
#[utoipa::path(post, path = "/api/v1/devices/kiosk/visits", operation_id = "kioskRegister", tag = "devices",
    request_body = KioskVisitRequest,
    responses((status = 201, body = KioskTicket), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody), (status = 429, body = ErrorBody)),
    security(("device" = [])))]
pub async fn kiosk_register(
    State(app): State<App>,
    Meta(meta): Meta,
    d: DeviceAuth,
    Json(req): Json<KioskVisitRequest>,
) -> ApiResult<(StatusCode, Json<KioskTicket>)> {
    Ok((
        StatusCode::CREATED,
        Json(uc::kiosk_register(&app, &meta, &d.0, &req).await?),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use rosela_app::dto::{DeviceKind, DeviceMode, DeviceSelf};
    use rosela_app::events::Event as AppEvent;

    fn display(units: Vec<Uuid>) -> DeviceSelf {
        DeviceSelf {
            id: Uuid::now_v7(),
            name: "Layar kasir".into(),
            kind: DeviceKind::QueueDisplay,
            mode: DeviceMode::DisplayVoice,
            unit_ids: units,
            facility_id: Uuid::now_v7(),
            facility_name: "RS Contoh".into(),
        }
    }

    #[test]
    fn a_display_hears_only_its_units_and_its_own_changes() {
        let (mine, other) = (Uuid::now_v7(), Uuid::now_v7());
        let d = display(vec![mine]);
        let called = |unit| AppEvent::queue_called(unit, "Poli", "P-001", "S. C.", "devices");
        assert!(matches!(pass_for_device(&d, &called(mine)), Pass::Send));
        assert!(matches!(pass_for_device(&d, &called(other)), Pass::Skip));
        assert!(matches!(
            pass_for_device(&d, &AppEvent::device_changed(d.id)),
            Pass::Reload
        ));
        assert!(matches!(
            pass_for_device(&d, &AppEvent::device_changed(Uuid::now_v7())),
            Pass::Skip
        ));
        // A display without units hears every unit.
        assert!(matches!(
            pass_for_device(&display(vec![]), &called(other)),
            Pass::Send
        ));
    }
}
