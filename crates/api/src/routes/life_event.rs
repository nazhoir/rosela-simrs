// SPDX-License-Identifier: AGPL-3.0-or-later
//! Births, deaths and immunisations.

use crate::error::{ApiResult, ErrorBody};
use crate::extract::{Auth, Meta};
use axum::extract::{Path, Query, State};
use axum::routing::{get, post};
use axum::{Json, Router};
use http::StatusCode;
use rosela_app::App;
use rosela_app::dto::{
    Birth, BirthInput, Death, DeathInput, DeathOf, Immunization, ImmunizationInput, LifeEventQuery,
    List, VisitCancel,
};
use rosela_app::usecase::life_event as uc;
use uuid::Uuid;

pub fn routes() -> Router<App> {
    Router::new()
        .route("/facilities/{facility_id}/births", get(births))
        .route(
            "/facilities/{facility_id}/visits/{visit_id}/births",
            get(visit_births).post(record_birth),
        )
        .route(
            "/facilities/{facility_id}/births/{birth_id}/void",
            post(void_birth),
        )
        .route("/facilities/{facility_id}/deaths", get(deaths))
        .route(
            "/facilities/{facility_id}/patients/{patient_id}/death",
            get(death_of).put(save_death),
        )
        .route(
            "/facilities/{facility_id}/patients/{patient_id}/death/remove",
            post(remove_death),
        )
        .route(
            "/facilities/{facility_id}/patients/{patient_id}/immunizations",
            get(immunizations).post(immunize),
        )
        .route(
            "/facilities/{facility_id}/immunizations/{immunization_id}/remove",
            post(remove_immunization),
        )
        .route("/facilities/{facility_id}/vaccines", get(vaccines))
}

/// Births of a period
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/births", operation_id = "listBirths", tag = "life events",
    params(("facility_id" = Uuid, Path), LifeEventQuery),
    responses((status = 200, body = List<Birth>), (status = 403, body = ErrorBody)))]
pub async fn births(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Query(q): Query<LifeEventQuery>,
) -> ApiResult<Json<List<Birth>>> {
    Ok(Json(List {
        items: uc::births(&app, &meta, &a.principal, facility_id, &q).await?,
    }))
}

/// Births in a visit of the mother
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/visits/{visit_id}/births", operation_id = "listVisitBirths", tag = "life events",
    params(("facility_id" = Uuid, Path), ("visit_id" = Uuid, Path)),
    responses((status = 200, body = List<Birth>), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody)))]
pub async fn visit_births(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, visit_id)): Path<(Uuid, Uuid)>,
) -> ApiResult<Json<List<Birth>>> {
    Ok(Json(List {
        items: uc::visit_births(&app, &meta, &a.principal, facility_id, visit_id).await?,
    }))
}

/// Records a birth and makes the record of the child
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/visits/{visit_id}/births", operation_id = "recordBirth", tag = "life events",
    params(("facility_id" = Uuid, Path), ("visit_id" = Uuid, Path)), request_body = BirthInput,
    responses((status = 201, body = Birth), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn record_birth(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, visit_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<BirthInput>,
) -> ApiResult<(StatusCode, Json<Birth>)> {
    Ok((
        StatusCode::CREATED,
        Json(uc::record_birth(&app, &meta, &a.principal, facility_id, visit_id, &req).await?),
    ))
}

/// Takes back a birth
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/births/{birth_id}/void", operation_id = "voidBirth", tag = "life events",
    params(("facility_id" = Uuid, Path), ("birth_id" = Uuid, Path)), request_body = VisitCancel,
    responses((status = 204), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn void_birth(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, birth_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<VisitCancel>,
) -> ApiResult<StatusCode> {
    uc::void_birth(
        &app,
        &meta,
        &a.principal,
        facility_id,
        birth_id,
        &req.reason,
    )
    .await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Deaths of a period
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/deaths", operation_id = "listDeaths", tag = "life events",
    params(("facility_id" = Uuid, Path), LifeEventQuery),
    responses((status = 200, body = List<Death>), (status = 403, body = ErrorBody)))]
pub async fn deaths(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Query(q): Query<LifeEventQuery>,
) -> ApiResult<Json<List<Death>>> {
    Ok(Json(List {
        items: uc::deaths(&app, &meta, &a.principal, facility_id, &q).await?,
    }))
}

/// Whether and when a patient died
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/patients/{patient_id}/death", operation_id = "getPatientDeath", tag = "life events",
    params(("facility_id" = Uuid, Path), ("patient_id" = Uuid, Path)),
    responses((status = 200, body = DeathOf), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody)))]
