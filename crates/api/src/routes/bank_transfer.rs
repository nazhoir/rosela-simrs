// SPDX-License-Identifier: AGPL-3.0-or-later
//! Payments to suppliers and creditors through the bank.

use crate::error::{ApiResult, ErrorBody};
use crate::extract::{Auth, Meta};
use axum::extract::{Path, Query, State};
use axum::routing::{get, post};
use axum::{Json, Router};
use http::StatusCode;
use rosela_app::App;
use rosela_app::dto::{
    BankTransfer, BankTransferDecision, BankTransferInput, BankTransferQuery, List, PayeeAccount,
    PayeeAccountInput,
};
use rosela_app::usecase::bank_transfer;
use uuid::Uuid;

pub fn routes() -> Router<App> {
    Router::new()
        .route(
            "/facilities/{facility_id}/payee-accounts",
            get(accounts).put(save_account),
        )
        .route(
            "/facilities/{facility_id}/payee-accounts/{account_id}/check",
            post(check_account),
        )
        .route(
            "/facilities/{facility_id}/bank-transfers",
            get(list).post(request),
        )
        .route(
            "/facilities/{facility_id}/bank-transfers/{transfer_id}/decision",
            post(decide),
        )
        .route(
            "/facilities/{facility_id}/bank-transfers/{transfer_id}/check",
            post(check),
        )
}

/// The accounts suppliers and creditors are paid on
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/payee-accounts", operation_id = "listPayeeAccounts", tag = "finance",
    params(("facility_id" = Uuid, Path)),
    responses((status = 200, body = List<PayeeAccount>), (status = 403, body = ErrorBody)))]
pub async fn accounts(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
) -> ApiResult<Json<List<PayeeAccount>>> {
    Ok(Json(List {
        items: bank_transfer::accounts(&app, &a.principal, facility_id).await?,
    }))
}

/// Sets the account of a supplier or creditor
#[utoipa::path(put, path = "/api/v1/facilities/{facility_id}/payee-accounts", operation_id = "savePayeeAccount", tag = "finance",
    params(("facility_id" = Uuid, Path)), request_body = PayeeAccountInput,
    responses((status = 200, body = PayeeAccount), (status = 403, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn save_account(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Json(input): Json<PayeeAccountInput>,
) -> ApiResult<Json<PayeeAccount>> {
    Ok(Json(
        bank_transfer::save_account(&app, &meta, &a.principal, facility_id, &input).await?,
    ))
}

/// Asks the bank whose account it is
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/payee-accounts/{account_id}/check", operation_id = "checkPayeeAccount", tag = "finance",
    params(("facility_id" = Uuid, Path), ("account_id" = Uuid, Path)),
    responses((status = 200, body = PayeeAccount), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn check_account(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, account_id)): Path<(Uuid, Uuid)>,
) -> ApiResult<Json<PayeeAccount>> {
    Ok(Json(
        bank_transfer::check_account(&app, &meta, &a.principal, facility_id, account_id).await?,
    ))
}

/// Payments through the bank, newest first
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/bank-transfers", operation_id = "listBankTransfers", tag = "finance",
    params(("facility_id" = Uuid, Path), BankTransferQuery),
    responses((status = 200, body = List<BankTransfer>), (status = 403, body = ErrorBody)))]
pub async fn list(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Query(q): Query<BankTransferQuery>,
) -> ApiResult<Json<List<BankTransfer>>> {
    Ok(Json(List {
        items: bank_transfer::list(&app, &a.principal, facility_id, &q).await?,
    }))
}

/// Asks for debts to be paid through the bank
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/bank-transfers", operation_id = "requestBankTransfer", tag = "finance",
    params(("facility_id" = Uuid, Path)), request_body = BankTransferInput,
    responses((status = 201, body = BankTransfer), (status = 403, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn request(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Json(input): Json<BankTransferInput>,
) -> ApiResult<(StatusCode, Json<BankTransfer>)> {
    let made = bank_transfer::request(&app, &meta, &a.principal, facility_id, &input).await?;
    Ok((StatusCode::CREATED, Json(made)))
}

/// Approves a transfer, which sends it at once, or turns it down
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/bank-transfers/{transfer_id}/decision", operation_id = "decideBankTransfer", tag = "finance",
    params(("facility_id" = Uuid, Path), ("transfer_id" = Uuid, Path)), request_body = BankTransferDecision,
    responses((status = 200, body = BankTransfer), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn decide(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, transfer_id)): Path<(Uuid, Uuid)>,
    Json(input): Json<BankTransferDecision>,
) -> ApiResult<Json<BankTransfer>> {
    Ok(Json(
        bank_transfer::decide(&app, &meta, &a.principal, facility_id, transfer_id, &input).await?,
    ))
}

/// Asks the bank what became of a transfer
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/bank-transfers/{transfer_id}/check", operation_id = "checkBankTransfer", tag = "finance",
    params(("facility_id" = Uuid, Path), ("transfer_id" = Uuid, Path)),
    responses((status = 200, body = BankTransfer), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn check(
    State(app): State<App>,
    a: Auth,
    Path((facility_id, transfer_id)): Path<(Uuid, Uuid)>,
) -> ApiResult<Json<BankTransfer>> {
    Ok(Json(
        bank_transfer::check(&app, &a.principal, facility_id, transfer_id).await?,
    ))
}
