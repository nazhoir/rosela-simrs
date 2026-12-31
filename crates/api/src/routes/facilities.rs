// SPDX-License-Identifier: AGPL-3.0-or-later
use crate::error::{ApiResult, ErrorBody};
use crate::extract::{Auth, Meta};
use axum::extract::{Path, Query, State};
use axum::routing::{get, put};
use axum::{Json, Router};
use http::StatusCode;
use rosela_app::App;
use rosela_app::dto::{
    Employee, EmployeeUpdate, Facility, FacilityIdentity, FacilityTimeZoneInput, List, NewEmployee,
    NewFacility, NewSchedule, NewTariff, NewUnit, Schedule, ScheduleActive, ScheduleQuery,
    ServiceLead, ServiceLeadInput, SupportService, Tariff, TariffDetail, TariffInput, Unit,
    UnitCallVoice,
};
use rosela_app::usecase::facilities as uc;
use serde::Deserialize;
use utoipa::IntoParams;
use uuid::Uuid;

pub fn routes() -> Router<App> {
    Router::new()
        .route("/facilities", get(list).post(create))
        .route("/facilities/{facility_id}/time-zone", put(set_time_zone))
        .route("/facilities/{facility_id}/identity", put(set_identity))
        .route(
            "/facilities/{facility_id}/units",
            get(list_units).post(create_unit),
        )
        .route(
            "/facilities/{facility_id}/service-leads",
            get(list_service_leads),
        )
        .route(
            "/facilities/{facility_id}/service-leads/{service}",
            put(set_service_lead),
        )
        .route(
            "/facilities/{facility_id}/units/{unit_id}/call-voice",
            put(set_unit_call_voice),
        )
        .route(
            "/facilities/{facility_id}/employees",
            get(list_employees).post(create_employee),
        )
        .route(
            "/facilities/{facility_id}/employees/{employee_id}",
            put(update_employee),
        )
        .route(
            "/facilities/{facility_id}/schedules",
            get(list_schedules).post(create_schedule),
        )
        .route(
            "/facilities/{facility_id}/schedules/{schedule_id}/active",
            put(set_schedule_active),
        )
        .route(
            "/facilities/{facility_id}/tariffs",
            get(list_tariffs).post(create_tariff),
        )
        .route(
            "/facilities/{facility_id}/tariffs/{tariff_id}",
            get(get_tariff).put(update_tariff),
        )
}

#[utoipa::path(get, path = "/api/v1/facilities", operation_id = "listFacilities", tag = "facilities", responses((status = 200, body = List<Facility>)))]
pub async fn list(State(app): State<App>, a: Auth) -> ApiResult<Json<List<Facility>>> {
    Ok(Json(List {
        items: uc::list_facilities(&app, &a.principal).await?,
    }))
}

#[utoipa::path(post, path = "/api/v1/facilities", operation_id = "createFacility", tag = "facilities", request_body = NewFacility,
    responses((status = 201, body = Facility), (status = 403, body = ErrorBody), (status = 409, body = ErrorBody)))]
pub async fn create(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Json(req): Json<NewFacility>,
) -> ApiResult<(StatusCode, Json<Facility>)> {
    Ok((
        StatusCode::CREATED,
        Json(uc::create_facility(&app, &meta, &a.principal, &req).await?),
    ))
}

/// Changes the facility's time zone (WIB, WITA or WIT), which decides the
/// day of each visit
#[utoipa::path(put, path = "/api/v1/facilities/{facility_id}/time-zone", operation_id = "setFacilityTimeZone", tag = "facilities",
    params(("facility_id" = Uuid, Path)), request_body = FacilityTimeZoneInput,
    responses((status = 200, body = Facility), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody)))]
pub async fn set_time_zone(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Json(req): Json<FacilityTimeZoneInput>,
) -> ApiResult<Json<Facility>> {
    Ok(Json(
        uc::set_time_zone(&app, &meta, &a.principal, facility_id, req.time_zone).await?,
    ))
}

/// Changes the facility's name and letterhead
#[utoipa::path(put, path = "/api/v1/facilities/{facility_id}/identity", operation_id = "setFacilityIdentity", tag = "facilities",
    params(("facility_id" = Uuid, Path)), request_body = FacilityIdentity,
    responses((status = 200, body = Facility), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn set_identity(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Json(req): Json<FacilityIdentity>,
) -> ApiResult<Json<Facility>> {
    Ok(Json(
        uc::set_identity(&app, &meta, &a.principal, facility_id, &req).await?,
    ))
}

#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/units", operation_id = "listUnits", tag = "facilities",
    params(("facility_id" = Uuid, Path)), responses((status = 200, body = List<Unit>), (status = 403, body = ErrorBody)))]
