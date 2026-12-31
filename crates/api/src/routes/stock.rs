// SPDX-License-Identifier: AGPL-3.0-or-later
//! The pharmacy store: stores, suppliers, stock, receipts, transfers,
//! stock counts and the stock card.

use crate::error::{ApiResult, ErrorBody};
use crate::extract::{Auth, Meta};
use axum::extract::{Path, Query, State};
use axum::routing::{get, post, put};
use axum::{Json, Router};
use http::StatusCode;
use rosela_app::App;
use rosela_app::dto::{
    LedgerLine, LedgerQuery, List, ReceiptInput, StockCountInput, StockDocumentDetail,
    StockDocumentEntry, StockDocumentQuery, StockLine, StockLot, StockQuery, Store, StoreInput,
    Supplier, SupplierInput, TransferInput,
};
use rosela_app::usecase::stock as uc;
use serde::Deserialize;
use utoipa::IntoParams;
use uuid::Uuid;

pub fn routes() -> Router<App> {
    Router::new()
        .route(
            "/facilities/{facility_id}/pharmacy/stores",
            get(list_stores).post(create_store),
        )
        .route(
            "/facilities/{facility_id}/pharmacy/stores/{store_id}",
            put(update_store),
        )
        .route(
            "/facilities/{facility_id}/pharmacy/suppliers",
            get(list_suppliers).post(create_supplier),
        )
        .route(
            "/facilities/{facility_id}/pharmacy/suppliers/{supplier_id}",
            put(update_supplier),
        )
        .route("/facilities/{facility_id}/pharmacy/stock", get(list_stock))
        .route(
            "/facilities/{facility_id}/pharmacy/stock/{drug_id}/lots",
            get(lots),
        )
        .route(
            "/facilities/{facility_id}/pharmacy/stock/{drug_id}/ledger",
            get(ledger),
        )
        .route(
            "/facilities/{facility_id}/pharmacy/stock-documents",
            get(documents),
        )
        .route(
            "/facilities/{facility_id}/pharmacy/stock-documents/{document_id}",
            get(document),
        )
        .route("/facilities/{facility_id}/pharmacy/receipts", post(receive))
        .route(
            "/facilities/{facility_id}/pharmacy/transfers",
            post(transfer),
        )
        .route(
            "/facilities/{facility_id}/pharmacy/stock-counts",
            post(count),
        )
}

#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/pharmacy/stores", operation_id = "listStores", tag = "stock",
    params(("facility_id" = Uuid, Path)),
    responses((status = 200, body = List<Store>), (status = 403, body = ErrorBody)))]
pub async fn list_stores(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
) -> ApiResult<Json<List<Store>>> {
    Ok(Json(List {
        items: uc::list_stores(&app, &a.principal, facility_id).await?,
    }))
}

#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/pharmacy/stores", operation_id = "createStore", tag = "stock",
    params(("facility_id" = Uuid, Path)), request_body = StoreInput,
    responses((status = 201, body = Store), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn create_store(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Json(req): Json<StoreInput>,
) -> ApiResult<(StatusCode, Json<Store>)> {
    Ok((
        StatusCode::CREATED,
        Json(uc::create_store(&app, &meta, &a.principal, facility_id, &req).await?),
    ))
}

#[utoipa::path(put, path = "/api/v1/facilities/{facility_id}/pharmacy/stores/{store_id}", operation_id = "updateStore", tag = "stock",
    params(("facility_id" = Uuid, Path), ("store_id" = Uuid, Path)), request_body = StoreInput,
    responses((status = 200, body = Store), (status = 404, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn update_store(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, id)): Path<(Uuid, Uuid)>,
    Json(req): Json<StoreInput>,
) -> ApiResult<Json<Store>> {
    Ok(Json(
        uc::update_store(&app, &meta, &a.principal, facility_id, id, &req).await?,
    ))
}

#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/pharmacy/suppliers", operation_id = "listSuppliers", tag = "stock",
    params(("facility_id" = Uuid, Path)),
    responses((status = 200, body = List<Supplier>), (status = 403, body = ErrorBody)))]
pub async fn list_suppliers(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
) -> ApiResult<Json<List<Supplier>>> {
    Ok(Json(List {
        items: uc::list_suppliers(&app, &a.principal, facility_id).await?,
    }))
}

#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/pharmacy/suppliers", operation_id = "createSupplier", tag = "stock",
    params(("facility_id" = Uuid, Path)), request_body = SupplierInput,
    responses((status = 201, body = Supplier), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn create_supplier(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Json(req): Json<SupplierInput>,
) -> ApiResult<(StatusCode, Json<Supplier>)> {
    Ok((
        StatusCode::CREATED,
        Json(uc::create_supplier(&app, &meta, &a.principal, facility_id, &req).await?),
    ))
}

#[utoipa::path(put, path = "/api/v1/facilities/{facility_id}/pharmacy/suppliers/{supplier_id}", operation_id = "updateSupplier", tag = "stock",
    params(("facility_id" = Uuid, Path), ("supplier_id" = Uuid, Path)), request_body = SupplierInput,
    responses((status = 200, body = Supplier), (status = 404, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn update_supplier(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, id)): Path<(Uuid, Uuid)>,
    Json(req): Json<SupplierInput>,
) -> ApiResult<Json<Supplier>> {
    Ok(Json(
        uc::update_supplier(&app, &meta, &a.principal, facility_id, id, &req).await?,
    ))
}

/// Stock of each active drug, in one store or all stores
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/pharmacy/stock", operation_id = "listStock", tag = "stock",
    params(("facility_id" = Uuid, Path), StockQuery),
    responses((status = 200, body = List<StockLine>), (status = 403, body = ErrorBody)))]
