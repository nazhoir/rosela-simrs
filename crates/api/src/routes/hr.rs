// SPDX-License-Identifier: AGPL-3.0-or-later
//! Human resources: shifts, the duty roster, attendance and leave.

use crate::error::{ApiResult, ErrorBody};
use crate::extract::{Auth, Meta};
use axum::extract::{Path, Query, State};
use axum::routing::{get, post, put};
use axum::{Json, Router};
use rosela_app::App;
use rosela_app::dto::{
    Attendance, AttendanceCorrection, AttendanceRecap, ClockInput, DayRangeQuery, HrSettings,
    Leave, LeaveDecision, LeaveInput, LeaveQuery, List, MyAttendance, RecapQuery, Roster,
    RosterInput, Shift, ShiftInput,
};
use rosela_app::usecase::hr as uc;
use uuid::Uuid;

pub fn routes() -> Router<App> {
    Router::new()
        .route(
            "/facilities/{facility_id}/hr/settings",
            get(settings).put(save_settings),
        )
        .route(
            "/facilities/{facility_id}/hr/shifts",
            get(shifts).post(create_shift),
        )
        .route(
            "/facilities/{facility_id}/hr/shifts/{shift_id}",
            put(update_shift),
        )
        .route(
            "/facilities/{facility_id}/hr/roster",
            get(roster).put(set_roster),
        )
        .route("/facilities/{facility_id}/hr/me", get(me))
        .route("/facilities/{facility_id}/hr/me/clock-in", post(clock_in))
        .route("/facilities/{facility_id}/hr/me/clock-out", post(clock_out))
        .route("/facilities/{facility_id}/hr/me/leave", post(request_leave))
        .route(
            "/facilities/{facility_id}/hr/me/leave/{leave_id}/cancel",
            post(cancel_leave),
        )
        .route("/facilities/{facility_id}/hr/attendance", get(attendance))
        .route(
            "/facilities/{facility_id}/hr/attendance/{attendance_id}",
            put(correct),
        )
        .route("/facilities/{facility_id}/hr/leave", get(leaves))
        .route(
            "/facilities/{facility_id}/hr/leave/{leave_id}/decide",
            post(decide_leave),
        )
        .route("/facilities/{facility_id}/hr/recap", get(recap))
}

