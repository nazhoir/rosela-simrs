// SPDX-License-Identifier: AGPL-3.0-or-later
//! Radiology: examinations, orders, the modality worklist, performing,
//! reports and the PACS viewer setting.

use crate::error::{ApiResult, ErrorBody};
use crate::extract::{Auth, Meta};
use axum::extract::{Path, Query, State};
use axum::routing::{get, post, put};
use axum::{Json, Router};
use http::StatusCode;
use rosela_app::App;
use rosela_app::dto::{
    CancelOrderInput, List, PerformInput, RadiologyExam, RadiologyExamInput, RadiologyExamQuery,
    RadiologyOrder, RadiologyOrderInput, RadiologyQuery, RadiologySettings, ReportInput,
};
use rosela_app::usecase::radiology as uc;
use uuid::Uuid;

pub fn routes() -> Router<App> {
    Router::new()
        .route(
            "/facilities/{facility_id}/radiology/exams",
            get(list_exams).post(create_exam),
        )
        .route(
            "/facilities/{facility_id}/radiology/exams/{exam_id}",
            put(update_exam),
        )
        .route(
            "/facilities/{facility_id}/radiology/settings",
            get(settings).put(save_settings),
        )
        .route(
            "/facilities/{facility_id}/visits/{visit_id}/radiology-orders",
            get(of_visit).post(order),
        )
        .route("/facilities/{facility_id}/radiology/orders", get(list))
        .route(
            "/facilities/{facility_id}/radiology/orders/{order_id}",
            get(get_one),
        )
        .route(
            "/facilities/{facility_id}/radiology/orders/{order_id}/perform",
            post(perform),
        )
        .route(
            "/facilities/{facility_id}/radiology/orders/{order_id}/report",
            post(report),
        )
        .route(
            "/facilities/{facility_id}/radiology/orders/{order_id}/cancel",
            post(cancel),
        )
}

#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/radiology/exams", operation_id = "listRadiologyExams", tag = "radiology",
    params(("facility_id" = Uuid, Path), RadiologyExamQuery),
    responses((status = 200, body = List<RadiologyExam>), (status = 403, body = ErrorBody)))]
pub async fn list_exams(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Query(q): Query<RadiologyExamQuery>,
) -> ApiResult<Json<List<RadiologyExam>>> {
    Ok(Json(List {
        items: uc::list_exams(&app, &a.principal, facility_id, q.all).await?,
    }))
}

#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/radiology/exams", operation_id = "createRadiologyExam", tag = "radiology",
    params(("facility_id" = Uuid, Path)), request_body = RadiologyExamInput,
    responses((status = 201, body = RadiologyExam), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn create_exam(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Json(req): Json<RadiologyExamInput>,
) -> ApiResult<(StatusCode, Json<RadiologyExam>)> {
    Ok((
        StatusCode::CREATED,
        Json(uc::create_exam(&app, &meta, &a.principal, facility_id, &req).await?),
    ))
}

#[utoipa::path(put, path = "/api/v1/facilities/{facility_id}/radiology/exams/{exam_id}", operation_id = "updateRadiologyExam", tag = "radiology",
    params(("facility_id" = Uuid, Path), ("exam_id" = Uuid, Path)), request_body = RadiologyExamInput,
    responses((status = 200, body = RadiologyExam), (status = 404, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn update_exam(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, id)): Path<(Uuid, Uuid)>,
    Json(req): Json<RadiologyExamInput>,
) -> ApiResult<Json<RadiologyExam>> {
    Ok(Json(
        uc::update_exam(&app, &meta, &a.principal, facility_id, id, &req).await?,
    ))
}

#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/radiology/settings", operation_id = "getRadiologySettings", tag = "radiology",
    params(("facility_id" = Uuid, Path)),
    responses((status = 200, body = RadiologySettings), (status = 403, body = ErrorBody)))]
pub async fn settings(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
) -> ApiResult<Json<RadiologySettings>> {
    Ok(Json(uc::settings(&app, &a.principal, facility_id).await?))
}

/// Sets the PACS viewer URL template (`{accession}`, `{study_uid}`)
#[utoipa::path(put, path = "/api/v1/facilities/{facility_id}/radiology/settings", operation_id = "saveRadiologySettings", tag = "radiology",
    params(("facility_id" = Uuid, Path)), request_body = RadiologySettings,
    responses((status = 200, body = RadiologySettings), (status = 422, body = ErrorBody)))]
