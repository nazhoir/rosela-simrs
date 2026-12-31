// SPDX-License-Identifier: AGPL-3.0-or-later
//! The laboratory: the test list, orders from the examination, the work
//! list, specimens, results and validation.

use crate::error::{ApiResult, ErrorBody};
use crate::extract::{Auth, Meta};
use axum::extract::{Path, Query, State};
use axum::routing::{get, post, put};
use axum::{Json, Router};
use http::StatusCode;
use rosela_app::App;
use rosela_app::dto::{
    CancelOrderInput, LabOrder, LabOrderEntry, LabOrderInput, LabPanel, LabPanelInput, LabQuery,
    LabTest, LabTestInput, LabTestQuery, List, ResultsInput, ValidateInput,
};
use rosela_app::usecase::lab as uc;
use uuid::Uuid;

pub fn routes() -> Router<App> {
    Router::new()
        .route(
            "/facilities/{facility_id}/lab/tests",
            get(list_tests).post(create_test),
        )
        .route(
            "/facilities/{facility_id}/lab/tests/{test_id}",
            put(update_test),
        )
        .route(
            "/facilities/{facility_id}/visits/{visit_id}/lab-orders",
            get(of_visit).post(order),
        )
        .route(
            "/facilities/{facility_id}/lab/panels",
            get(list_panels).post(create_panel),
        )
        .route(
            "/facilities/{facility_id}/lab/panels/{panel_id}",
            put(update_panel),
        )
        .route("/facilities/{facility_id}/lab/orders", get(list))
        .route(
            "/facilities/{facility_id}/lab/orders/{order_id}",
            get(get_one),
        )
        .route(
            "/facilities/{facility_id}/lab/orders/{order_id}/collect",
            post(collect),
        )
        .route(
            "/facilities/{facility_id}/lab/orders/{order_id}/results",
            put(results),
        )
        .route(
            "/facilities/{facility_id}/lab/orders/{order_id}/validate",
            post(validate),
        )
        .route(
            "/facilities/{facility_id}/lab/orders/{order_id}/cancel",
            post(cancel),
        )
}

#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/lab/tests", operation_id = "listLabTests", tag = "laboratory",
    params(("facility_id" = Uuid, Path), LabTestQuery),
    responses((status = 200, body = List<LabTest>), (status = 403, body = ErrorBody)))]
pub async fn list_tests(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Query(q): Query<LabTestQuery>,
) -> ApiResult<Json<List<LabTest>>> {
    Ok(Json(List {
        items: uc::list_tests(&app, &a.principal, facility_id, q.all).await?,
    }))
}

#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/lab/tests", operation_id = "createLabTest", tag = "laboratory",
    params(("facility_id" = Uuid, Path)), request_body = LabTestInput,
    responses((status = 201, body = LabTest), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn create_test(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Json(req): Json<LabTestInput>,
) -> ApiResult<(StatusCode, Json<LabTest>)> {
    Ok((
        StatusCode::CREATED,
        Json(uc::create_test(&app, &meta, &a.principal, facility_id, &req).await?),
    ))
}

#[utoipa::path(put, path = "/api/v1/facilities/{facility_id}/lab/tests/{test_id}", operation_id = "updateLabTest", tag = "laboratory",
    params(("facility_id" = Uuid, Path), ("test_id" = Uuid, Path)), request_body = LabTestInput,
    responses((status = 200, body = LabTest), (status = 404, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn update_test(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, id)): Path<(Uuid, Uuid)>,
    Json(req): Json<LabTestInput>,
) -> ApiResult<Json<LabTest>> {
    Ok(Json(
        uc::update_test(&app, &meta, &a.principal, facility_id, id, &req).await?,
    ))
}

/// Tests that are ordered as one
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/lab/panels", operation_id = "listLabPanels", tag = "laboratory",
    params(("facility_id" = Uuid, Path), LabTestQuery),
    responses((status = 200, body = List<LabPanel>), (status = 403, body = ErrorBody)))]
pub async fn list_panels(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Query(q): Query<LabTestQuery>,
) -> ApiResult<Json<List<LabPanel>>> {
    Ok(Json(List {
        items: uc::list_panels(&app, &a.principal, facility_id, q.all).await?,
    }))
}

