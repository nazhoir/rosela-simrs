// SPDX-License-Identifier: AGPL-3.0-or-later
//! Medical service fees.

use crate::error::{ApiResult, ErrorBody};
use crate::extract::{Auth, Meta};
use axum::extract::{Path, Query, State};
use axum::routing::{get, post, put};
use axum::{Json, Router};
use http::StatusCode;
use rosela_app::App;
use rosela_app::dto::{
    Fee, FeeAssignInput, FeeEarned, FeePayment, FeePaymentDetail, FeePaymentInput, FeePaymentVoid,
    FeeQuery, List, PeriodQuery,
};
use rosela_app::usecase::fee as uc;
use uuid::Uuid;

pub fn routes() -> Router<App> {
    Router::new()
        .route("/facilities/{facility_id}/fees", get(list))
        .route("/facilities/{facility_id}/fees/earned", get(earned))
        .route(
            "/facilities/{facility_id}/fees/{fee_id}/employee",
            put(assign),
        )
        .route(
            "/facilities/{facility_id}/fee-payments",
            get(payments).post(pay),
        )
        .route(
            "/facilities/{facility_id}/fee-payments/{payment_id}",
            get(payment),
        )
        .route(
            "/facilities/{facility_id}/fee-payments/{payment_id}/void",
            post(void),
        )
}

/// Shares of paid invoices that belong to a person
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/fees", operation_id = "listFees", tag = "finance",
    params(("facility_id" = Uuid, Path), FeeQuery),
    responses((status = 200, body = List<Fee>), (status = 403, body = ErrorBody)))]
pub async fn list(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Query(q): Query<FeeQuery>,
) -> ApiResult<Json<List<Fee>>> {
    Ok(Json(List {
        items: uc::list(&app, &a.principal, facility_id, &q).await?,
    }))
}

/// What each person earned in a period
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/fees/earned", operation_id = "feesEarned", tag = "finance",
    params(("facility_id" = Uuid, Path), PeriodQuery),
    responses((status = 200, body = List<FeeEarned>), (status = 403, body = ErrorBody)))]
pub async fn earned(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Query(q): Query<PeriodQuery>,
) -> ApiResult<Json<List<FeeEarned>>> {
    Ok(Json(List {
        items: uc::earned(&app, &a.principal, facility_id, &q).await?,
    }))
}

/// Name who earned a share
#[utoipa::path(put, path = "/api/v1/facilities/{facility_id}/fees/{fee_id}/employee", operation_id = "assignFee", tag = "finance",
    params(("facility_id" = Uuid, Path), ("fee_id" = Uuid, Path)), request_body = FeeAssignInput,
    responses((status = 200, body = Fee), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn assign(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, fee_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<FeeAssignInput>,
) -> ApiResult<Json<Fee>> {
    Ok(Json(
        uc::assign(&app, &meta, &a.principal, facility_id, fee_id, &req).await?,
    ))
}

/// Fees paid out in a period
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/fee-payments", operation_id = "listFeePayments", tag = "finance",
    params(("facility_id" = Uuid, Path), PeriodQuery),
    responses((status = 200, body = List<FeePayment>), (status = 403, body = ErrorBody)))]
pub async fn payments(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Query(q): Query<PeriodQuery>,
) -> ApiResult<Json<List<FeePayment>>> {
    Ok(Json(List {
        items: uc::payments(&app, &a.principal, facility_id, &q).await?,
    }))
}

/// Pay a person's fees of a period
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/fee-payments", operation_id = "payFees", tag = "finance",
    params(("facility_id" = Uuid, Path)), request_body = FeePaymentInput,
    responses((status = 201, body = FeePaymentDetail), (status = 403, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn pay(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Json(req): Json<FeePaymentInput>,
) -> ApiResult<(StatusCode, Json<FeePaymentDetail>)> {
    Ok((
        StatusCode::CREATED,
        Json(uc::pay(&app, &meta, &a.principal, facility_id, &req).await?),
    ))
}

/// A payment and the shares it covers
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/fee-payments/{payment_id}", operation_id = "getFeePayment", tag = "finance",
    params(("facility_id" = Uuid, Path), ("payment_id" = Uuid, Path)),
    responses((status = 200, body = FeePaymentDetail), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody)))]
pub async fn payment(
    State(app): State<App>,
    a: Auth,
    Path((facility_id, payment_id)): Path<(Uuid, Uuid)>,
) -> ApiResult<Json<FeePaymentDetail>> {
    Ok(Json(
        uc::payment(&app, &a.principal, facility_id, payment_id).await?,
    ))
}

/// Cancel a payment; its shares are unpaid again
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/fee-payments/{payment_id}/void", operation_id = "voidFeePayment", tag = "finance",
    params(("facility_id" = Uuid, Path), ("payment_id" = Uuid, Path)), request_body = FeePaymentVoid,
    responses((status = 200, body = FeePayment), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn void(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, payment_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<FeePaymentVoid>,
) -> ApiResult<Json<FeePayment>> {
    Ok(Json(
        uc::void(&app, &meta, &a.principal, facility_id, payment_id, &req).await?,
    ))
}