pub async fn list_stock(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Query(q): Query<StockQuery>,
) -> ApiResult<Json<List<StockLine>>> {
    Ok(Json(List {
        items: uc::stock(&app, &a.principal, facility_id, &q).await?,
    }))
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct LotQuery {
    pub store_id: Option<Uuid>,
}

/// The batches of one drug with stock, earliest expiry first
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/pharmacy/stock/{drug_id}/lots", operation_id = "listStockLots", tag = "stock",
    params(("facility_id" = Uuid, Path), ("drug_id" = Uuid, Path), LotQuery),
    responses((status = 200, body = List<StockLot>), (status = 403, body = ErrorBody)))]
pub async fn lots(
    State(app): State<App>,
    a: Auth,
    Path((facility_id, drug_id)): Path<(Uuid, Uuid)>,
    Query(q): Query<LotQuery>,
) -> ApiResult<Json<List<StockLot>>> {
    Ok(Json(List {
        items: uc::lots(&app, &a.principal, facility_id, drug_id, q.store_id).await?,
    }))
}

/// The stock card (kartu stok) of a drug in a store, newest first
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/pharmacy/stock/{drug_id}/ledger", operation_id = "stockLedger", tag = "stock",
    params(("facility_id" = Uuid, Path), ("drug_id" = Uuid, Path), LedgerQuery),
    responses((status = 200, body = List<LedgerLine>), (status = 403, body = ErrorBody)))]
pub async fn ledger(
    State(app): State<App>,
    a: Auth,
    Path((facility_id, drug_id)): Path<(Uuid, Uuid)>,
    Query(q): Query<LedgerQuery>,
) -> ApiResult<Json<List<LedgerLine>>> {
    Ok(Json(List {
        items: uc::ledger(&app, &a.principal, facility_id, drug_id, q.store_id).await?,
    }))
}

/// The documents of the pharmacy store, newest first
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/pharmacy/stock-documents", operation_id = "listStockDocuments", tag = "stock",
    params(("facility_id" = Uuid, Path), StockDocumentQuery),
    responses((status = 200, body = List<StockDocumentEntry>), (status = 403, body = ErrorBody)))]
pub async fn documents(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Query(q): Query<StockDocumentQuery>,
) -> ApiResult<Json<List<StockDocumentEntry>>> {
    Ok(Json(List {
        items: uc::documents(&app, &a.principal, facility_id, &q).await?,
    }))
}

#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/pharmacy/stock-documents/{document_id}", operation_id = "getStockDocument", tag = "stock",
    params(("facility_id" = Uuid, Path), ("document_id" = Uuid, Path)),
    responses((status = 200, body = StockDocumentDetail), (status = 404, body = ErrorBody)))]
pub async fn document(
    State(app): State<App>,
    a: Auth,
    Path((facility_id, id)): Path<(Uuid, Uuid)>,
) -> ApiResult<Json<StockDocumentDetail>> {
    Ok(Json(
        uc::document(&app, &a.principal, facility_id, id).await?,
    ))
}

/// Records goods received from a supplier, by batch
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/pharmacy/receipts", operation_id = "receiveStock", tag = "stock",
    params(("facility_id" = Uuid, Path)), request_body = ReceiptInput,
    responses((status = 201, body = StockDocumentDetail), (status = 404, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn receive(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Json(req): Json<ReceiptInput>,
) -> ApiResult<(StatusCode, Json<StockDocumentDetail>)> {
    Ok((
        StatusCode::CREATED,
        Json(uc::receive(&app, &meta, &a.principal, facility_id, &req).await?),
    ))
}

/// Moves batches from one store to another
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/pharmacy/transfers", operation_id = "transferStock", tag = "stock",
    params(("facility_id" = Uuid, Path)), request_body = TransferInput,
    responses((status = 201, body = StockDocumentDetail), (status = 404, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn transfer(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Json(req): Json<TransferInput>,
) -> ApiResult<(StatusCode, Json<StockDocumentDetail>)> {
    Ok((
        StatusCode::CREATED,
        Json(uc::transfer(&app, &meta, &a.principal, facility_id, &req).await?),
    ))
}

/// Posts a stock count (stok opname); differences are booked as adjustments
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/pharmacy/stock-counts", operation_id = "postStockCount", tag = "stock",
    params(("facility_id" = Uuid, Path)), request_body = StockCountInput,
    responses((status = 201, body = StockDocumentDetail), (status = 404, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn count(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Json(req): Json<StockCountInput>,
) -> ApiResult<(StatusCode, Json<StockDocumentDetail>)> {
    Ok((
        StatusCode::CREATED,
        Json(uc::count(&app, &meta, &a.principal, facility_id, &req).await?),
    ))
}
