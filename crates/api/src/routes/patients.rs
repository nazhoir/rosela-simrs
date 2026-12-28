// SPDX-License-Identifier: AGPL-3.0-or-later
//! Patients: search, registration and identity corrections.

use crate::error::{ApiResult, ErrorBody};
use crate::extract::{Auth, Meta};
use axum::extract::{Path, Query, State};
use axum::{Json, Router};
use http::StatusCode;
use rosela_app::App;
use rosela_app::dto::{List, Patient, PatientInput, PatientQuery, PatientSummary, Visit};
use rosela_app::usecase::{patients as uc, visits};
use uuid::Uuid;

pub fn routes() -> Router<App> {
    use axum::routing::get;

    Router::new()
        .route(
            "/facilities/{facility_id}/patients",
            get(search).post(create),
        )
        .route(
            "/facilities/{facility_id}/patients/{patient_id}",
            get(self::get).put(update),
        )
        .route(
            "/facilities/{facility_id}/patients/{patient_id}/visits",
            get(visits),
        )
}

/// Finds patients by medical record number, NIK or name
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/patients", operation_id = "searchPatients", tag = "patients",
    params(("facility_id" = Uuid, Path), PatientQuery),
    responses((status = 200, body = List<PatientSummary>), (status = 403, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn search(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Query(q): Query<PatientQuery>,
) -> ApiResult<Json<List<PatientSummary>>> {
    Ok(Json(List {
        items: uc::search(&app, &meta, &a.principal, facility_id, &q.q, q.birth_date).await?,
    }))
}

/// Registers a new patient with the next medical record number
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/patients", operation_id = "createPatient", tag = "patients",
    params(("facility_id" = Uuid, Path)), request_body = PatientInput,
    responses((status = 201, body = Patient), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn create(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Json(req): Json<PatientInput>,
) -> ApiResult<(StatusCode, Json<Patient>)> {
    Ok((
        StatusCode::CREATED,
        Json(uc::create(&app, &meta, &a.principal, facility_id, &req).await?),
    ))
}

/// Opens a patient's identity (recorded in the audit log)
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/patients/{patient_id}", operation_id = "getPatient", tag = "patients",
    params(("facility_id" = Uuid, Path), ("patient_id" = Uuid, Path)),
    responses((status = 200, body = Patient), (status = 404, body = ErrorBody)))]
pub async fn get(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, patient_id)): Path<(Uuid, Uuid)>,
) -> ApiResult<Json<Patient>> {
    Ok(Json(
        uc::get(&app, &meta, &a.principal, facility_id, patient_id).await?,
    ))
}

/// Corrects a patient's identity; the medical record number stays
#[utoipa::path(put, path = "/api/v1/facilities/{facility_id}/patients/{patient_id}", operation_id = "updatePatient", tag = "patients",
    params(("facility_id" = Uuid, Path), ("patient_id" = Uuid, Path)), request_body = PatientInput,
    responses((status = 200, body = Patient), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn update(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, patient_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<PatientInput>,
) -> ApiResult<Json<Patient>> {
    Ok(Json(
        uc::update(&app, &meta, &a.principal, facility_id, patient_id, &req).await?,
    ))
}

/// The patient's latest visits
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/patients/{patient_id}/visits", operation_id = "listPatientVisits", tag = "patients",
    params(("facility_id" = Uuid, Path), ("patient_id" = Uuid, Path)),
    responses((status = 200, body = List<Visit>), (status = 403, body = ErrorBody)))]
pub async fn visits(
    State(app): State<App>,
    a: Auth,
    Path((facility_id, patient_id)): Path<(Uuid, Uuid)>,
) -> ApiResult<Json<List<Visit>>> {
    Ok(Json(List {
        items: visits::list_for_patient(&app, &a.principal, facility_id, patient_id).await?,
    }))
}