pub async fn death_of(
    State(app): State<App>,
    a: Auth,
    Path((facility_id, patient_id)): Path<(Uuid, Uuid)>,
) -> ApiResult<Json<DeathOf>> {
    Ok(Json(
        uc::death_of(&app, &a.principal, facility_id, patient_id).await?,
    ))
}

/// Records a death, or completes its causes
#[utoipa::path(put, path = "/api/v1/facilities/{facility_id}/patients/{patient_id}/death", operation_id = "savePatientDeath", tag = "life events",
    params(("facility_id" = Uuid, Path), ("patient_id" = Uuid, Path)), request_body = DeathInput,
    responses((status = 200, body = Death), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn save_death(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, patient_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<DeathInput>,
) -> ApiResult<Json<Death>> {
    Ok(Json(
        uc::save_death(&app, &meta, &a.principal, facility_id, patient_id, &req).await?,
    ))
}

/// Takes back a death recorded by mistake
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/patients/{patient_id}/death/remove", operation_id = "removePatientDeath", tag = "life events",
    params(("facility_id" = Uuid, Path), ("patient_id" = Uuid, Path)), request_body = VisitCancel,
    responses((status = 204), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn remove_death(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, patient_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<VisitCancel>,
) -> ApiResult<StatusCode> {
    uc::remove_death(
        &app,
        &meta,
        &a.principal,
        facility_id,
        patient_id,
        &req.reason,
    )
    .await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Immunisations of a patient
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/patients/{patient_id}/immunizations", operation_id = "listImmunizations", tag = "life events",
    params(("facility_id" = Uuid, Path), ("patient_id" = Uuid, Path)),
    responses((status = 200, body = List<Immunization>), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody)))]
pub async fn immunizations(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, patient_id)): Path<(Uuid, Uuid)>,
) -> ApiResult<Json<List<Immunization>>> {
    Ok(Json(List {
        items: uc::immunizations(&app, &meta, &a.principal, facility_id, patient_id).await?,
    }))
}

/// Records an immunisation
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/patients/{patient_id}/immunizations", operation_id = "recordImmunization", tag = "life events",
    params(("facility_id" = Uuid, Path), ("patient_id" = Uuid, Path)), request_body = ImmunizationInput,
    responses((status = 201, body = List<Immunization>), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn immunize(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, patient_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<ImmunizationInput>,
) -> ApiResult<(StatusCode, Json<List<Immunization>>)> {
    Ok((
        StatusCode::CREATED,
        Json(List {
            items: uc::immunize(&app, &meta, &a.principal, facility_id, patient_id, &req).await?,
        }),
    ))
}

/// Takes back an immunisation
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/immunizations/{immunization_id}/remove", operation_id = "removeImmunization", tag = "life events",
    params(("facility_id" = Uuid, Path), ("immunization_id" = Uuid, Path)), request_body = VisitCancel,
    responses((status = 204), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn remove_immunization(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, immunization_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<VisitCancel>,
) -> ApiResult<StatusCode> {
    uc::remove_immunization(
        &app,
        &meta,
        &a.principal,
        facility_id,
        immunization_id,
        &req.reason,
    )
    .await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Vaccines to pick from
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/vaccines", operation_id = "listVaccines", tag = "life events",
    params(("facility_id" = Uuid, Path)),
    responses((status = 200, body = List<String>), (status = 403, body = ErrorBody)))]
pub async fn vaccines(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
) -> ApiResult<Json<List<String>>> {
    Ok(Json(List {
        items: uc::vaccines(&app, &a.principal, facility_id).await?,
    }))
}
