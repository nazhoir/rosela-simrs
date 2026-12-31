// SPDX-License-Identifier: AGPL-3.0-or-later
//! The work of the pharmacy store.

use crate::error::{ApiResult, ErrorBody};
use crate::extract::{Auth, Meta};
use axum::extract::{Path, Query, State};
use axum::routing::{get, post};
use axum::{Json, Router};
use http::StatusCode;
use rosela_app::App;
use rosela_app::dto::{
    DisposalInput, DrugIndicators, GrantInput, IssueInput, List, PeriodQuery, PlanLine, PlanQuery,
    ReceiptCheckInput, StockDocumentDetail, StockRequest, StockRequestDetail, StockRequestEnd,
    StockRequestGrant, StockRequestInput, StockRequestQuery, SupplierReturnInput,
};
use rosela_app::usecase::store_work as uc;
use uuid::Uuid;

pub fn routes() -> Router<App> {
    Router::new()
        .route("/facilities/{facility_id}/pharmacy/grants", post(grant))
        .route("/facilities/{facility_id}/pharmacy/issues", post(issue))
        .route(
            "/facilities/{facility_id}/pharmacy/disposals",
            post(dispose),
        )
        .route(
            "/facilities/{facility_id}/pharmacy/supplier-returns",
            post(return_to_supplier),
        )
        .route(
            "/facilities/{facility_id}/pharmacy/receipts/{receipt_id}/check",
            post(check_receipt),
        )
        .route(
            "/facilities/{facility_id}/pharmacy/stock-requests",
            get(requests).post(create_request),
        )
        .route(
            "/facilities/{facility_id}/pharmacy/stock-requests/{request_id}",
            get(request),
        )
        .route(
            "/facilities/{facility_id}/pharmacy/stock-requests/{request_id}/hand-over",
            post(fulfil),
        )
        .route(
            "/facilities/{facility_id}/pharmacy/stock-requests/{request_id}/reject",
            post(reject),
        )
        .route(
            "/facilities/{facility_id}/pharmacy/stock-requests/{request_id}/cancel",
            post(cancel),
        )
        .route("/facilities/{facility_id}/pharmacy/planning", get(plan))
        .route(
            "/facilities/{facility_id}/pharmacy/indicators",
            get(indicators),
        )
}

