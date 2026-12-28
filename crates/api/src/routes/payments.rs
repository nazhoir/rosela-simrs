// SPDX-License-Identifier: AGPL-3.0-or-later
//! Bank payments over SNAP BI: settings, virtual accounts and dynamic QRIS
//! for an invoice, the bank's notifications and reconciliation.

use crate::error::{ApiResult, ErrorBody};
use crate::extract::{Auth, Meta};
use axum::extract::{Path, Query, State};
use axum::routing::{get, post, put};
use axum::{Json, Router};
use http::{HeaderMap, StatusCode};
use rosela_app::App;
use rosela_app::dto::{
    BankPayment, BankPaymentInput, BankPaymentQuery, List, MatchInput, PaymentGatewayInput,
    PaymentGatewaySettings, Reconciliation, ReconciliationQuery, StatementFetchInput,
};
use rosela_app::usecase::payments as uc;
use serde_json::Value;
use uuid::Uuid;

pub fn routes() -> Router<App> {
    Router::new()
        .route(
            "/facilities/{facility_id}/payments/gateway",
            get(settings).put(save_settings),
        )
        .route(
            "/facilities/{facility_id}/invoices/{invoice_id}/bank-payments",
            post(issue),
        )
        .route("/facilities/{facility_id}/bank-payments", get(list))
        .route(
            "/facilities/{facility_id}/bank-payments/{payment_id}",
            get(get_one),
        )
        .route(
            "/facilities/{facility_id}/bank-payments/{payment_id}/check",
            post(check),
        )
        .route(
            "/facilities/{facility_id}/bank-payments/{payment_id}/cancel",
            post(cancel),
        )
        .route("/payments/snap/{facility_id}/notify", post(notify))
        .route(
            "/facilities/{facility_id}/payments/reconciliation",
            get(reconciliation),
        )
        .route(
            "/facilities/{facility_id}/payments/statement",
            post(fetch_statement),
        )
        .route(
            "/facilities/{facility_id}/payments/statement/{line_id}/match",
            put(match_line),
        )
}

#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/payments/gateway", operation_id = "getPaymentGateway", tag = "payments",
    params(("facility_id" = Uuid, Path)),
    responses((status = 200, body = PaymentGatewaySettings), (status = 403, body = ErrorBody)))]
pub async fn settings(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
) -> ApiResult<Json<PaymentGatewaySettings>> {
    Ok(Json(uc::settings(&app, &a.principal, facility_id).await?))
}

/// Saves the facility's SNAP settings; secrets left empty are kept
#[utoipa::path(put, path = "/api/v1/facilities/{facility_id}/payments/gateway", operation_id = "savePaymentGateway", tag = "payments",
    params(("facility_id" = Uuid, Path)), request_body = PaymentGatewayInput,
    responses((status = 200, body = PaymentGatewaySettings), (status = 422, body = ErrorBody)))]
pub async fn save_settings(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Json(req): Json<PaymentGatewayInput>,
) -> ApiResult<Json<PaymentGatewaySettings>> {
    Ok(Json(
        uc::save_settings(&app, &meta, &a.principal, facility_id, &req).await?,
    ))
}

/// Issues a virtual account or a dynamic QRIS for the invoice's total
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/invoices/{invoice_id}/bank-payments", operation_id = "issueBankPayment", tag = "payments",
    params(("facility_id" = Uuid, Path), ("invoice_id" = Uuid, Path)), request_body = BankPaymentInput,
    responses((status = 201, body = BankPayment), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody), (status = 502, body = ErrorBody)))]
pub async fn issue(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, invoice_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<BankPaymentInput>,
) -> ApiResult<(StatusCode, Json<BankPayment>)> {
    Ok((
        StatusCode::CREATED,
        Json(uc::issue(&app, &meta, &a.principal, facility_id, invoice_id, &req).await?),
    ))
}

#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/bank-payments", operation_id = "listBankPayments", tag = "payments",
    params(("facility_id" = Uuid, Path), BankPaymentQuery),
    responses((status = 200, body = List<BankPayment>), (status = 403, body = ErrorBody)))]
pub async fn list(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Query(q): Query<BankPaymentQuery>,
) -> ApiResult<Json<List<BankPayment>>> {
    Ok(Json(List {
        items: uc::list(&app, &a.principal, facility_id, &q).await?,
    }))
}

