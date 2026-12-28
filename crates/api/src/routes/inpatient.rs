// SPDX-License-Identifier: AGPL-3.0-or-later
//! Inpatient care: rooms, beds, class tariffs, the bed board, admissions,
//! moves between beds and discharges.

use crate::error::{ApiResult, ErrorBody};
use crate::extract::{Auth, Meta};
use axum::extract::{Path, Query, State};
use axum::routing::{get, post, put};
use axum::{Json, Router};
use http::StatusCode;
use rosela_app::App;
use rosela_app::dto::{
    Admission, AdmissionInput, AttendingInput, BedInput, BedTransferInput, BedUpdate, BoardBed,
    ClassTariff, ClassTariffInput, DischargeInput, List, PendingAdmission, Room, RoomInput,
    RoomUpdate, WardQuery,
};
use rosela_app::usecase::inpatient as uc;
use rosela_domain::inpatient::CareClass;
use uuid::Uuid;

pub fn routes() -> Router<App> {
    Router::new()
        .route(
            "/facilities/{facility_id}/inpatient/rooms",
            get(list_rooms).post(create_room),
        )
        .route(
            "/facilities/{facility_id}/inpatient/rooms/{room_id}",
            put(update_room),
        )
        .route(
            "/facilities/{facility_id}/inpatient/rooms/{room_id}/beds",
            post(add_bed),
        )
        .route(
            "/facilities/{facility_id}/inpatient/beds/{bed_id}",
            put(update_bed),
        )
        .route(
            "/facilities/{facility_id}/inpatient/class-tariffs",
            get(class_tariffs),
        )
        .route(
            "/facilities/{facility_id}/inpatient/class-tariffs/{care_class}",
            put(set_class_tariff),
        )
        .route("/facilities/{facility_id}/inpatient/board", get(board))
        .route("/facilities/{facility_id}/inpatient/pending", get(pending))
        .route(
            "/facilities/{facility_id}/inpatient/admissions",
            get(list_admissions).post(admit),
        )
        .route(
            "/facilities/{facility_id}/inpatient/admissions/{visit_id}",
            get(get_admission),
        )
        .route(
            "/facilities/{facility_id}/inpatient/admissions/{visit_id}/transfer",
            post(transfer),
        )
        .route(
            "/facilities/{facility_id}/inpatient/admissions/{visit_id}/attending",
            put(set_attending),
        )
        .route(
            "/facilities/{facility_id}/inpatient/admissions/{visit_id}/discharge",
            post(discharge),
        )
}

/// Rooms of the wards with their beds
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/inpatient/rooms", operation_id = "listRooms", tag = "inpatient",
    params(("facility_id" = Uuid, Path)),
    responses((status = 200, body = List<Room>), (status = 403, body = ErrorBody)))]
pub async fn list_rooms(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
) -> ApiResult<Json<List<Room>>> {
    Ok(Json(List {
        items: uc::rooms(&app, &a.principal, facility_id).await?,
    }))
}

#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/inpatient/rooms", operation_id = "createRoom", tag = "inpatient",
    params(("facility_id" = Uuid, Path)), request_body = RoomInput,
    responses((status = 201, body = Room), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn create_room(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Json(req): Json<RoomInput>,
) -> ApiResult<(StatusCode, Json<Room>)> {
    Ok((
        StatusCode::CREATED,
        Json(uc::create_room(&app, &meta, &a.principal, facility_id, &req).await?),
    ))
}

#[utoipa::path(put, path = "/api/v1/facilities/{facility_id}/inpatient/rooms/{room_id}", operation_id = "updateRoom", tag = "inpatient",
    params(("facility_id" = Uuid, Path), ("room_id" = Uuid, Path)), request_body = RoomUpdate,
    responses((status = 200, body = Room), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody)))]
pub async fn update_room(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, id)): Path<(Uuid, Uuid)>,
    Json(req): Json<RoomUpdate>,
) -> ApiResult<Json<Room>> {
    Ok(Json(
        uc::update_room(&app, &meta, &a.principal, facility_id, id, &req).await?,
    ))
}

#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/inpatient/rooms/{room_id}/beds", operation_id = "addBed", tag = "inpatient",
    params(("facility_id" = Uuid, Path), ("room_id" = Uuid, Path)), request_body = BedInput,
    responses((status = 201, body = Room), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody)))]
pub async fn add_bed(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, id)): Path<(Uuid, Uuid)>,
    Json(req): Json<BedInput>,
) -> ApiResult<(StatusCode, Json<Room>)> {
    Ok((
        StatusCode::CREATED,
        Json(uc::add_bed(&app, &meta, &a.principal, facility_id, id, &req).await?),
    ))
}

/// Changes a bed's status (cleaned, out of use) or takes it out of use
#[utoipa::path(put, path = "/api/v1/facilities/{facility_id}/inpatient/beds/{bed_id}", operation_id = "updateBed", tag = "inpatient",
    params(("facility_id" = Uuid, Path), ("bed_id" = Uuid, Path)), request_body = BedUpdate,
    responses((status = 200, body = Room), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody)))]
pub async fn update_bed(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, id)): Path<(Uuid, Uuid)>,
    Json(req): Json<BedUpdate>,
) -> ApiResult<Json<Room>> {
    Ok(Json(
        uc::update_bed(&app, &meta, &a.principal, facility_id, id, &req).await?,
    ))
}

/// The daily tariff of each care class
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/inpatient/class-tariffs", operation_id = "listClassTariffs", tag = "inpatient",
    params(("facility_id" = Uuid, Path)),
    responses((status = 200, body = List<ClassTariff>), (status = 403, body = ErrorBody)))]