/// Goods given to the facility
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/pharmacy/grants", operation_id = "grantStock", tag = "stock",
    params(("facility_id" = Uuid, Path)), request_body = GrantInput,
    responses((status = 201, body = StockDocumentDetail), (status = 403, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn grant(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Json(req): Json<GrantInput>,
) -> ApiResult<(StatusCode, Json<StockDocumentDetail>)> {
    Ok((
        StatusCode::CREATED,
        Json(uc::grant(&app, &meta, &a.principal, facility_id, &req).await?),
    ))
}

/// Hand goods to a unit
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/pharmacy/issues", operation_id = "issueStock", tag = "stock",
    params(("facility_id" = Uuid, Path)), request_body = IssueInput,
    responses((status = 201, body = StockDocumentDetail), (status = 403, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn issue(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Json(req): Json<IssueInput>,
) -> ApiResult<(StatusCode, Json<StockDocumentDetail>)> {
    Ok((
        StatusCode::CREATED,
        Json(uc::issue(&app, &meta, &a.principal, facility_id, &req).await?),
    ))
}

/// Goods that are damaged, expired or lost
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/pharmacy/disposals", operation_id = "disposeStock", tag = "stock",
    params(("facility_id" = Uuid, Path)), request_body = DisposalInput,
    responses((status = 201, body = StockDocumentDetail), (status = 403, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn dispose(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Json(req): Json<DisposalInput>,
) -> ApiResult<(StatusCode, Json<StockDocumentDetail>)> {
    Ok((
        StatusCode::CREATED,
        Json(uc::dispose(&app, &meta, &a.principal, facility_id, &req).await?),
    ))
}

/// Goods that go back to their supplier
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/pharmacy/supplier-returns", operation_id = "returnToSupplier", tag = "stock",
    params(("facility_id" = Uuid, Path)), request_body = SupplierReturnInput,
    responses((status = 201, body = StockDocumentDetail), (status = 403, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn return_to_supplier(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Json(req): Json<SupplierReturnInput>,
) -> ApiResult<(StatusCode, Json<StockDocumentDetail>)> {
    Ok((
        StatusCode::CREATED,
        Json(uc::return_to_supplier(&app, &meta, &a.principal, facility_id, &req).await?),
    ))
}

/// Check a receipt someone else took in
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/pharmacy/receipts/{receipt_id}/check", operation_id = "checkReceipt", tag = "stock",
    params(("facility_id" = Uuid, Path), ("receipt_id" = Uuid, Path)), request_body = ReceiptCheckInput,
    responses((status = 200, body = StockDocumentDetail), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn check_receipt(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, receipt_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<ReceiptCheckInput>,
) -> ApiResult<Json<StockDocumentDetail>> {
    Ok(Json(
        uc::check_receipt(&app, &meta, &a.principal, facility_id, receipt_id, &req).await?,
    ))
}

/// Requests for stock; only one's own without the right to see the stock
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/pharmacy/stock-requests", operation_id = "listStockRequests", tag = "stock",
    params(("facility_id" = Uuid, Path), StockRequestQuery),
    responses((status = 200, body = List<StockRequest>), (status = 403, body = ErrorBody)))]
pub async fn requests(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Query(q): Query<StockRequestQuery>,
) -> ApiResult<Json<List<StockRequest>>> {
    Ok(Json(List {
        items: uc::requests(&app, &a.principal, facility_id, &q).await?,
    }))
}

/// Ask a store for stock
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/pharmacy/stock-requests", operation_id = "requestStock", tag = "stock",
    params(("facility_id" = Uuid, Path)), request_body = StockRequestInput,
    responses((status = 201, body = StockRequestDetail), (status = 403, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn create_request(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Json(req): Json<StockRequestInput>,
) -> ApiResult<(StatusCode, Json<StockRequestDetail>)> {
    Ok((
        StatusCode::CREATED,
        Json(uc::create_request(&app, &meta, &a.principal, facility_id, &req).await?),
    ))
}

/// A request and what was asked
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/pharmacy/stock-requests/{request_id}", operation_id = "getStockRequest", tag = "stock",
    params(("facility_id" = Uuid, Path), ("request_id" = Uuid, Path)),
    responses((status = 200, body = StockRequestDetail), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody)))]
pub async fn request(
    State(app): State<App>,
    a: Auth,
    Path((facility_id, request_id)): Path<(Uuid, Uuid)>,
) -> ApiResult<Json<StockRequestDetail>> {
    Ok(Json(
        uc::request(&app, &a.principal, facility_id, request_id).await?,
    ))
}

/// Hand over what was asked
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/pharmacy/stock-requests/{request_id}/hand-over", operation_id = "fulfilStockRequest", tag = "stock",
    params(("facility_id" = Uuid, Path), ("request_id" = Uuid, Path)), request_body = StockRequestGrant,
    responses((status = 200, body = StockRequestDetail), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn fulfil(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, request_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<StockRequestGrant>,
) -> ApiResult<Json<StockRequestDetail>> {
    Ok(Json(
        uc::fulfil(&app, &meta, &a.principal, facility_id, request_id, &req).await?,
    ))
}

/// Refuse a request
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/pharmacy/stock-requests/{request_id}/reject", operation_id = "rejectStockRequest", tag = "stock",
    params(("facility_id" = Uuid, Path), ("request_id" = Uuid, Path)), request_body = StockRequestEnd,
    responses((status = 200, body = StockRequestDetail), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn reject(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, request_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<StockRequestEnd>,
) -> ApiResult<Json<StockRequestDetail>> {
    Ok(Json(
        uc::reject(&app, &meta, &a.principal, facility_id, request_id, &req).await?,
    ))
}

/// Withdraw one's own request
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/pharmacy/stock-requests/{request_id}/cancel", operation_id = "cancelStockRequest", tag = "stock",
    params(("facility_id" = Uuid, Path), ("request_id" = Uuid, Path)), request_body = StockRequestEnd,
    responses((status = 200, body = StockRequestDetail), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn cancel(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, request_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<StockRequestEnd>,
) -> ApiResult<Json<StockRequestDetail>> {
    Ok(Json(
        uc::cancel(&app, &meta, &a.principal, facility_id, request_id, &req).await?,
    ))
}

/// What to buy, from the stock and its use
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/pharmacy/planning", operation_id = "planPurchases", tag = "stock",
    params(("facility_id" = Uuid, Path), PlanQuery),
    responses((status = 200, body = List<PlanLine>), (status = 403, body = ErrorBody)))]
pub async fn plan(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Query(q): Query<PlanQuery>,
) -> ApiResult<Json<List<PlanLine>>> {
    Ok(Json(List {
        items: uc::plan(&app, &a.principal, facility_id, &q).await?,
    }))
}

/// How the drug stock was managed over a period
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/pharmacy/indicators", operation_id = "drugIndicators", tag = "stock",
    params(("facility_id" = Uuid, Path), PeriodQuery),
    responses((status = 200, body = DrugIndicators), (status = 403, body = ErrorBody)))]
pub async fn indicators(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Query(q): Query<PeriodQuery>,
) -> ApiResult<Json<DrugIndicators>> {
    Ok(Json(
        uc::indicators(&app, &a.principal, facility_id, &q).await?,
    ))
}