pub async fn list_units(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
) -> ApiResult<Json<List<Unit>>> {
    Ok(Json(List {
        items: uc::list_units(&app, &a.principal, facility_id).await?,
    }))
}

#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/units", operation_id = "createUnit", tag = "facilities",
    params(("facility_id" = Uuid, Path)), request_body = NewUnit,
    responses((status = 201, body = Unit), (status = 403, body = ErrorBody), (status = 409, body = ErrorBody)))]
pub async fn create_unit(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Json(req): Json<NewUnit>,
) -> ApiResult<(StatusCode, Json<Unit>)> {
    Ok((
        StatusCode::CREATED,
        Json(uc::create_unit(&app, &meta, &a.principal, facility_id, &req).await?),
    ))
}

/// Sets where the calls of a unit are said out loud
#[utoipa::path(put, path = "/api/v1/facilities/{facility_id}/units/{unit_id}/call-voice", operation_id = "setUnitCallVoice", tag = "facilities",
    params(("facility_id" = Uuid, Path), ("unit_id" = Uuid, Path)), request_body = UnitCallVoice,
    responses((status = 200, body = Unit), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody)))]
pub async fn set_unit_call_voice(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, unit_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<UnitCallVoice>,
) -> ApiResult<Json<Unit>> {
    Ok(Json(
        uc::set_unit_call_voice(&app, &meta, &a.principal, facility_id, unit_id, &req).await?,
    ))
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct EmployeeQuery {
    /// Name fragment or exact employee number.
    pub q: Option<String>,
    /// Only employees who serve patients (doctors, nurses, pharmacists).
    #[serde(default)]
    pub practitioners: bool,
}

#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/employees", operation_id = "listEmployees", tag = "facilities",
    params(("facility_id" = Uuid, Path), EmployeeQuery), responses((status = 200, body = List<Employee>)))]
pub async fn list_employees(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Query(q): Query<EmployeeQuery>,
) -> ApiResult<Json<List<Employee>>> {
    Ok(Json(List {
        items: uc::list_employees(
            &app,
            &a.principal,
            facility_id,
            q.q.as_deref(),
            q.practitioners,
        )
        .await?,
    }))
}

#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/employees", operation_id = "createEmployee", tag = "facilities",
    params(("facility_id" = Uuid, Path)), request_body = NewEmployee,
    responses((status = 201, body = Employee), (status = 409, body = ErrorBody)))]
pub async fn create_employee(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Json(req): Json<NewEmployee>,
) -> ApiResult<(StatusCode, Json<Employee>)> {
    Ok((
        StatusCode::CREATED,
        Json(uc::create_employee(&app, &meta, &a.principal, facility_id, &req).await?),
    ))
}

#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/tariffs", operation_id = "listTariffs", tag = "facilities",
    params(("facility_id" = Uuid, Path)), responses((status = 200, body = List<Tariff>)))]
pub async fn list_tariffs(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
) -> ApiResult<Json<List<Tariff>>> {
    Ok(Json(List {
        items: uc::list_tariffs(&app, &a.principal, facility_id).await?,
    }))
}

/// A tariff, how it is shared and its prices per payer and care class
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/tariffs/{tariff_id}", operation_id = "getTariff", tag = "facilities",
    params(("facility_id" = Uuid, Path), ("tariff_id" = Uuid, Path)),
    responses((status = 200, body = TariffDetail), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody)))]
pub async fn get_tariff(
    State(app): State<App>,
    a: Auth,
    Path((facility_id, tariff_id)): Path<(Uuid, Uuid)>,
) -> ApiResult<Json<TariffDetail>> {
    Ok(Json(
        uc::get_tariff(&app, &a.principal, facility_id, tariff_id).await?,
    ))
}

/// Change a tariff, its shares and its prices
#[utoipa::path(put, path = "/api/v1/facilities/{facility_id}/tariffs/{tariff_id}", operation_id = "updateTariff", tag = "facilities",
    params(("facility_id" = Uuid, Path), ("tariff_id" = Uuid, Path)), request_body = TariffInput,
    responses((status = 200, body = TariffDetail), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody),
              (status = 422, body = ErrorBody)))]
