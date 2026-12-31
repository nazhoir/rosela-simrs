// SPDX-License-Identifier: AGPL-3.0-or-later
//! What the facility owes, payments and invoices handed in.

use crate::error::{ApiResult, ErrorBody};
use crate::extract::{Auth, Meta};
use axum::extract::{Path, Query, State};
use axum::routing::{get, post, put};
use axum::{Json, Router};
use http::StatusCode;
use rosela_app::App;
use rosela_app::dto::{
    Creditor, CreditorInput, InvoiceLodging, InvoiceLodgingDecision, InvoiceLodgingDetail,
    InvoiceLodgingInput, List, Payable, PayableChangeInput, PayableDetail, PayableInput,
    PayablePayment, PayablePaymentInput, PayableQuery, PayableVoid, PeriodQuery,
};
use rosela_app::usecase::payable as uc;
use uuid::Uuid;

pub fn routes() -> Router<App> {
    Router::new()
        .route(
            "/facilities/{facility_id}/creditors",
            get(creditors).post(create_creditor),
        )
        .route(
            "/facilities/{facility_id}/creditors/{creditor_id}",
            put(update_creditor),
        )
        .route(
            "/facilities/{facility_id}/payables",
            get(payables).post(create_payable),
        )
        .route(
            "/facilities/{facility_id}/payables/{payable_id}",
            get(payable).put(change_payable),
        )
        .route(
            "/facilities/{facility_id}/payables/{payable_id}/void",
            post(void_payable),
        )
        .route(
            "/facilities/{facility_id}/payable-payments",
            get(payments).post(pay),
        )
        .route(
            "/facilities/{facility_id}/invoice-lodgings",
            get(lodgings).post(create_lodging),
        )
        .route(
            "/facilities/{facility_id}/invoice-lodgings/{lodging_id}",
            get(lodging),
        )
        .route(
            "/facilities/{facility_id}/invoice-lodgings/{lodging_id}/decision",
            post(decide_lodging),
        )
}

/// Banks, landlords and others the facility owes
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/creditors", operation_id = "listCreditors", tag = "finance",
    params(("facility_id" = Uuid, Path)),
    responses((status = 200, body = List<Creditor>), (status = 403, body = ErrorBody)))]
pub async fn creditors(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
) -> ApiResult<Json<List<Creditor>>> {
    Ok(Json(List {
        items: uc::creditors(&app, &a.principal, facility_id).await?,
    }))
}

/// Adds a creditor
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/creditors", operation_id = "createCreditor", tag = "finance",
    params(("facility_id" = Uuid, Path)), request_body = CreditorInput,
    responses((status = 201, body = Creditor), (status = 403, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn create_creditor(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Json(req): Json<CreditorInput>,
) -> ApiResult<(StatusCode, Json<Creditor>)> {
    Ok((
        StatusCode::CREATED,
        Json(uc::save_creditor(&app, &meta, &a.principal, facility_id, None, &req).await?),
    ))
}

/// Changes a creditor
#[utoipa::path(put, path = "/api/v1/facilities/{facility_id}/creditors/{creditor_id}", operation_id = "updateCreditor", tag = "finance",
    params(("facility_id" = Uuid, Path), ("creditor_id" = Uuid, Path)), request_body = CreditorInput,
    responses((status = 200, body = Creditor), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn update_creditor(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, creditor_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<CreditorInput>,
) -> ApiResult<Json<Creditor>> {
    Ok(Json(
        uc::save_creditor(
            &app,
            &meta,
            &a.principal,
            facility_id,
            Some(creditor_id),
            &req,
        )
        .await?,
    ))
}

/// What the facility owes
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/payables", operation_id = "listPayables", tag = "finance",
    params(("facility_id" = Uuid, Path), PayableQuery),
    responses((status = 200, body = List<Payable>), (status = 403, body = ErrorBody)))]
pub async fn payables(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Query(q): Query<PayableQuery>,
) -> ApiResult<Json<List<Payable>>> {
    Ok(Json(List {
        items: uc::payables(&app, &a.principal, facility_id, &q).await?,
    }))
}

/// Writes down a debt that no goods receipt made
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/payables", operation_id = "createPayable", tag = "finance",
    params(("facility_id" = Uuid, Path)), request_body = PayableInput,
    responses((status = 201, body = PayableDetail), (status = 403, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn create_payable(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Json(req): Json<PayableInput>,
) -> ApiResult<(StatusCode, Json<PayableDetail>)> {
    Ok((
        StatusCode::CREATED,
        Json(uc::create_payable(&app, &meta, &a.principal, facility_id, &req).await?),
    ))
}

/// A debt with its payments
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/payables/{payable_id}", operation_id = "getPayable", tag = "finance",
    params(("facility_id" = Uuid, Path), ("payable_id" = Uuid, Path)),
    responses((status = 200, body = PayableDetail), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody)))]
