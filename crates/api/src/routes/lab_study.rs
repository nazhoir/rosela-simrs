// SPDX-License-Identifier: AGPL-3.0-or-later
//! Anatomical pathology and microbiology: examinations, studies, reports
//! and the antibiogram.

use crate::error::{ApiResult, ErrorBody};
use crate::extract::{Auth, Meta};
use axum::extract::{Path, Query, State};
use axum::routing::{get, post, put};
use axum::{Json, Router};
use http::StatusCode;
use rosela_app::App;
use rosela_app::dto::{
    Antibiogram, AntibiogramQuery, CancelOrderInput, List, MicrobiologyTerms, ReceiveInput, Study,
    StudyExam, StudyExamInput, StudyExamQuery, StudyInput, StudyQuery, StudyReportInput,
};
use rosela_app::usecase::lab_study as uc;
use uuid::Uuid;

pub fn routes() -> Router<App> {
    Router::new()
        .route(
            "/facilities/{facility_id}/lab/study-exams",
            get(list_exams).post(create_exam),
        )
        .route(
            "/facilities/{facility_id}/lab/study-exams/{exam_id}",
            put(update_exam),
        )
        .route(
            "/facilities/{facility_id}/visits/{visit_id}/lab-studies",
            get(visit_studies).post(order),
        )
        .route("/facilities/{facility_id}/lab/studies", get(list))
        .route(
            "/facilities/{facility_id}/lab/studies/{study_id}",
            get(study),
        )
        .route(
            "/facilities/{facility_id}/lab/studies/{study_id}/receive",
            post(receive),
        )
        .route(
            "/facilities/{facility_id}/lab/studies/{study_id}/report",
            put(report),
        )
        .route(
            "/facilities/{facility_id}/lab/studies/{study_id}/cancel",
            post(cancel),
        )
        .route(
            "/facilities/{facility_id}/lab/antibiogram",
            get(antibiogram),
        )
        .route(
            "/facilities/{facility_id}/lab/microbiology-terms",
            get(terms),
        )
}

/// The examinations of pathology and microbiology
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/lab/study-exams", operation_id = "listStudyExams", tag = "laboratory",
    params(("facility_id" = Uuid, Path), StudyExamQuery),
    responses((status = 200, body = List<StudyExam>), (status = 403, body = ErrorBody)))]
pub async fn list_exams(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Query(q): Query<StudyExamQuery>,
) -> ApiResult<Json<List<StudyExam>>> {
    Ok(Json(List {
        items: uc::list_exams(&app, &a.principal, facility_id, q.all).await?,
    }))
}

/// Adds an examination
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/lab/study-exams", operation_id = "createStudyExam", tag = "laboratory",
    params(("facility_id" = Uuid, Path)), request_body = StudyExamInput,
    responses((status = 201, body = StudyExam), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn create_exam(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Json(req): Json<StudyExamInput>,
) -> ApiResult<(StatusCode, Json<StudyExam>)> {
    Ok((
        StatusCode::CREATED,
        Json(uc::save_exam(&app, &meta, &a.principal, facility_id, None, &req).await?),
    ))
}

/// Changes an examination
#[utoipa::path(put, path = "/api/v1/facilities/{facility_id}/lab/study-exams/{exam_id}", operation_id = "updateStudyExam", tag = "laboratory",
    params(("facility_id" = Uuid, Path), ("exam_id" = Uuid, Path)), request_body = StudyExamInput,
    responses((status = 200, body = StudyExam), (status = 404, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn update_exam(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, id)): Path<(Uuid, Uuid)>,
    Json(req): Json<StudyExamInput>,
) -> ApiResult<Json<StudyExam>> {
    Ok(Json(
        uc::save_exam(&app, &meta, &a.principal, facility_id, Some(id), &req).await?,
    ))
}

/// Orders the examination of a specimen
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/visits/{visit_id}/lab-studies", operation_id = "orderStudy", tag = "laboratory",
    params(("facility_id" = Uuid, Path), ("visit_id" = Uuid, Path)), request_body = StudyInput,
    responses((status = 201, body = Study), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn order(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, id)): Path<(Uuid, Uuid)>,
    Json(req): Json<StudyInput>,
) -> ApiResult<(StatusCode, Json<Study>)> {
    Ok((
        StatusCode::CREATED,
        Json(uc::order(&app, &meta, &a.principal, facility_id, id, &req).await?),
    ))
}