pub async fn update_tariff(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, tariff_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<TariffInput>,
) -> ApiResult<Json<TariffDetail>> {
    Ok(Json(
        uc::update_tariff(&app, &meta, &a.principal, facility_id, tariff_id, &req).await?,
    ))
}

#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/tariffs", operation_id = "createTariff", tag = "facilities",
    params(("facility_id" = Uuid, Path)), request_body = NewTariff,
    responses((status = 201, body = Tariff), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn create_tariff(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Json(req): Json<NewTariff>,
) -> ApiResult<(StatusCode, Json<Tariff>)> {
    Ok((
        StatusCode::CREATED,
        Json(uc::create_tariff(&app, &meta, &a.principal, facility_id, &req).await?),
    ))
}

#[utoipa::path(put, path = "/api/v1/facilities/{facility_id}/employees/{employee_id}", operation_id = "updateEmployee", tag = "facilities",
    params(("facility_id" = Uuid, Path), ("employee_id" = Uuid, Path)), request_body = EmployeeUpdate,
    responses((status = 200, body = Employee), (status = 404, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn update_employee(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, employee_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<EmployeeUpdate>,
) -> ApiResult<Json<Employee>> {
    Ok(Json(
        uc::update_employee(&app, &meta, &a.principal, facility_id, employee_id, &req).await?,
    ))
}

/// Practice schedules of practitioners per outpatient unit
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/schedules", operation_id = "listSchedules", tag = "facilities",
    params(("facility_id" = Uuid, Path), ScheduleQuery), responses((status = 200, body = List<Schedule>), (status = 403, body = ErrorBody)))]
pub async fn list_schedules(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Query(q): Query<ScheduleQuery>,
) -> ApiResult<Json<List<Schedule>>> {
    Ok(Json(List {
        items: uc::list_schedules(&app, &a.principal, facility_id, q.today).await?,
    }))
}

#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/schedules", operation_id = "createSchedule", tag = "facilities",
    params(("facility_id" = Uuid, Path)), request_body = NewSchedule,
    responses((status = 201, body = Schedule), (status = 404, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn create_schedule(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Json(req): Json<NewSchedule>,
) -> ApiResult<(StatusCode, Json<Schedule>)> {
    Ok((
        StatusCode::CREATED,
        Json(uc::create_schedule(&app, &meta, &a.principal, facility_id, &req).await?),
    ))
}

/// Turns a practice schedule on or off
#[utoipa::path(put, path = "/api/v1/facilities/{facility_id}/schedules/{schedule_id}/active", operation_id = "setScheduleActive", tag = "facilities",
    params(("facility_id" = Uuid, Path), ("schedule_id" = Uuid, Path)), request_body = ScheduleActive,
    responses((status = 204), (status = 404, body = ErrorBody)))]
pub async fn set_schedule_active(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, schedule_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<ScheduleActive>,
) -> ApiResult<StatusCode> {
    uc::set_schedule_active(
        &app,
        &meta,
        &a.principal,
        facility_id,
        schedule_id,
        req.is_active,
    )
    .await?;
    Ok(StatusCode::NO_CONTENT)
}

/// The doctors responsible for the supporting services
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/service-leads", operation_id = "listServiceLeads", tag = "facilities",
    params(("facility_id" = Uuid, Path)),
    responses((status = 200, body = List<ServiceLead>), (status = 403, body = ErrorBody)))]
pub async fn list_service_leads(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
) -> ApiResult<Json<List<ServiceLead>>> {
    Ok(Json(List {
        items: uc::service_leads(&app, &a.principal, facility_id).await?,
    }))
}

/// Sets the doctor responsible for a service; answers all of them
#[utoipa::path(put, path = "/api/v1/facilities/{facility_id}/service-leads/{service}", operation_id = "setServiceLead", tag = "facilities",
    params(("facility_id" = Uuid, Path), ("service" = SupportService, Path)), request_body = ServiceLeadInput,
    responses((status = 200, body = List<ServiceLead>), (status = 422, body = ErrorBody)))]
pub async fn set_service_lead(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, service)): Path<(Uuid, SupportService)>,
    Json(req): Json<ServiceLeadInput>,
) -> ApiResult<Json<List<ServiceLead>>> {
    Ok(Json(List {
        items: uc::set_service_lead(&app, &meta, &a.principal, facility_id, service, &req).await?,
    }))
}