#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/lab/panels", operation_id = "createLabPanel", tag = "laboratory",
    params(("facility_id" = Uuid, Path)), request_body = LabPanelInput,
    responses((status = 201, body = LabPanel), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn create_panel(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Json(req): Json<LabPanelInput>,
) -> ApiResult<(StatusCode, Json<LabPanel>)> {
    Ok((
        StatusCode::CREATED,
        Json(uc::save_panel(&app, &meta, &a.principal, facility_id, None, &req).await?),
    ))
}

#[utoipa::path(put, path = "/api/v1/facilities/{facility_id}/lab/panels/{panel_id}", operation_id = "updateLabPanel", tag = "laboratory",
    params(("facility_id" = Uuid, Path), ("panel_id" = Uuid, Path)), request_body = LabPanelInput,
    responses((status = 200, body = LabPanel), (status = 404, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn update_panel(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, id)): Path<(Uuid, Uuid)>,
    Json(req): Json<LabPanelInput>,
) -> ApiResult<Json<LabPanel>> {
    Ok(Json(
        uc::save_panel(&app, &meta, &a.principal, facility_id, Some(id), &req).await?,
    ))
}

/// Orders laboratory tests for a visit during its examination
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/visits/{visit_id}/lab-orders", operation_id = "orderLabTests", tag = "laboratory",
    params(("facility_id" = Uuid, Path), ("visit_id" = Uuid, Path)), request_body = LabOrderInput,
    responses((status = 201, body = LabOrder), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn order(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, visit_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<LabOrderInput>,
) -> ApiResult<(StatusCode, Json<LabOrder>)> {
    Ok((
        StatusCode::CREATED,
        Json(uc::order(&app, &meta, &a.principal, facility_id, visit_id, &req).await?),
    ))
}

/// The laboratory orders of a visit; results show once validated
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/visits/{visit_id}/lab-orders", operation_id = "listVisitLabOrders", tag = "laboratory",
    params(("facility_id" = Uuid, Path), ("visit_id" = Uuid, Path)),
    responses((status = 200, body = List<LabOrder>), (status = 403, body = ErrorBody)))]
pub async fn of_visit(
    State(app): State<App>,
    a: Auth,
    Path((facility_id, visit_id)): Path<(Uuid, Uuid)>,
) -> ApiResult<Json<List<LabOrder>>> {
    Ok(Json(List {
        items: uc::of_visit(&app, &a.principal, facility_id, visit_id).await?,
    }))
}

/// The laboratory's orders of a day, newest first
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/lab/orders", operation_id = "listLabOrders", tag = "laboratory",
    params(("facility_id" = Uuid, Path), LabQuery),
    responses((status = 200, body = List<LabOrderEntry>), (status = 403, body = ErrorBody)))]
pub async fn list(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Query(q): Query<LabQuery>,
) -> ApiResult<Json<List<LabOrderEntry>>> {
    Ok(Json(List {
        items: uc::work_list(&app, &a.principal, facility_id, &q).await?,
    }))
}

#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/lab/orders/{order_id}", operation_id = "getLabOrder", tag = "laboratory",
    params(("facility_id" = Uuid, Path), ("order_id" = Uuid, Path)),
    responses((status = 200, body = LabOrder), (status = 404, body = ErrorBody)))]
pub async fn get_one(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, id)): Path<(Uuid, Uuid)>,
) -> ApiResult<Json<LabOrder>> {
    Ok(Json(
        uc::get(&app, &meta, &a.principal, facility_id, id).await?,
    ))
}

/// The specimen was taken and labelled
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/lab/orders/{order_id}/collect", operation_id = "collectLabSpecimen", tag = "laboratory",
    params(("facility_id" = Uuid, Path), ("order_id" = Uuid, Path)),
    responses((status = 200, body = LabOrder), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody)))]
pub async fn collect(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, id)): Path<(Uuid, Uuid)>,
) -> ApiResult<Json<LabOrder>> {
    Ok(Json(
        uc::collect(&app, &meta, &a.principal, facility_id, id).await?,
    ))
}

/// Enters results; after validation each change is a correction with a reason
#[utoipa::path(put, path = "/api/v1/facilities/{facility_id}/lab/orders/{order_id}/results", operation_id = "enterLabResults", tag = "laboratory",
    params(("facility_id" = Uuid, Path), ("order_id" = Uuid, Path)), request_body = ResultsInput,
    responses((status = 200, body = LabOrder), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn results(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, id)): Path<(Uuid, Uuid)>,
    Json(req): Json<ResultsInput>,
) -> ApiResult<Json<LabOrder>> {
    Ok(Json(
        uc::enter_results(&app, &meta, &a.principal, facility_id, id, &req).await?,
    ))
}

/// Validates and releases the results
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/lab/orders/{order_id}/validate", operation_id = "validateLabOrder", tag = "laboratory",
    params(("facility_id" = Uuid, Path), ("order_id" = Uuid, Path)), request_body = ValidateInput,
    responses((status = 200, body = LabOrder), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody)))]
pub async fn validate(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, id)): Path<(Uuid, Uuid)>,
    Json(req): Json<ValidateInput>,
) -> ApiResult<Json<LabOrder>> {
    Ok(Json(
        uc::validate(&app, &meta, &a.principal, facility_id, id, &req).await?,
    ))
}

/// Cancels an order without released results; it is not charged
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/lab/orders/{order_id}/cancel", operation_id = "cancelLabOrder", tag = "laboratory",
    params(("facility_id" = Uuid, Path), ("order_id" = Uuid, Path)), request_body = CancelOrderInput,
    responses((status = 200, body = LabOrder), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody)))]
pub async fn cancel(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, id)): Path<(Uuid, Uuid)>,
    Json(req): Json<CancelOrderInput>,
) -> ApiResult<Json<LabOrder>> {
    Ok(Json(
        uc::cancel(&app, &meta, &a.principal, facility_id, id, &req).await?,
    ))
}
