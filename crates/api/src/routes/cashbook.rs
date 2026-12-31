// SPDX-License-Identifier: AGPL-3.0-or-later
//! The daily cash book and requests for a budget.

use crate::error::{ApiResult, ErrorBody};
use crate::extract::{Auth, Meta};
use axum::extract::{Path, Query, State};
use axum::routing::{get, post, put};
use axum::{Json, Router};
use http::StatusCode;
use rosela_app::App;
use rosela_app::dto::{
    CashCategory, CashCategoryInput, CashEntry, CashEntryInput, CashEntryVoid, CostRequest,
    CostRequestDecision, CostRequestDetail, CostRequestInput, CostRequestPayment, CostRequestQuery,
    List, PeriodQuery,
};
use rosela_app::usecase::cashbook as uc;
use uuid::Uuid;

pub fn routes() -> Router<App> {
    Router::new()
        .route(
            "/facilities/{facility_id}/cash-categories",
            get(categories).post(create_category),
        )
        .route(
            "/facilities/{facility_id}/cash-categories/{category_id}",
            put(update_category),
        )
        .route(
            "/facilities/{facility_id}/cash-entries",
            get(entries).post(create_entry),
        )
        .route(
            "/facilities/{facility_id}/cash-entries/{entry_id}/void",
            post(void_entry),
        )
        .route(
            "/facilities/{facility_id}/cost-requests",
            get(requests).post(create_request),
        )
        .route(
            "/facilities/{facility_id}/cost-requests/{request_id}",
            get(request),
        )
        .route(
            "/facilities/{facility_id}/cost-requests/{request_id}/decision",
            post(decide_request),
        )
        .route(
            "/facilities/{facility_id}/cost-requests/{request_id}/cancel",
            post(cancel_request),
        )
        .route(
            "/facilities/{facility_id}/cost-requests/{request_id}/payment",
            post(pay_request),
        )
}

/// Categories of the cash book
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/cash-categories", operation_id = "listCashCategories", tag = "finance",
    params(("facility_id" = Uuid, Path)),
    responses((status = 200, body = List<CashCategory>), (status = 403, body = ErrorBody)))]
pub async fn categories(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
) -> ApiResult<Json<List<CashCategory>>> {
    Ok(Json(List {
        items: uc::categories(&app, &a.principal, facility_id).await?,
    }))
}