#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/bank-payments/{payment_id}", operation_id = "getBankPayment", tag = "payments",
    params(("facility_id" = Uuid, Path), ("payment_id" = Uuid, Path)),
    responses((status = 200, body = BankPayment), (status = 404, body = ErrorBody)))]
pub async fn get_one(
    State(app): State<App>,
    a: Auth,
    Path((facility_id, id)): Path<(Uuid, Uuid)>,
) -> ApiResult<Json<BankPayment>> {
    Ok(Json(uc::get(&app, &a.principal, facility_id, id).await?))
}

/// Asks the bank how the payment stands; settles the invoice once paid
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/bank-payments/{payment_id}/check", operation_id = "checkBankPayment", tag = "payments",
    params(("facility_id" = Uuid, Path), ("payment_id" = Uuid, Path)),
    responses((status = 200, body = BankPayment), (status = 404, body = ErrorBody), (status = 502, body = ErrorBody)))]
pub async fn check(
    State(app): State<App>,
    a: Auth,
    Path((facility_id, id)): Path<(Uuid, Uuid)>,
) -> ApiResult<Json<BankPayment>> {
    Ok(Json(uc::check(&app, &a.principal, facility_id, id).await?))
}

#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/bank-payments/{payment_id}/cancel", operation_id = "cancelBankPayment", tag = "payments",
    params(("facility_id" = Uuid, Path), ("payment_id" = Uuid, Path)),
    responses((status = 200, body = BankPayment), (status = 409, body = ErrorBody)))]
pub async fn cancel(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, id)): Path<(Uuid, Uuid)>,
) -> ApiResult<Json<BankPayment>> {
    Ok(Json(
        uc::cancel(&app, &meta, &a.principal, facility_id, id).await?,
    ))
}

/// Notification from the bank (SNAP); signed with the notification secret
#[utoipa::path(post, path = "/api/v1/payments/snap/{facility_id}/notify", operation_id = "snapNotify", tag = "payments",
    params(("facility_id" = Uuid, Path)), request_body = Object,
    responses((status = 200, body = Object), (status = 401, body = ErrorBody)))]
pub async fn notify(
    State(app): State<App>,
    Path(facility_id): Path<Uuid>,
    headers: HeaderMap,
    body: String,
) -> ApiResult<Json<Value>> {
    let header = |name: &str| {
        headers
            .get(name)
            .and_then(|v| v.to_str().ok())
            .unwrap_or_default()
            .to_owned()
    };
    Ok(Json(
        uc::notify(
            &app,
            facility_id,
            &header("x-timestamp"),
            &header("x-signature"),
            &body,
        )
        .await?,
    ))
}

#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/payments/reconciliation", operation_id = "getReconciliation", tag = "payments",
    params(("facility_id" = Uuid, Path), ReconciliationQuery),
    responses((status = 200, body = Reconciliation), (status = 403, body = ErrorBody)))]
pub async fn reconciliation(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Query(q): Query<ReconciliationQuery>,
) -> ApiResult<Json<Reconciliation>> {
    Ok(Json(
        uc::reconciliation(&app, &a.principal, facility_id, q.date).await?,
    ))
}

/// Reads the account statement of a day from the bank and matches it
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/payments/statement", operation_id = "fetchBankStatement", tag = "payments",
    params(("facility_id" = Uuid, Path)), request_body = StatementFetchInput,
    responses((status = 200, body = Reconciliation), (status = 409, body = ErrorBody), (status = 502, body = ErrorBody)))]
pub async fn fetch_statement(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Json(req): Json<StatementFetchInput>,
) -> ApiResult<Json<Reconciliation>> {
    Ok(Json(
        uc::fetch_statement(&app, &meta, &a.principal, facility_id, &req).await?,
    ))
}

#[utoipa::path(put, path = "/api/v1/facilities/{facility_id}/payments/statement/{line_id}/match", operation_id = "matchStatementLine", tag = "payments",
    params(("facility_id" = Uuid, Path), ("line_id" = Uuid, Path)), request_body = MatchInput,
    responses((status = 200, body = Reconciliation), (status = 404, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn match_line(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, line_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<MatchInput>,
) -> ApiResult<Json<Reconciliation>> {
    Ok(Json(
        uc::match_line(&app, &meta, &a.principal, facility_id, line_id, &req).await?,
    ))
}
