// SPDX-License-Identifier: AGPL-3.0-or-later
//! Quality and safety: incidents, audits, surveillance and sanitation.

use crate::error::{ApiResult, ErrorBody};
use crate::extract::{Auth, Meta};
use axum::extract::{Path, Query, State};
use axum::routing::{get, post};
use axum::{Json, Router};
use http::StatusCode;
use rosela_app::App;
use rosela_app::dto::{
    FollowUpInput, FormAnswers, FormCheck, FormVoid, List, QualityEntry, QualityInput,
    QualityQuery, QualityRecord, QualitySummary, QualitySummaryQuery,
};
use rosela_app::usecase::quality as uc;
use uuid::Uuid;

pub fn routes() -> Router<App> {
    Router::new()
        .route(
            "/facilities/{facility_id}/quality/forms/{code}/evaluate",
            post(evaluate),
        )
        .route(
            "/facilities/{facility_id}/quality/records",
            get(list).post(create),
        )
        .route(
            "/facilities/{facility_id}/quality/records/{record_id}",
            get(record),
        )
        .route(
            "/facilities/{facility_id}/quality/records/{record_id}/follow-ups",
            post(follow_up),
        )
        .route(
            "/facilities/{facility_id}/quality/records/{record_id}/void",
            post(void),
        )
        .route("/facilities/{facility_id}/quality/summary", get(summary))
}

/// Checks and grades answers without saving them
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/quality/forms/{code}/evaluate", operation_id = "evaluateQualityForm", tag = "quality",
    params(("facility_id" = Uuid, Path), ("code" = String, Path)), request_body = FormAnswers,
    responses((status = 200, body = FormCheck), (status = 404, body = ErrorBody)))]
pub async fn evaluate(
    a: Auth,
    Path((facility_id, code)): Path<(Uuid, String)>,
    Json(req): Json<FormAnswers>,
) -> ApiResult<Json<FormCheck>> {
    Ok(Json(uc::evaluate(&a.principal, facility_id, &code, &req)?))
}

/// The records of a period; without the right to read all, one's own
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/quality/records", operation_id = "listQualityRecords", tag = "quality",
    params(("facility_id" = Uuid, Path), QualityQuery),
    responses((status = 200, body = List<QualityEntry>), (status = 403, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn list(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Query(q): Query<QualityQuery>,
) -> ApiResult<Json<List<QualityEntry>>> {
    Ok(Json(List {
        items: uc::list(&app, &a.principal, facility_id, &q).await?,
    }))
}

/// Records an incident, audit, surveillance day or sanitation reading
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/quality/records", operation_id = "createQualityRecord", tag = "quality",
    params(("facility_id" = Uuid, Path)), request_body = QualityInput,
    responses((status = 201, body = QualityRecord), (status = 404, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn create(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Json(req): Json<QualityInput>,
) -> ApiResult<(StatusCode, Json<QualityRecord>)> {
    Ok((
        StatusCode::CREATED,
        Json(uc::create(&app, &meta, &a.principal, facility_id, &req).await?),
    ))
}

/// One record with what was done about it
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/quality/records/{record_id}", operation_id = "getQualityRecord", tag = "quality",
    params(("facility_id" = Uuid, Path), ("record_id" = Uuid, Path)),
    responses((status = 200, body = QualityRecord), (status = 404, body = ErrorBody)))]
pub async fn record(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, record_id)): Path<(Uuid, Uuid)>,
) -> ApiResult<Json<QualityRecord>> {
    Ok(Json(
        uc::get(&app, &meta, &a.principal, facility_id, record_id).await?,
    ))
}

/// Adds what was found or done about an incident, and closes it if asked
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/quality/records/{record_id}/follow-ups", operation_id = "followUpQualityRecord", tag = "quality",
    params(("facility_id" = Uuid, Path), ("record_id" = Uuid, Path)), request_body = FollowUpInput,
    responses((status = 200, body = QualityRecord), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn follow_up(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, record_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<FollowUpInput>,
) -> ApiResult<Json<QualityRecord>> {
    Ok(Json(
        uc::follow_up(&app, &meta, &a.principal, facility_id, record_id, &req).await?,
    ))
}

/// Marks a record as entered in error
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/quality/records/{record_id}/void", operation_id = "voidQualityRecord", tag = "quality",
    params(("facility_id" = Uuid, Path), ("record_id" = Uuid, Path)), request_body = FormVoid,
    responses((status = 200, body = QualityRecord), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn void(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, record_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<FormVoid>,
) -> ApiResult<Json<QualityRecord>> {
    Ok(Json(
        uc::void(&app, &meta, &a.principal, facility_id, record_id, &req).await?,
    ))
}

/// Counts, sums and rates of a form over time
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/quality/summary", operation_id = "getQualitySummary", tag = "quality",
    params(("facility_id" = Uuid, Path), QualitySummaryQuery),
    responses((status = 200, body = QualitySummary), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn summary(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Query(q): Query<QualitySummaryQuery>,
) -> ApiResult<Json<QualitySummary>> {
    Ok(Json(
        uc::summary(&app, &a.principal, facility_id, &q).await?,
    ))
}