#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/hr/settings", operation_id = "getHrSettings", tag = "hr",
    params(("facility_id" = Uuid, Path)),
    responses((status = 200, body = HrSettings), (status = 403, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn settings(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
) -> ApiResult<Json<HrSettings>> {
    Ok(Json(uc::settings(&app, &a.principal, facility_id).await?))
}

#[utoipa::path(put, path = "/api/v1/facilities/{facility_id}/hr/settings", operation_id = "saveHrSettings", tag = "hr",
    params(("facility_id" = Uuid, Path)), request_body = HrSettings,
    responses((status = 200, body = HrSettings), (status = 403, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn save_settings(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Json(req): Json<HrSettings>,
) -> ApiResult<Json<HrSettings>> {
    Ok(Json(
        uc::save_settings(&app, &meta, &a.principal, facility_id, &req).await?,
    ))
}

#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/hr/shifts", operation_id = "listShifts", tag = "hr",
    params(("facility_id" = Uuid, Path)),
    responses((status = 200, body = List<Shift>), (status = 403, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn shifts(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
) -> ApiResult<Json<List<Shift>>> {
    Ok(Json(List {
        items: uc::shifts(&app, &a.principal, facility_id).await?,
    }))
}

#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/hr/shifts", operation_id = "createShift", tag = "hr",
    params(("facility_id" = Uuid, Path)), request_body = ShiftInput,
    responses((status = 200, body = Shift), (status = 403, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn create_shift(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Json(req): Json<ShiftInput>,
) -> ApiResult<Json<Shift>> {
    Ok(Json(
        uc::save_shift(&app, &meta, &a.principal, facility_id, None, &req).await?,
    ))
}

#[utoipa::path(put, path = "/api/v1/facilities/{facility_id}/hr/shifts/{shift_id}", operation_id = "updateShift", tag = "hr",
    params(("facility_id" = Uuid, Path), ("shift_id" = Uuid, Path)), request_body = ShiftInput,
    responses((status = 200, body = Shift), (status = 403, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn update_shift(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, id)): Path<(Uuid, Uuid)>,
    Json(req): Json<ShiftInput>,
) -> ApiResult<Json<Shift>> {
    Ok(Json(
        uc::save_shift(&app, &meta, &a.principal, facility_id, Some(id), &req).await?,
    ))
}

/// The duty roster of a period with the approved leave in it
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/hr/roster", operation_id = "getRoster", tag = "hr",
    params(("facility_id" = Uuid, Path), DayRangeQuery),
    responses((status = 200, body = Roster), (status = 403, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn roster(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Query(q): Query<DayRangeQuery>,
) -> ApiResult<Json<Roster>> {
    Ok(Json(uc::roster(&app, &a.principal, facility_id, &q).await?))
}

/// Sets or clears roster entries
#[utoipa::path(put, path = "/api/v1/facilities/{facility_id}/hr/roster", operation_id = "setRoster", tag = "hr",
    params(("facility_id" = Uuid, Path)), request_body = RosterInput,
    responses((status = 200, body = Roster), (status = 403, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn set_roster(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Json(req): Json<RosterInput>,
) -> ApiResult<Json<Roster>> {
    uc::set_roster(&app, &meta, &a.principal, facility_id, &req).await?;
    let from = req.entries.iter().map(|e| e.day).min();
    let to = req.entries.iter().map(|e| e.day).max();
    let q = DayRangeQuery {
        from,
        to,
        employee_id: None,
    };
    Ok(Json(uc::roster(&app, &a.principal, facility_id, &q).await?))
}

/// The signed-in employee's shift, attendance and leave
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/hr/me", operation_id = "myAttendance", tag = "hr",
    params(("facility_id" = Uuid, Path)),
    responses((status = 200, body = MyAttendance), (status = 403, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn me(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
) -> ApiResult<Json<MyAttendance>> {
    Ok(Json(
        uc::my_attendance(&app, &a.principal, facility_id).await?,
    ))
}

#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/hr/me/clock-in", operation_id = "clockIn", tag = "hr",
    params(("facility_id" = Uuid, Path)), request_body = ClockInput,
    responses((status = 200, body = Attendance), (status = 403, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn clock_in(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Json(req): Json<ClockInput>,
) -> ApiResult<Json<Attendance>> {
    Ok(Json(
        uc::clock_in(&app, &meta, &a.principal, facility_id, &req).await?,
    ))
}

#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/hr/me/clock-out", operation_id = "clockOut", tag = "hr",
    params(("facility_id" = Uuid, Path)),
    responses((status = 200, body = Attendance), (status = 403, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn clock_out(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path(facility_id): Path<Uuid>,
) -> ApiResult<Json<Attendance>> {
    Ok(Json(
        uc::clock_out(&app, &meta, &a.principal, facility_id).await?,
    ))
}

#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/hr/me/leave", operation_id = "requestLeave", tag = "hr",
    params(("facility_id" = Uuid, Path)), request_body = LeaveInput,
    responses((status = 200, body = Leave), (status = 403, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn request_leave(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Json(req): Json<LeaveInput>,
) -> ApiResult<Json<Leave>> {
    Ok(Json(
        uc::request_leave(&app, &meta, &a.principal, facility_id, &req).await?,
    ))
}

#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/hr/me/leave/{leave_id}/cancel", operation_id = "cancelLeave", tag = "hr",
    params(("facility_id" = Uuid, Path), ("leave_id" = Uuid, Path)),
    responses((status = 200, body = Leave), (status = 403, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn cancel_leave(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, id)): Path<(Uuid, Uuid)>,
) -> ApiResult<Json<Leave>> {
    Ok(Json(
        uc::cancel_leave(&app, &meta, &a.principal, facility_id, id).await?,
    ))
}

#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/hr/attendance", operation_id = "listAttendance", tag = "hr",
    params(("facility_id" = Uuid, Path), DayRangeQuery),
    responses((status = 200, body = List<Attendance>), (status = 403, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn attendance(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Query(q): Query<DayRangeQuery>,
) -> ApiResult<Json<List<Attendance>>> {
    Ok(Json(List {
        items: uc::attendance(&app, &a.principal, facility_id, &q).await?,
    }))
}

/// Corrects the times of an attendance, with a reason
#[utoipa::path(put, path = "/api/v1/facilities/{facility_id}/hr/attendance/{attendance_id}", operation_id = "correctAttendance", tag = "hr",
    params(("facility_id" = Uuid, Path), ("attendance_id" = Uuid, Path)), request_body = AttendanceCorrection,
    responses((status = 200, body = Attendance), (status = 403, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn correct(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, id)): Path<(Uuid, Uuid)>,
    Json(req): Json<AttendanceCorrection>,
) -> ApiResult<Json<Attendance>> {
    Ok(Json(
        uc::correct(&app, &meta, &a.principal, facility_id, id, &req).await?,
    ))
}

#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/hr/leave", operation_id = "listLeave", tag = "hr",
    params(("facility_id" = Uuid, Path), LeaveQuery),
    responses((status = 200, body = List<Leave>), (status = 403, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn leaves(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Query(q): Query<LeaveQuery>,
) -> ApiResult<Json<List<Leave>>> {
    Ok(Json(List {
        items: uc::leaves(&app, &a.principal, facility_id, &q).await?,
    }))
}

/// Approves or rejects a leave request
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/hr/leave/{leave_id}/decide", operation_id = "decideLeave", tag = "hr",
    params(("facility_id" = Uuid, Path), ("leave_id" = Uuid, Path)), request_body = LeaveDecision,
    responses((status = 200, body = Leave), (status = 403, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn decide_leave(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, id)): Path<(Uuid, Uuid)>,
    Json(req): Json<LeaveDecision>,
) -> ApiResult<Json<Leave>> {
    Ok(Json(
        uc::decide_leave(&app, &meta, &a.principal, facility_id, id, &req).await?,
    ))
}

/// Rostered, present, absent and leave days of a month per employee
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/hr/recap", operation_id = "attendanceRecap", tag = "hr",
    params(("facility_id" = Uuid, Path), RecapQuery),
    responses((status = 200, body = AttendanceRecap), (status = 403, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn recap(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Query(q): Query<RecapQuery>,
) -> ApiResult<Json<AttendanceRecap>> {
    Ok(Json(uc::recap(&app, &a.principal, facility_id, &q).await?))
}
