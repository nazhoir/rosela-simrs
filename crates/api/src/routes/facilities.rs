// SPDX-License-Identifier: AGPL-3.0-or-later
use crate::error::{ApiResult, ErrorBody};
use crate::extract::{Auth, Meta};
use axum::Json;
use axum::extract::{Path, Query, State};
use http::StatusCode;
use rosela_app::App;
use rosela_app::dto::{
    Employee, Facility, List, NewEmployee, NewFacility, NewTariff, NewUnit, Tariff, Unit,
};
use rosela_app::usecase::facilities as uc;
use serde::Deserialize;
use utoipa::IntoParams;
use uuid::Uuid;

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

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct EmployeeQuery {
    /// Name fragment or exact employee number.
    pub q: Option<String>,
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
        items: uc::list_employees(&app, &a.principal, facility_id, q.q.as_deref()).await?,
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