/// Adds a category to the cash book
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/cash-categories", operation_id = "createCashCategory", tag = "finance",
    params(("facility_id" = Uuid, Path)), request_body = CashCategoryInput,
    responses((status = 201, body = CashCategory), (status = 403, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn create_category(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Json(req): Json<CashCategoryInput>,
) -> ApiResult<(StatusCode, Json<CashCategory>)> {
    Ok((
        StatusCode::CREATED,
        Json(uc::save_category(&app, &meta, &a.principal, facility_id, None, &req).await?),
    ))
}

/// Changes a category of the cash book
#[utoipa::path(put, path = "/api/v1/facilities/{facility_id}/cash-categories/{category_id}", operation_id = "updateCashCategory", tag = "finance",
    params(("facility_id" = Uuid, Path), ("category_id" = Uuid, Path)), request_body = CashCategoryInput,
    responses((status = 200, body = CashCategory), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn update_category(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, category_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<CashCategoryInput>,
) -> ApiResult<Json<CashCategory>> {
    Ok(Json(
        uc::save_category(
            &app,
            &meta,
            &a.principal,
            facility_id,
            Some(category_id),
            &req,
        )
        .await?,
    ))
}

/// The cash book of a period
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/cash-entries", operation_id = "listCashEntries", tag = "finance",
    params(("facility_id" = Uuid, Path), PeriodQuery),
    responses((status = 200, body = List<CashEntry>), (status = 403, body = ErrorBody)))]
pub async fn entries(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Query(q): Query<PeriodQuery>,
) -> ApiResult<Json<List<CashEntry>>> {
    Ok(Json(List {
        items: uc::entries(&app, &a.principal, facility_id, &q).await?,
    }))
}

/// Records other income or an expense
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/cash-entries", operation_id = "createCashEntry", tag = "finance",
    params(("facility_id" = Uuid, Path)), request_body = CashEntryInput,
    responses((status = 201, body = CashEntry), (status = 403, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn create_entry(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Json(req): Json<CashEntryInput>,
) -> ApiResult<(StatusCode, Json<CashEntry>)> {
    Ok((
        StatusCode::CREATED,
        Json(uc::create_entry(&app, &meta, &a.principal, facility_id, &req).await?),
    ))
}

/// Cancels an entry of the cash book
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/cash-entries/{entry_id}/void", operation_id = "voidCashEntry", tag = "finance",
    params(("facility_id" = Uuid, Path), ("entry_id" = Uuid, Path)), request_body = CashEntryVoid,
    responses((status = 200, body = CashEntry), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn void_entry(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, entry_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<CashEntryVoid>,
) -> ApiResult<Json<CashEntry>> {
    Ok(Json(
        uc::void_entry(&app, &meta, &a.principal, facility_id, entry_id, &req).await?,
    ))
}

/// Requests for a budget: all of them, or only your own
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/cost-requests", operation_id = "listCostRequests", tag = "finance",
    params(("facility_id" = Uuid, Path), CostRequestQuery),
    responses((status = 200, body = List<CostRequest>), (status = 403, body = ErrorBody)))]
pub async fn requests(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Query(q): Query<CostRequestQuery>,
) -> ApiResult<Json<List<CostRequest>>> {
    Ok(Json(List {
        items: uc::requests(&app, &a.principal, facility_id, &q).await?,
    }))
}

/// Asks for a budget
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/cost-requests", operation_id = "createCostRequest", tag = "finance",
    params(("facility_id" = Uuid, Path)), request_body = CostRequestInput,
    responses((status = 201, body = CostRequestDetail), (status = 403, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn create_request(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Json(req): Json<CostRequestInput>,
) -> ApiResult<(StatusCode, Json<CostRequestDetail>)> {
    Ok((
        StatusCode::CREATED,
        Json(uc::create_request(&app, &meta, &a.principal, facility_id, &req).await?),
    ))
}

/// A request for a budget with its lines
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/cost-requests/{request_id}", operation_id = "getCostRequest", tag = "finance",
    params(("facility_id" = Uuid, Path), ("request_id" = Uuid, Path)),
    responses((status = 200, body = CostRequestDetail), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody)))]
pub async fn request(
    State(app): State<App>,
    a: Auth,
    Path((facility_id, request_id)): Path<(Uuid, Uuid)>,
) -> ApiResult<Json<CostRequestDetail>> {
    Ok(Json(
        uc::request(&app, &a.principal, facility_id, request_id).await?,
    ))
}

/// Approves or refuses a request
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/cost-requests/{request_id}/decision", operation_id = "decideCostRequest", tag = "finance",
    params(("facility_id" = Uuid, Path), ("request_id" = Uuid, Path)), request_body = CostRequestDecision,
    responses((status = 200, body = CostRequestDetail), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn decide_request(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, request_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<CostRequestDecision>,
) -> ApiResult<Json<CostRequestDetail>> {
    Ok(Json(
        uc::decide_request(&app, &meta, &a.principal, facility_id, request_id, &req).await?,
    ))
}

/// Takes back a request that was not paid out
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/cost-requests/{request_id}/cancel", operation_id = "cancelCostRequest", tag = "finance",
    params(("facility_id" = Uuid, Path), ("request_id" = Uuid, Path)),
    responses((status = 200, body = CostRequestDetail), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn cancel_request(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, request_id)): Path<(Uuid, Uuid)>,
) -> ApiResult<Json<CostRequestDetail>> {
    Ok(Json(
        uc::cancel_request(&app, &meta, &a.principal, facility_id, request_id).await?,
    ))
}

/// Pays out an approved request
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/cost-requests/{request_id}/payment", operation_id = "payCostRequest", tag = "finance",
    params(("facility_id" = Uuid, Path), ("request_id" = Uuid, Path)), request_body = CostRequestPayment,
    responses((status = 200, body = CostRequestDetail), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn pay_request(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, request_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<CostRequestPayment>,
) -> ApiResult<Json<CostRequestDetail>> {
    Ok(Json(
        uc::pay_request(&app, &meta, &a.principal, facility_id, request_id, &req).await?,
    ))
}