pub async fn class_tariffs(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
) -> ApiResult<Json<List<ClassTariff>>> {
    Ok(Json(List {
        items: uc::class_tariffs(&app, &a.principal, facility_id).await?,
    }))
}

#[utoipa::path(put, path = "/api/v1/facilities/{facility_id}/inpatient/class-tariffs/{care_class}", operation_id = "setClassTariff", tag = "inpatient",
    params(("facility_id" = Uuid, Path), ("care_class" = CareClass, Path)), request_body = ClassTariffInput,
    responses((status = 200, body = List<ClassTariff>), (status = 422, body = ErrorBody)))]
pub async fn set_class_tariff(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, care_class)): Path<(Uuid, CareClass)>,
    Json(req): Json<ClassTariffInput>,
) -> ApiResult<Json<List<ClassTariff>>> {
    Ok(Json(List {
        items: uc::set_class_tariff(&app, &meta, &a.principal, facility_id, care_class, &req)
            .await?,
    }))
}

/// Every bed of the wards with its status and patient
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/inpatient/board", operation_id = "bedBoard", tag = "inpatient",
    params(("facility_id" = Uuid, Path), WardQuery),
    responses((status = 200, body = List<BoardBed>), (status = 403, body = ErrorBody)))]
pub async fn board(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Query(q): Query<WardQuery>,
) -> ApiResult<Json<List<BoardBed>>> {
    Ok(Json(List {
        items: uc::board(&app, &a.principal, facility_id, &q).await?,
    }))
}

/// Emergency patients admitted by the doctor who have no bed yet
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/inpatient/pending", operation_id = "pendingAdmissions", tag = "inpatient",
    params(("facility_id" = Uuid, Path)),
    responses((status = 200, body = List<PendingAdmission>), (status = 403, body = ErrorBody)))]
pub async fn pending(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
) -> ApiResult<Json<List<PendingAdmission>>> {
    Ok(Json(List {
        items: uc::pending(&app, &a.principal, facility_id).await?,
    }))
}

/// Patients in the wards, and those discharged in the last 7 days
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/inpatient/admissions", operation_id = "listAdmissions", tag = "inpatient",
    params(("facility_id" = Uuid, Path), WardQuery),
    responses((status = 200, body = List<Admission>), (status = 403, body = ErrorBody)))]
pub async fn list_admissions(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Query(q): Query<WardQuery>,
) -> ApiResult<Json<List<Admission>>> {
    Ok(Json(List {
        items: uc::admissions(&app, &a.principal, facility_id, &q).await?,
    }))
}

/// Admits a patient to a free bed
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/inpatient/admissions", operation_id = "admitPatient", tag = "inpatient",
    params(("facility_id" = Uuid, Path)), request_body = AdmissionInput,
    responses((status = 201, body = Admission), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn admit(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Json(req): Json<AdmissionInput>,
) -> ApiResult<(StatusCode, Json<Admission>)> {
    Ok((
        StatusCode::CREATED,
        Json(uc::admit(&app, &meta, &a.principal, facility_id, &req).await?),
    ))
}

#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/inpatient/admissions/{visit_id}", operation_id = "getAdmission", tag = "inpatient",
    params(("facility_id" = Uuid, Path), ("visit_id" = Uuid, Path)),
    responses((status = 200, body = Admission), (status = 404, body = ErrorBody)))]
pub async fn get_admission(
    State(app): State<App>,
    a: Auth,
    Path((facility_id, id)): Path<(Uuid, Uuid)>,
) -> ApiResult<Json<Admission>> {
    Ok(Json(uc::get(&app, &a.principal, facility_id, id).await?))
}

/// Moves the patient to another free bed
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/inpatient/admissions/{visit_id}/transfer", operation_id = "transferPatient", tag = "inpatient",
    params(("facility_id" = Uuid, Path), ("visit_id" = Uuid, Path)), request_body = BedTransferInput,
    responses((status = 200, body = Admission), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn transfer(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, id)): Path<(Uuid, Uuid)>,
    Json(req): Json<BedTransferInput>,
) -> ApiResult<Json<Admission>> {
    Ok(Json(
        uc::transfer(&app, &meta, &a.principal, facility_id, id, &req).await?,
    ))
}

/// Hands the patient to another attending doctor (DPJP)
#[utoipa::path(put, path = "/api/v1/facilities/{facility_id}/inpatient/admissions/{visit_id}/attending", operation_id = "setAttendingDoctor", tag = "inpatient",
    params(("facility_id" = Uuid, Path), ("visit_id" = Uuid, Path)), request_body = AttendingInput,
    responses((status = 200, body = Admission), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn set_attending(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, id)): Path<(Uuid, Uuid)>,
    Json(req): Json<AttendingInput>,
) -> ApiResult<Json<Admission>> {
    Ok(Json(
        uc::set_attending(&app, &meta, &a.principal, facility_id, id, &req).await?,
    ))
}

/// Discharges the patient with the discharge summary
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/inpatient/admissions/{visit_id}/discharge", operation_id = "dischargePatient", tag = "inpatient",
    params(("facility_id" = Uuid, Path), ("visit_id" = Uuid, Path)), request_body = DischargeInput,
    responses((status = 200, body = Admission), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn discharge(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, id)): Path<(Uuid, Uuid)>,
    Json(req): Json<DischargeInput>,
) -> ApiResult<Json<Admission>> {
    Ok(Json(
        uc::discharge(&app, &meta, &a.principal, facility_id, id, &req).await?,
    ))
}
