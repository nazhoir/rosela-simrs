// SPDX-License-Identifier: AGPL-3.0-or-later
//! Equipment, furniture and buildings, and the work done on them.

use crate::error::{ApiResult, ErrorBody};
use crate::extract::{Auth, Meta};
use axum::extract::{Path, Query, State};
use axum::routing::{get, post};
use axum::{Json, Router};
use http::StatusCode;
use rosela_app::App;
use rosela_app::dto::{
    Asset, AssetDetail, AssetInput, AssetMovementInput, AssetWork, AssetWorkInput, AssetWorkQuery,
    AssetWorkUpdate, List,
};
use rosela_app::usecase::asset as uc;
use uuid::Uuid;

pub fn routes() -> Router<App> {
    Router::new()
        .route("/facilities/{facility_id}/assets", get(list).post(create))
        .route(
            "/facilities/{facility_id}/assets/{asset_id}",
            get(asset).put(update),
        )
        .route(
            "/facilities/{facility_id}/assets/{asset_id}/movements",
            post(relocate),
        )
        .route(
            "/facilities/{facility_id}/asset-work",
            get(work).post(request_work),
        )
        .route(
            "/facilities/{facility_id}/asset-work/{work_id}",
            post(update_work),
        )
}

/// The register
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/assets", operation_id = "listAssets", tag = "assets",
    params(("facility_id" = Uuid, Path)),
    responses((status = 200, body = List<Asset>), (status = 403, body = ErrorBody)))]
pub async fn list(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
) -> ApiResult<Json<List<Asset>>> {
    Ok(Json(List {
        items: uc::list(&app, &a.principal, facility_id).await?,
    }))
}

/// Registers a piece
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/assets", operation_id = "createAsset", tag = "assets",
    params(("facility_id" = Uuid, Path)), request_body = AssetInput,
    responses((status = 201, body = AssetDetail), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn create(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Json(req): Json<AssetInput>,
) -> ApiResult<(StatusCode, Json<AssetDetail>)> {
    Ok((
        StatusCode::CREATED,
        Json(uc::create(&app, &meta, &a.principal, facility_id, &req).await?),
    ))
}

/// One piece with where it went and the work on it
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/assets/{asset_id}", operation_id = "getAsset", tag = "assets",
    params(("facility_id" = Uuid, Path), ("asset_id" = Uuid, Path)),
    responses((status = 200, body = AssetDetail), (status = 404, body = ErrorBody)))]
pub async fn asset(
    State(app): State<App>,
    a: Auth,
    Path((facility_id, asset_id)): Path<(Uuid, Uuid)>,
) -> ApiResult<Json<AssetDetail>> {
    Ok(Json(
        uc::get(&app, &a.principal, facility_id, asset_id).await?,
    ))
}

/// Changes what is known about a piece, not its place
#[utoipa::path(put, path = "/api/v1/facilities/{facility_id}/assets/{asset_id}", operation_id = "updateAsset", tag = "assets",
    params(("facility_id" = Uuid, Path), ("asset_id" = Uuid, Path)), request_body = AssetInput,
    responses((status = 200, body = AssetDetail), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn update(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, asset_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<AssetInput>,
) -> ApiResult<Json<AssetDetail>> {
    Ok(Json(
        uc::update(&app, &meta, &a.principal, facility_id, asset_id, &req).await?,
    ))
}

/// Moves, lends, takes back or retires a piece
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/assets/{asset_id}/movements", operation_id = "moveAsset", tag = "assets",
    params(("facility_id" = Uuid, Path), ("asset_id" = Uuid, Path)), request_body = AssetMovementInput,
    responses((status = 200, body = AssetDetail), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn relocate(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, asset_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<AssetMovementInput>,
) -> ApiResult<Json<AssetDetail>> {
    Ok(Json(
        uc::relocate(&app, &meta, &a.principal, facility_id, asset_id, &req).await?,
    ))
}

/// Repairs and other work; without the right to read all, one's own requests
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/asset-work", operation_id = "listAssetWork", tag = "assets",
    params(("facility_id" = Uuid, Path), AssetWorkQuery),
    responses((status = 200, body = List<AssetWork>), (status = 403, body = ErrorBody)))]
pub async fn work(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Query(q): Query<AssetWorkQuery>,
) -> ApiResult<Json<List<AssetWork>>> {
    Ok(Json(List {
        items: uc::work(&app, &a.principal, facility_id, &q).await?,
    }))
}

/// Reports something broken or asks for other work
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/asset-work", operation_id = "requestAssetWork", tag = "assets",
    params(("facility_id" = Uuid, Path)), request_body = AssetWorkInput,
    responses((status = 201, body = AssetWork), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn request_work(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Json(req): Json<AssetWorkInput>,
) -> ApiResult<(StatusCode, Json<AssetWork>)> {
    Ok((
        StatusCode::CREATED,
        Json(uc::request_work(&app, &meta, &a.principal, facility_id, &req).await?),
    ))
}

/// Starts, finishes or cancels work
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/asset-work/{work_id}", operation_id = "updateAssetWork", tag = "assets",
    params(("facility_id" = Uuid, Path), ("work_id" = Uuid, Path)), request_body = AssetWorkUpdate,
    responses((status = 200, body = AssetWork), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn update_work(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, work_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<AssetWorkUpdate>,
) -> ApiResult<Json<AssetWork>> {
    Ok(Json(
        uc::update_work(&app, &meta, &a.principal, facility_id, work_id, &req).await?,
    ))
}