/// The pathology and microbiology studies of a visit
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/visits/{visit_id}/lab-studies", operation_id = "listVisitStudies", tag = "laboratory",
    params(("facility_id" = Uuid, Path), ("visit_id" = Uuid, Path)),
    responses((status = 200, body = List<Study>), (status = 403, body = ErrorBody)))]
pub async fn visit_studies(
    State(app): State<App>,
    a: Auth,
    Path((facility_id, id)): Path<(Uuid, Uuid)>,
) -> ApiResult<Json<List<Study>>> {
    Ok(Json(List {
        items: uc::of_visit(&app, &a.principal, facility_id, id).await?,
    }))
}

/// Open studies, or those ordered in a period
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/lab/studies", operation_id = "listStudies", tag = "laboratory",
    params(("facility_id" = Uuid, Path), StudyQuery),
    responses((status = 200, body = List<Study>), (status = 403, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn list(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Query(q): Query<StudyQuery>,
) -> ApiResult<Json<List<Study>>> {
    Ok(Json(List {
        items: uc::work_list(&app, &a.principal, facility_id, &q).await?,
    }))
}

/// One study with its reports
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/lab/studies/{study_id}", operation_id = "getStudy", tag = "laboratory",
    params(("facility_id" = Uuid, Path), ("study_id" = Uuid, Path)),
    responses((status = 200, body = Study), (status = 404, body = ErrorBody)))]
pub async fn study(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, id)): Path<(Uuid, Uuid)>,
) -> ApiResult<Json<Study>> {
    Ok(Json(
        uc::get(&app, &meta, &a.principal, facility_id, id).await?,
    ))
}

/// The specimen reached the laboratory
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/lab/studies/{study_id}/receive", operation_id = "receiveSpecimen", tag = "laboratory",
    params(("facility_id" = Uuid, Path), ("study_id" = Uuid, Path)), request_body = ReceiveInput,
    responses((status = 200, body = Study), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody)))]
pub async fn receive(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, id)): Path<(Uuid, Uuid)>,
    Json(req): Json<ReceiveInput>,
) -> ApiResult<Json<Study>> {
    Ok(Json(
        uc::receive(&app, &meta, &a.principal, facility_id, id, &req).await?,
    ))
}

/// Saves the report as a draft, or releases it
#[utoipa::path(put, path = "/api/v1/facilities/{facility_id}/lab/studies/{study_id}/report", operation_id = "reportStudy", tag = "laboratory",
    params(("facility_id" = Uuid, Path), ("study_id" = Uuid, Path)), request_body = StudyReportInput,
    responses((status = 200, body = Study), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn report(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, id)): Path<(Uuid, Uuid)>,
    Json(req): Json<StudyReportInput>,
) -> ApiResult<Json<Study>> {
    Ok(Json(
        uc::report(&app, &meta, &a.principal, facility_id, id, &req).await?,
    ))
}

/// Cancels a study that has no released report
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/lab/studies/{study_id}/cancel", operation_id = "cancelStudy", tag = "laboratory",
    params(("facility_id" = Uuid, Path), ("study_id" = Uuid, Path)), request_body = CancelOrderInput,
    responses((status = 200, body = Study), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn cancel(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, id)): Path<(Uuid, Uuid)>,
    Json(req): Json<CancelOrderInput>,
) -> ApiResult<Json<Study>> {
    Ok(Json(
        uc::cancel(&app, &meta, &a.principal, facility_id, id, &req).await?,
    ))
}

/// Susceptibility per organism over a period
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/lab/antibiogram", operation_id = "getAntibiogram", tag = "laboratory",
    params(("facility_id" = Uuid, Path), AntibiogramQuery),
    responses((status = 200, body = Antibiogram), (status = 422, body = ErrorBody)))]
pub async fn antibiogram(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Query(q): Query<AntibiogramQuery>,
) -> ApiResult<Json<Antibiogram>> {
    Ok(Json(
        uc::antibiogram(&app, &a.principal, facility_id, &q).await?,
    ))
}

/// Organisms and antibiotics reported before
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/lab/microbiology-terms", operation_id = "getMicrobiologyTerms", tag = "laboratory",
    params(("facility_id" = Uuid, Path)),
    responses((status = 200, body = MicrobiologyTerms), (status = 403, body = ErrorBody)))]
pub async fn terms(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
) -> ApiResult<Json<MicrobiologyTerms>> {
    Ok(Json(uc::terms(&app, &a.principal, facility_id).await?))
}