pub async fn payable(
    State(app): State<App>,
    a: Auth,
    Path((facility_id, payable_id)): Path<(Uuid, Uuid)>,
) -> ApiResult<Json<PayableDetail>> {
    Ok(Json(
        uc::payable(&app, &a.principal, facility_id, payable_id).await?,
    ))
}

/// Corrects an open debt to match the invoice
#[utoipa::path(put, path = "/api/v1/facilities/{facility_id}/payables/{payable_id}", operation_id = "changePayable", tag = "finance",
    params(("facility_id" = Uuid, Path), ("payable_id" = Uuid, Path)), request_body = PayableChangeInput,
    responses((status = 200, body = PayableDetail), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn change_payable(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, payable_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<PayableChangeInput>,
) -> ApiResult<Json<PayableDetail>> {
    Ok(Json(
        uc::change_payable(&app, &meta, &a.principal, facility_id, payable_id, &req).await?,
    ))
}

/// Cancels a debt that was not paid at all
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/payables/{payable_id}/void", operation_id = "voidPayable", tag = "finance",
    params(("facility_id" = Uuid, Path), ("payable_id" = Uuid, Path)), request_body = PayableVoid,
    responses((status = 200, body = PayableDetail), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn void_payable(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, payable_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<PayableVoid>,
) -> ApiResult<Json<PayableDetail>> {
    Ok(Json(
        uc::void_payable(&app, &meta, &a.principal, facility_id, payable_id, &req).await?,
    ))
}

/// Payments to suppliers and creditors in a period
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/payable-payments", operation_id = "listPayablePayments", tag = "finance",
    params(("facility_id" = Uuid, Path), PeriodQuery),
    responses((status = 200, body = List<PayablePayment>), (status = 403, body = ErrorBody)))]
pub async fn payments(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Query(q): Query<PeriodQuery>,
) -> ApiResult<Json<List<PayablePayment>>> {
    Ok(Json(List {
        items: uc::payments(&app, &a.principal, facility_id, &q).await?,
    }))
}

/// Pays one or more debts to one supplier or creditor
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/payable-payments", operation_id = "payPayables", tag = "finance",
    params(("facility_id" = Uuid, Path)), request_body = PayablePaymentInput,
    responses((status = 200, body = List<PayablePayment>), (status = 403, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn pay(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Json(req): Json<PayablePaymentInput>,
) -> ApiResult<Json<List<PayablePayment>>> {
    Ok(Json(List {
        items: uc::pay(&app, &meta, &a.principal, facility_id, &req).await?,
    }))
}

/// Invoices suppliers handed in
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/invoice-lodgings", operation_id = "listInvoiceLodgings", tag = "finance",
    params(("facility_id" = Uuid, Path)),
    responses((status = 200, body = List<InvoiceLodging>), (status = 403, body = ErrorBody)))]
pub async fn lodgings(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
) -> ApiResult<Json<List<InvoiceLodging>>> {
    Ok(Json(List {
        items: uc::lodgings(&app, &a.principal, facility_id).await?,
    }))
}

/// Takes in invoices of a supplier
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/invoice-lodgings", operation_id = "createInvoiceLodging", tag = "finance",
    params(("facility_id" = Uuid, Path)), request_body = InvoiceLodgingInput,
    responses((status = 201, body = InvoiceLodgingDetail), (status = 403, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn create_lodging(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Json(req): Json<InvoiceLodgingInput>,
) -> ApiResult<(StatusCode, Json<InvoiceLodgingDetail>)> {
    Ok((
        StatusCode::CREATED,
        Json(uc::create_lodging(&app, &meta, &a.principal, facility_id, &req).await?),
    ))
}

/// One hand-in with its invoices
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/invoice-lodgings/{lodging_id}", operation_id = "getInvoiceLodging", tag = "finance",
    params(("facility_id" = Uuid, Path), ("lodging_id" = Uuid, Path)),
    responses((status = 200, body = InvoiceLodgingDetail), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody)))]
pub async fn lodging(
    State(app): State<App>,
    a: Auth,
    Path((facility_id, lodging_id)): Path<(Uuid, Uuid)>,
) -> ApiResult<Json<InvoiceLodgingDetail>> {
    Ok(Json(
        uc::lodging(&app, &a.principal, facility_id, lodging_id).await?,
    ))
}

/// Validates the invoices or sends them back
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/invoice-lodgings/{lodging_id}/decision", operation_id = "decideInvoiceLodging", tag = "finance",
    params(("facility_id" = Uuid, Path), ("lodging_id" = Uuid, Path)), request_body = InvoiceLodgingDecision,
    responses((status = 200, body = InvoiceLodgingDetail), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn decide_lodging(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, lodging_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<InvoiceLodgingDecision>,
) -> ApiResult<Json<InvoiceLodgingDetail>> {
    Ok(Json(
        uc::decide_lodging(&app, &meta, &a.principal, facility_id, lodging_id, &req).await?,
    ))
}