pub async fn save_settings(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Json(req): Json<RadiologySettings>,
) -> ApiResult<Json<RadiologySettings>> {
    Ok(Json(
        uc::save_settings(&app, &meta, &a.principal, facility_id, &req).await?,
    ))
}

/// Orders radiology examinations for a visit, one order per examination
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/visits/{visit_id}/radiology-orders", operation_id = "orderRadiology", tag = "radiology",
    params(("facility_id" = Uuid, Path), ("visit_id" = Uuid, Path)), request_body = RadiologyOrderInput,
    responses((status = 201, body = List<RadiologyOrder>), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn order(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, visit_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<RadiologyOrderInput>,
) -> ApiResult<(StatusCode, Json<List<RadiologyOrder>>)> {
    Ok((
        StatusCode::CREATED,
        Json(List {
            items: uc::order(&app, &meta, &a.principal, facility_id, visit_id, &req).await?,
        }),
    ))
}

#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/visits/{visit_id}/radiology-orders", operation_id = "listVisitRadiologyOrders", tag = "radiology",
    params(("facility_id" = Uuid, Path), ("visit_id" = Uuid, Path)),
    responses((status = 200, body = List<RadiologyOrder>), (status = 403, body = ErrorBody)))]
pub async fn of_visit(
    State(app): State<App>,
    a: Auth,
    Path((facility_id, visit_id)): Path<(Uuid, Uuid)>,
) -> ApiResult<Json<List<RadiologyOrder>>> {
    Ok(Json(List {
        items: uc::of_visit(&app, &a.principal, facility_id, visit_id).await?,
    }))
}

/// Orders of a day; with `status=ordered` and `modality`, the worklist a
/// PACS or RIS bridge turns into a DICOM Modality Worklist
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/radiology/orders", operation_id = "listRadiologyOrders", tag = "radiology",
    params(("facility_id" = Uuid, Path), RadiologyQuery),
    responses((status = 200, body = List<RadiologyOrder>), (status = 403, body = ErrorBody)))]
pub async fn list(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Query(q): Query<RadiologyQuery>,
) -> ApiResult<Json<List<RadiologyOrder>>> {
    Ok(Json(List {
        items: uc::work_list(&app, &a.principal, facility_id, &q).await?,
    }))
}

#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/radiology/orders/{order_id}", operation_id = "getRadiologyOrder", tag = "radiology",
    params(("facility_id" = Uuid, Path), ("order_id" = Uuid, Path)),
    responses((status = 200, body = RadiologyOrder), (status = 404, body = ErrorBody)))]
pub async fn get_one(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, id)): Path<(Uuid, Uuid)>,
) -> ApiResult<Json<RadiologyOrder>> {
    Ok(Json(
        uc::get(&app, &meta, &a.principal, facility_id, id).await?,
    ))
}

#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/radiology/orders/{order_id}/perform", operation_id = "performRadiology", tag = "radiology",
    params(("facility_id" = Uuid, Path), ("order_id" = Uuid, Path)), request_body = PerformInput,
    responses((status = 200, body = RadiologyOrder), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn perform(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, id)): Path<(Uuid, Uuid)>,
    Json(req): Json<PerformInput>,
) -> ApiResult<Json<RadiologyOrder>> {
    Ok(Json(
        uc::perform(&app, &meta, &a.principal, facility_id, id, &req).await?,
    ))
}

/// Writes the radiologist's report, or an addendum with a reason
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/radiology/orders/{order_id}/report", operation_id = "reportRadiology", tag = "radiology",
    params(("facility_id" = Uuid, Path), ("order_id" = Uuid, Path)), request_body = ReportInput,
    responses((status = 200, body = RadiologyOrder), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn report(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, id)): Path<(Uuid, Uuid)>,
    Json(req): Json<ReportInput>,
) -> ApiResult<Json<RadiologyOrder>> {
    Ok(Json(
        uc::report(&app, &meta, &a.principal, facility_id, id, &req).await?,
    ))
}

#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/radiology/orders/{order_id}/cancel", operation_id = "cancelRadiologyOrder", tag = "radiology",
    params(("facility_id" = Uuid, Path), ("order_id" = Uuid, Path)), request_body = CancelOrderInput,
    responses((status = 200, body = RadiologyOrder), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody)))]
pub async fn cancel(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, id)): Path<(Uuid, Uuid)>,
    Json(req): Json<CancelOrderInput>,
) -> ApiResult<Json<RadiologyOrder>> {
    Ok(Json(
        uc::cancel(&app, &meta, &a.principal, facility_id, id, &req).await?,
    ))
}
