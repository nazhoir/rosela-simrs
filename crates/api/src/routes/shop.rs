// SPDX-License-Identifier: AGPL-3.0-or-later
//! The shop of the facility.

use crate::error::{ApiResult, ErrorBody};
use crate::extract::{Auth, Meta};
use axum::extract::{Path, Query, State};
use axum::routing::{get, post, put};
use axum::{Json, Router};
use http::StatusCode;
use rosela_app::App;
use rosela_app::dto::{
    List, PeriodQuery, ShopMarkupInput, ShopMember, ShopMemberInput, ShopPriceInput, ShopPrices,
    ShopReturnInput, ShopSale, ShopSaleDetail, ShopSaleInput,
};
use rosela_app::usecase::shop;
use uuid::Uuid;

pub fn routes() -> Router<App> {
    Router::new()
        .route("/facilities/{facility_id}/shop/items", get(items))
        .route("/facilities/{facility_id}/shop/markup", put(set_markup))
        .route(
            "/facilities/{facility_id}/shop/items/{item_id}/price",
            put(set_price),
        )
        .route(
            "/facilities/{facility_id}/shop/members",
            get(members).post(create_member),
        )
        .route(
            "/facilities/{facility_id}/shop/members/{member_id}",
            put(update_member),
        )
        .route(
            "/facilities/{facility_id}/shop/sales",
            get(sales).post(sell),
        )
        .route("/facilities/{facility_id}/shop/sales/{sale_id}", get(sale))
        .route(
            "/facilities/{facility_id}/shop/sales/{sale_id}/returns",
            post(take_back),
        )
}

/// Goods of the shop with their price
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/shop/items", operation_id = "listShopItems", tag = "shop",
    params(("facility_id" = Uuid, Path)),
    responses((status = 200, body = ShopPrices), (status = 403, body = ErrorBody)))]
pub async fn items(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
) -> ApiResult<Json<ShopPrices>> {
    Ok(Json(shop::prices(&app, &a.principal, facility_id).await?))
}

/// Sets the markup on goods without a price
#[utoipa::path(put, path = "/api/v1/facilities/{facility_id}/shop/markup", operation_id = "setShopMarkup", tag = "shop",
    params(("facility_id" = Uuid, Path)), request_body = ShopMarkupInput,
    responses((status = 200, body = ShopPrices), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody), (status = 403, body = ErrorBody)))]
pub async fn set_markup(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Json(input): Json<ShopMarkupInput>,
) -> ApiResult<Json<ShopPrices>> {
    Ok(Json(
        shop::set_markup(&app, &meta, &a.principal, facility_id, &input).await?,
    ))
}

/// Sets or removes the price of an item
#[utoipa::path(put, path = "/api/v1/facilities/{facility_id}/shop/items/{item_id}/price", operation_id = "setShopPrice", tag = "shop",
    params(("facility_id" = Uuid, Path), ("item_id" = Uuid, Path)), request_body = ShopPriceInput,
    responses((status = 200, body = ShopPrices), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody), (status = 403, body = ErrorBody)))]
pub async fn set_price(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, item_id)): Path<(Uuid, Uuid)>,
    Json(input): Json<ShopPriceInput>,
) -> ApiResult<Json<ShopPrices>> {
    Ok(Json(
        shop::set_price(&app, &meta, &a.principal, facility_id, item_id, &input).await?,
    ))
}

/// Members of the shop
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/shop/members", operation_id = "listShopMembers", tag = "shop",
    params(("facility_id" = Uuid, Path)),
    responses((status = 200, body = List<ShopMember>), (status = 403, body = ErrorBody)))]
pub async fn members(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
) -> ApiResult<Json<List<ShopMember>>> {
    Ok(Json(List {
        items: shop::members(&app, &a.principal, facility_id).await?,
    }))
}

/// Adds a member
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/shop/members", operation_id = "createShopMember", tag = "shop",
    params(("facility_id" = Uuid, Path)), request_body = ShopMemberInput,
    responses((status = 201, body = ShopMember), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody), (status = 403, body = ErrorBody)))]
pub async fn create_member(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Json(input): Json<ShopMemberInput>,
) -> ApiResult<(StatusCode, Json<ShopMember>)> {
    let made = shop::save_member(&app, &meta, &a.principal, facility_id, None, &input).await?;
    Ok((StatusCode::CREATED, Json(made)))
}

/// Changes a member
#[utoipa::path(put, path = "/api/v1/facilities/{facility_id}/shop/members/{member_id}", operation_id = "updateShopMember", tag = "shop",
    params(("facility_id" = Uuid, Path), ("member_id" = Uuid, Path)), request_body = ShopMemberInput,
    responses((status = 200, body = ShopMember), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody), (status = 403, body = ErrorBody)))]
pub async fn update_member(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, member_id)): Path<(Uuid, Uuid)>,
    Json(input): Json<ShopMemberInput>,
) -> ApiResult<Json<ShopMember>> {
    Ok(Json(
        shop::save_member(
            &app,
            &meta,
            &a.principal,
            facility_id,
            Some(member_id),
            &input,
        )
        .await?,
    ))
}

/// Sales of a period
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/shop/sales", operation_id = "listShopSales", tag = "shop",
    params(("facility_id" = Uuid, Path), PeriodQuery),
    responses((status = 200, body = List<ShopSale>), (status = 403, body = ErrorBody)))]
pub async fn sales(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Query(q): Query<PeriodQuery>,
) -> ApiResult<Json<List<ShopSale>>> {
    Ok(Json(List {
        items: shop::sales(&app, &a.principal, facility_id, &q).await?,
    }))
}

/// Sells goods, paid at once or owed
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/shop/sales", operation_id = "createShopSale", tag = "shop",
    params(("facility_id" = Uuid, Path)), request_body = ShopSaleInput,
    responses((status = 201, body = ShopSaleDetail), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody), (status = 403, body = ErrorBody)))]
pub async fn sell(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Json(input): Json<ShopSaleInput>,
) -> ApiResult<(StatusCode, Json<ShopSaleDetail>)> {
    let made = shop::sell(&app, &meta, &a.principal, facility_id, &input).await?;
    Ok((StatusCode::CREATED, Json(made)))
}

/// One sale with what came back
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/shop/sales/{sale_id}", operation_id = "getShopSale", tag = "shop",
    params(("facility_id" = Uuid, Path), ("sale_id" = Uuid, Path)),
    responses((status = 200, body = ShopSaleDetail), (status = 404, body = ErrorBody), (status = 403, body = ErrorBody)))]
pub async fn sale(
    State(app): State<App>,
    a: Auth,
    Path((facility_id, sale_id)): Path<(Uuid, Uuid)>,
) -> ApiResult<Json<ShopSaleDetail>> {
    Ok(Json(
        shop::one(&app, &a.principal, facility_id, sale_id).await?,
    ))
}

/// Takes goods back
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/shop/sales/{sale_id}/returns", operation_id = "returnShopSale", tag = "shop",
    params(("facility_id" = Uuid, Path), ("sale_id" = Uuid, Path)), request_body = ShopReturnInput,
    responses((status = 200, body = ShopSaleDetail), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody), (status = 403, body = ErrorBody)))]
pub async fn take_back(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, sale_id)): Path<(Uuid, Uuid)>,
    Json(input): Json<ShopReturnInput>,
) -> ApiResult<Json<ShopSaleDetail>> {
    Ok(Json(
        shop::take_back(&app, &meta, &a.principal, facility_id, sale_id, &input).await?,
    ))
}
