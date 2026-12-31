// SPDX-License-Identifier: AGPL-3.0-or-later
//! Supplies other than drugs, and purchasing.

use crate::error::{ApiResult, ErrorBody};
use crate::extract::{Auth, Meta};
use axum::extract::{Path, Query, State};
use axum::routing::{get, post, put};
use axum::{Json, Router};
use http::StatusCode;
use rosela_app::App;
use rosela_app::dto::{
    List, SupplyCheck, SupplyClose, SupplyDecision, SupplyDocument, SupplyDocumentEntry,
    SupplyDocumentInput, SupplyDocumentQuery, SupplyItem, SupplyItemInput, SupplyItemQuery,
    SupplyMovement,
};
use rosela_app::usecase::supply as uc;
use uuid::Uuid;

pub fn routes() -> Router<App> {
    Router::new()
        .route(
            "/facilities/{facility_id}/supplies/items",
            get(items).post(create_item),
        )
        .route(
            "/facilities/{facility_id}/supplies/items/{item_id}",
            put(update_item),
        )
        .route(
            "/facilities/{facility_id}/supplies/items/{item_id}/movements",
            get(movements),
        )
        .route(
            "/facilities/{facility_id}/supplies/documents",
            get(documents).post(create),
        )
        .route(
            "/facilities/{facility_id}/supplies/documents/{document_id}",
            get(document),
        )
        .route(
            "/facilities/{facility_id}/supplies/documents/{document_id}/decide",
            post(decide),
        )
        .route(
            "/facilities/{facility_id}/supplies/documents/{document_id}/close",
            post(close),
        )
        .route(
            "/facilities/{facility_id}/supplies/documents/{document_id}/check",
            post(check),
        )
}

/// The items of the store with their stock
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/supplies/items", operation_id = "listSupplyItems", tag = "supplies",
    params(("facility_id" = Uuid, Path), SupplyItemQuery),
    responses((status = 200, body = List<SupplyItem>), (status = 403, body = ErrorBody)))]
pub async fn items(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Query(q): Query<SupplyItemQuery>,
) -> ApiResult<Json<List<SupplyItem>>> {
    Ok(Json(List {
        items: uc::items(&app, &a.principal, facility_id, q.domain).await?,
    }))
}

/// Adds an item
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/supplies/items", operation_id = "createSupplyItem", tag = "supplies",
    params(("facility_id" = Uuid, Path)), request_body = SupplyItemInput,
    responses((status = 201, body = SupplyItem), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn create_item(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Json(req): Json<SupplyItemInput>,
) -> ApiResult<(StatusCode, Json<SupplyItem>)> {
    Ok((
        StatusCode::CREATED,
        Json(uc::create_item(&app, &meta, &a.principal, facility_id, &req).await?),
    ))
}

/// Changes an item; its stock changes through documents
#[utoipa::path(put, path = "/api/v1/facilities/{facility_id}/supplies/items/{item_id}", operation_id = "updateSupplyItem", tag = "supplies",
    params(("facility_id" = Uuid, Path), ("item_id" = Uuid, Path)), request_body = SupplyItemInput,
    responses((status = 200, body = SupplyItem), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn update_item(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, item_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<SupplyItemInput>,
) -> ApiResult<Json<SupplyItem>> {
    Ok(Json(
        uc::update_item(&app, &meta, &a.principal, facility_id, item_id, &req).await?,
    ))
}

/// The stock card of an item, newest first
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/supplies/items/{item_id}/movements", operation_id = "listSupplyMovements", tag = "supplies",
    params(("facility_id" = Uuid, Path), ("item_id" = Uuid, Path)),
    responses((status = 200, body = List<SupplyMovement>), (status = 403, body = ErrorBody)))]
pub async fn movements(
    State(app): State<App>,
    a: Auth,
    Path((facility_id, item_id)): Path<(Uuid, Uuid)>,
) -> ApiResult<Json<List<SupplyMovement>>> {
    Ok(Json(List {
        items: uc::movements(&app, &a.principal, facility_id, item_id).await?,
    }))
}

/// Requests, orders and stock documents; without the right to read all, one's own
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/supplies/documents", operation_id = "listSupplyDocuments", tag = "supplies",
    params(("facility_id" = Uuid, Path), SupplyDocumentQuery),
    responses((status = 200, body = List<SupplyDocumentEntry>), (status = 403, body = ErrorBody)))]
pub async fn documents(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Query(q): Query<SupplyDocumentQuery>,
) -> ApiResult<Json<List<SupplyDocumentEntry>>> {
    Ok(Json(List {
        items: uc::documents(&app, &a.principal, facility_id, &q).await?,
    }))
}

/// Makes a document; one that moves stock does so at once
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/supplies/documents", operation_id = "createSupplyDocument", tag = "supplies",
    params(("facility_id" = Uuid, Path)), request_body = SupplyDocumentInput,
    responses((status = 201, body = SupplyDocument), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn create(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Json(req): Json<SupplyDocumentInput>,
) -> ApiResult<(StatusCode, Json<SupplyDocument>)> {
    Ok((
        StatusCode::CREATED,
        Json(uc::create(&app, &meta, &a.principal, facility_id, &req).await?),
    ))
}

/// One document with its lines
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/supplies/documents/{document_id}", operation_id = "getSupplyDocument", tag = "supplies",
    params(("facility_id" = Uuid, Path), ("document_id" = Uuid, Path)),
    responses((status = 200, body = SupplyDocument), (status = 404, body = ErrorBody)))]
pub async fn document(
    State(app): State<App>,
    a: Auth,
    Path((facility_id, document_id)): Path<(Uuid, Uuid)>,
) -> ApiResult<Json<SupplyDocument>> {
    Ok(Json(
        uc::document(&app, &a.principal, facility_id, document_id).await?,
    ))
}

/// Grants or refuses a request or purchase proposal
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/supplies/documents/{document_id}/decide", operation_id = "decideSupplyDocument", tag = "supplies",
    params(("facility_id" = Uuid, Path), ("document_id" = Uuid, Path)), request_body = SupplyDecision,
    responses((status = 200, body = SupplyDocument), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn decide(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, document_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<SupplyDecision>,
) -> ApiResult<Json<SupplyDocument>> {
    Ok(Json(
        uc::decide(&app, &meta, &a.principal, facility_id, document_id, &req).await?,
    ))
}

/// Checks goods another person received
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/supplies/documents/{document_id}/check", operation_id = "checkSupplyReceipt", tag = "supplies",
    params(("facility_id" = Uuid, Path), ("document_id" = Uuid, Path)), request_body = SupplyCheck,
    responses((status = 200, body = SupplyDocument), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody)))]
pub async fn check(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, document_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<SupplyCheck>,
) -> ApiResult<Json<SupplyDocument>> {
    Ok(Json(
        uc::check_receipt(&app, &meta, &a.principal, facility_id, document_id, &req).await?,
    ))
}

/// Ends a request, proposal or order that is not followed any further
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/supplies/documents/{document_id}/close", operation_id = "closeSupplyDocument", tag = "supplies",
    params(("facility_id" = Uuid, Path), ("document_id" = Uuid, Path)), request_body = SupplyClose,
    responses((status = 200, body = SupplyDocument), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody)))]
pub async fn close(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, document_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<SupplyClose>,
) -> ApiResult<Json<SupplyDocument>> {
    Ok(Json(
        uc::close(&app, &meta, &a.principal, facility_id, document_id, &req).await?,
    ))
}
