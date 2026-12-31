// SPDX-License-Identifier: AGPL-3.0-or-later
//! Consultations between staff, and scanned documents.

use crate::error::{ApiResult, ErrorBody};
use crate::extract::{Auth, Meta};
use axum::extract::{DefaultBodyLimit, Path, Query, State};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use http::{StatusCode, header};
use rosela_app::App;
use rosela_app::dto::{
    Consultation, ConsultationAnswer, ConsultationInput, ConsultationQuery, List, PatientFile,
    PatientFileInput, VisitCancel,
};
use rosela_app::usecase::consultation as uc;
use rosela_domain::consultation::MAX_FILE_SIZE;
use uuid::Uuid;

pub fn routes() -> Router<App> {
    Router::new()
        .route("/facilities/{facility_id}/consultations", get(list))
        .route(
            "/facilities/{facility_id}/visits/{visit_id}/consultations",
            get(of_visit).post(request),
        )
        .route(
            "/facilities/{facility_id}/consultations/{consultation_id}/answer",
            post(answer),
        )
        .route(
            "/facilities/{facility_id}/consultations/{consultation_id}/cancel",
            post(cancel),
        )
        .route(
            "/facilities/{facility_id}/patients/{patient_id}/files",
            get(files)
                .post(add_file)
                // A document in Base64 is a third larger than its limit.
                .layer(DefaultBodyLimit::max(MAX_FILE_SIZE / 3 * 4 + 64 * 1024)),
        )
        .route("/facilities/{facility_id}/files/{file_id}", get(open_file))
        .route(
            "/facilities/{facility_id}/files/{file_id}/remove",
            post(remove_file),
        )
}

/// Consultations of a period; open ones are always there
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/consultations", operation_id = "listConsultations", tag = "consultations",
    params(("facility_id" = Uuid, Path), ConsultationQuery),
    responses((status = 200, body = List<Consultation>), (status = 403, body = ErrorBody)))]
pub async fn list(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Query(q): Query<ConsultationQuery>,
) -> ApiResult<Json<List<Consultation>>> {
    Ok(Json(List {
        items: uc::list(&app, &meta, &a.principal, facility_id, &q).await?,
    }))
}

/// Consultations of a visit
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/visits/{visit_id}/consultations", operation_id = "listVisitConsultations", tag = "consultations",
    params(("facility_id" = Uuid, Path), ("visit_id" = Uuid, Path)),
    responses((status = 200, body = List<Consultation>), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody)))]
pub async fn of_visit(
    State(app): State<App>,
    a: Auth,
    Path((facility_id, visit_id)): Path<(Uuid, Uuid)>,
) -> ApiResult<Json<List<Consultation>>> {
    Ok(Json(List {
        items: uc::of_visit(&app, &a.principal, facility_id, visit_id).await?,
    }))
}

/// Asks a doctor for a consultation, or reports to one
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/visits/{visit_id}/consultations", operation_id = "requestConsultation", tag = "consultations",
    params(("facility_id" = Uuid, Path), ("visit_id" = Uuid, Path)), request_body = ConsultationInput,
    responses((status = 201, body = Consultation), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn request(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, visit_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<ConsultationInput>,
) -> ApiResult<(StatusCode, Json<Consultation>)> {
    Ok((
        StatusCode::CREATED,
        Json(uc::request(&app, &meta, &a.principal, facility_id, visit_id, &req).await?),
    ))
}

/// Answers a consultation
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/consultations/{consultation_id}/answer", operation_id = "answerConsultation", tag = "consultations",
    params(("facility_id" = Uuid, Path), ("consultation_id" = Uuid, Path)), request_body = ConsultationAnswer,
    responses((status = 200, body = Consultation), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn answer(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, consultation_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<ConsultationAnswer>,
) -> ApiResult<Json<Consultation>> {
    Ok(Json(
        uc::answer(
            &app,
            &meta,
            &a.principal,
            facility_id,
            consultation_id,
            &req,
        )
        .await?,
    ))
}

/// Takes back a consultation
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/consultations/{consultation_id}/cancel", operation_id = "cancelConsultation", tag = "consultations",
    params(("facility_id" = Uuid, Path), ("consultation_id" = Uuid, Path)), request_body = VisitCancel,
    responses((status = 200, body = Consultation), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn cancel(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, consultation_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<VisitCancel>,
) -> ApiResult<Json<Consultation>> {
    Ok(Json(
        uc::cancel(
            &app,
            &meta,
            &a.principal,
            facility_id,
            consultation_id,
            &req.reason,
        )
        .await?,
    ))
}

/// Scanned documents of a patient
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/patients/{patient_id}/files", operation_id = "listPatientFiles", tag = "consultations",
    params(("facility_id" = Uuid, Path), ("patient_id" = Uuid, Path)),
    responses((status = 200, body = List<PatientFile>), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody)))]
pub async fn files(
    State(app): State<App>,
    a: Auth,
    Path((facility_id, patient_id)): Path<(Uuid, Uuid)>,
) -> ApiResult<Json<List<PatientFile>>> {
    Ok(Json(List {
        items: uc::files(&app, &a.principal, facility_id, patient_id).await?,
    }))
}

/// Adds a scanned document
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/patients/{patient_id}/files", operation_id = "addPatientFile", tag = "consultations",
    params(("facility_id" = Uuid, Path), ("patient_id" = Uuid, Path)), request_body = PatientFileInput,
    responses((status = 201, body = PatientFile), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn add_file(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, patient_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<PatientFileInput>,
) -> ApiResult<(StatusCode, Json<PatientFile>)> {
    Ok((
        StatusCode::CREATED,
        Json(uc::add_file(&app, &meta, &a.principal, facility_id, patient_id, &req).await?),
    ))
}

/// Opens a scanned document
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/files/{file_id}", operation_id = "openPatientFile", tag = "consultations",
    params(("facility_id" = Uuid, Path), ("file_id" = Uuid, Path)),
    responses((status = 200, description = "The document", content_type = "application/octet-stream"), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody)))]
pub async fn open_file(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, file_id)): Path<(Uuid, Uuid)>,
) -> ApiResult<Response> {
    let (media, content) = uc::open_file(&app, &meta, &a.principal, facility_id, file_id).await?;
    Ok(document(media, content))
}

/// A document as an answer. Shown in the page, never as a page of its own:
/// nothing in it runs.
pub(crate) fn document(media: String, content: Vec<u8>) -> Response {
    (
        [
            (header::CONTENT_TYPE, media),
            (header::CONTENT_DISPOSITION, "attachment".to_owned()),
            (
                header::CONTENT_SECURITY_POLICY,
                "default-src 'none'; sandbox".to_owned(),
            ),
        ],
        content,
    )
        .into_response()
}

/// Takes a scanned document out of the list
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/files/{file_id}/remove", operation_id = "removePatientFile", tag = "consultations",
    params(("facility_id" = Uuid, Path), ("file_id" = Uuid, Path)), request_body = VisitCancel,
    responses((status = 204), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn remove_file(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, file_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<VisitCancel>,
) -> ApiResult<StatusCode> {
    uc::remove_file(&app, &meta, &a.principal, facility_id, file_id, &req.reason).await?;
    Ok(StatusCode::NO_CONTENT)
}
