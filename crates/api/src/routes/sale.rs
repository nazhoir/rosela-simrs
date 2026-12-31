// SPDX-License-Identifier: AGPL-3.0-or-later
//! Drugs sold without a visit.

use crate::error::{ApiResult, ErrorBody};
use crate::extract::{Auth, Meta};
use axum::extract::{Path, Query, State};
use axum::routing::{get, post};
use axum::{Json, Router};
use http::StatusCode;
use rosela_app::App;
use rosela_app::dto::{
    List, Sale, SaleDetail, SaleInput, SaleQuery, SaleQuote, SaleQuoteInput, SaleReturnInput,
};
use rosela_app::usecase::sale as uc;
use uuid::Uuid;

pub fn routes() -> Router<App> {
    Router::new()
        .route(
            "/facilities/{facility_id}/pharmacy/sales",
            get(list).post(sell),
        )
        .route(
            "/facilities/{facility_id}/pharmacy/sales/quote",
            post(quote),
        )
        .route(
            "/facilities/{facility_id}/pharmacy/sales/{sale_id}",
            get(one),
        )
        .route(
            "/facilities/{facility_id}/pharmacy/sales/{sale_id}/returns",
            post(take_back),
        )
}

/// Drugs sold without a visit, newest first
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/pharmacy/sales", operation_id = "listDrugSales", tag = "pharmacy",
    params(("facility_id" = Uuid, Path), SaleQuery),
    responses((status = 200, body = List<Sale>), (status = 403, body = ErrorBody)))]
pub async fn list(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Query(q): Query<SaleQuery>,
) -> ApiResult<Json<List<Sale>>> {
    Ok(Json(List {
        items: uc::list(&app, &a.principal, facility_id, &q).await?,
    }))
}

/// Sell drugs without a visit
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/pharmacy/sales", operation_id = "createDrugSale", tag = "pharmacy",
    params(("facility_id" = Uuid, Path)), request_body = SaleInput,
    responses((status = 201, body = SaleDetail), (status = 403, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn sell(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Json(req): Json<SaleInput>,
) -> ApiResult<(StatusCode, Json<SaleDetail>)> {
    Ok((
        StatusCode::CREATED,
        Json(uc::sell(&app, &meta, &a.principal, facility_id, &req).await?),
    ))
}

/// What a sale would cost
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/pharmacy/sales/quote", operation_id = "quoteDrugSale", tag = "pharmacy",
    params(("facility_id" = Uuid, Path)), request_body = SaleQuoteInput,
    responses((status = 200, body = SaleQuote), (status = 403, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn quote(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Json(req): Json<SaleQuoteInput>,
) -> ApiResult<Json<SaleQuote>> {
    Ok(Json(
        uc::quote(&app, &meta, &a.principal, facility_id, &req).await?,
    ))
}

/// One sale with its goods and returns
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/pharmacy/sales/{sale_id}", operation_id = "getDrugSale", tag = "pharmacy",
    params(("facility_id" = Uuid, Path), ("sale_id" = Uuid, Path)),
    responses((status = 200, body = SaleDetail), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody)))]
pub async fn one(
    State(app): State<App>,
    a: Auth,
    Path((facility_id, sale_id)): Path<(Uuid, Uuid)>,
) -> ApiResult<Json<SaleDetail>> {
    Ok(Json(
        uc::one(&app, &a.principal, facility_id, sale_id).await?,
    ))
}

/// Take goods back from the buyer
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/pharmacy/sales/{sale_id}/returns", operation_id = "returnDrugSale", tag = "pharmacy",
    params(("facility_id" = Uuid, Path), ("sale_id" = Uuid, Path)), request_body = SaleReturnInput,
    responses((status = 200, body = SaleDetail), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn take_back(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, sale_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<SaleReturnInput>,
) -> ApiResult<Json<SaleDetail>> {
    Ok(Json(
        uc::take_back(&app, &meta, &a.principal, facility_id, sale_id, &req).await?,
    ))
}
