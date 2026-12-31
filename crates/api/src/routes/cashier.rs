// SPDX-License-Identifier: AGPL-3.0-or-later
//! Extra charges, deposits, guarantors, receivables and cashier shifts.

use crate::error::{ApiResult, ErrorBody};
use crate::extract::{Auth, Meta};
use axum::extract::{Path, Query, State};
use axum::routing::{delete, get, post, put};
use axum::{Json, Router};
use http::StatusCode;
use rosela_app::App;
use rosela_app::dto::{
    Adjustment, AdjustmentInput, CashPeriodQuery, CashierShift, CloseShiftInput, Collection,
    CollectionDecision, CollectionDetail, CollectionInput, CollectionPaymentInput,
    CurrentCashierShift, Deposit, DepositBalance, DepositInput, Guarantor, GuarantorInput,
    InvoiceSettings, List, OpenShiftInput, PatientDeposit, Receivable, ReceivableDetail,
    ReceivableInput, ReceivablePaymentInput, ReceivableQuery,
};
use rosela_app::usecase::cashier as uc;
use uuid::Uuid;

pub fn routes() -> Router<App> {
    Router::new()
        .route(
            "/facilities/{facility_id}/visits/{visit_id}/adjustments",
            get(adjustments).post(add_adjustment),
        )
        .route(
            "/facilities/{facility_id}/visits/{visit_id}/adjustments/{adjustment_id}",
            delete(remove_adjustment),
        )
        .route(
            "/facilities/{facility_id}/invoice-settings",
            get(settings).put(save_settings),
        )
        .route(
            "/facilities/{facility_id}/guarantors",
            get(guarantors).post(create_guarantor),
        )
        .route(
            "/facilities/{facility_id}/guarantors/{guarantor_id}",
            put(update_guarantor),
        )
        .route("/facilities/{facility_id}/deposits", get(deposits))
        .route(
            "/facilities/{facility_id}/deposit-balances",
            get(deposit_balances),
        )
        .route(
            "/facilities/{facility_id}/patients/{patient_id}/deposit",
            get(patient_deposit).post(save_deposit),
        )
        .route(
            "/facilities/{facility_id}/receivables",
            get(receivables).post(create_receivable),
        )
        .route(
            "/facilities/{facility_id}/receivables/{receivable_id}",
            get(receivable),
        )
        .route(
            "/facilities/{facility_id}/receivables/{receivable_id}/payments",
            post(pay_receivable),
        )
        .route(
            "/facilities/{facility_id}/collections",
            get(collections).post(create_collection),
        )
        .route(
            "/facilities/{facility_id}/collections/{collection_id}",
            get(collection),
        )
        .route(
            "/facilities/{facility_id}/collections/{collection_id}/decision",
            post(decide_collection),
        )
        .route(
            "/facilities/{facility_id}/collections/{collection_id}/payments",
            post(pay_collection),
        )
        .route("/facilities/{facility_id}/cashier-shifts", get(shifts))
        .route(
            "/facilities/{facility_id}/cashier-shifts/current",
            get(current_shift),
        )
        .route(
            "/facilities/{facility_id}/cashier-shifts/open",
            post(open_shift),
        )
        .route(
            "/facilities/{facility_id}/cashier-shifts/close",
            post(close_shift),
        )
}

/// Extra charges and discounts of a visit
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/visits/{visit_id}/adjustments", operation_id = "listAdjustments", tag = "billing",
    params(("facility_id" = Uuid, Path), ("visit_id" = Uuid, Path)),
    responses((status = 200, body = List<Adjustment>), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody)))]
pub async fn adjustments(
    State(app): State<App>,
    a: Auth,
    Path((facility_id, visit_id)): Path<(Uuid, Uuid)>,
) -> ApiResult<Json<List<Adjustment>>> {
    Ok(Json(List {
        items: uc::adjustments(&app, &a.principal, facility_id, visit_id).await?,
    }))
}

/// Adds an extra charge or a discount to an unpaid visit
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/visits/{visit_id}/adjustments", operation_id = "addAdjustment", tag = "billing",
    params(("facility_id" = Uuid, Path), ("visit_id" = Uuid, Path)), request_body = AdjustmentInput,
    responses((status = 200, body = List<Adjustment>), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn add_adjustment(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, visit_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<AdjustmentInput>,
) -> ApiResult<Json<List<Adjustment>>> {
    Ok(Json(List {
        items: uc::add_adjustment(&app, &meta, &a.principal, facility_id, visit_id, &req).await?,
    }))
}

/// Takes an extra charge or a discount off again
#[utoipa::path(delete, path = "/api/v1/facilities/{facility_id}/visits/{visit_id}/adjustments/{adjustment_id}", operation_id = "removeAdjustment", tag = "billing",
    params(("facility_id" = Uuid, Path), ("visit_id" = Uuid, Path), ("adjustment_id" = Uuid, Path)),
    responses((status = 200, body = List<Adjustment>), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn remove_adjustment(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, visit_id, adjustment_id)): Path<(Uuid, Uuid, Uuid)>,
) -> ApiResult<Json<List<Adjustment>>> {
    Ok(Json(List {
        items: uc::remove_adjustment(
            &app,
            &meta,
            &a.principal,
            facility_id,
            visit_id,
            adjustment_id,
        )
        .await?,
    }))
}

/// Settings of the invoices
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/invoice-settings", operation_id = "getInvoiceSettings", tag = "billing",
    params(("facility_id" = Uuid, Path)),
    responses((status = 200, body = InvoiceSettings), (status = 403, body = ErrorBody)))]
pub async fn settings(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
) -> ApiResult<Json<InvoiceSettings>> {
    Ok(Json(uc::settings(&app, &a.principal, facility_id).await?))
}

/// Changes the settings of the invoices
#[utoipa::path(put, path = "/api/v1/facilities/{facility_id}/invoice-settings", operation_id = "saveInvoiceSettings", tag = "billing",
    params(("facility_id" = Uuid, Path)), request_body = InvoiceSettings,
    responses((status = 200, body = InvoiceSettings), (status = 403, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn save_settings(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Json(req): Json<InvoiceSettings>,
) -> ApiResult<Json<InvoiceSettings>> {
    Ok(Json(
        uc::save_settings(&app, &meta, &a.principal, facility_id, &req).await?,
    ))
}

/// Insurers and companies that pay for patients
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/guarantors", operation_id = "listGuarantors", tag = "billing",
    params(("facility_id" = Uuid, Path)),
    responses((status = 200, body = List<Guarantor>), (status = 403, body = ErrorBody)))]
pub async fn guarantors(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
) -> ApiResult<Json<List<Guarantor>>> {
    Ok(Json(List {
        items: uc::guarantors(&app, &a.principal, facility_id).await?,
    }))
}

/// Adds a guarantor
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/guarantors", operation_id = "createGuarantor", tag = "billing",
    params(("facility_id" = Uuid, Path)), request_body = GuarantorInput,
    responses((status = 201, body = Guarantor), (status = 403, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn create_guarantor(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Json(req): Json<GuarantorInput>,
) -> ApiResult<(StatusCode, Json<Guarantor>)> {
    Ok((
        StatusCode::CREATED,
        Json(uc::save_guarantor(&app, &meta, &a.principal, facility_id, None, &req).await?),
    ))
}

/// Changes a guarantor
#[utoipa::path(put, path = "/api/v1/facilities/{facility_id}/guarantors/{guarantor_id}", operation_id = "updateGuarantor", tag = "billing",
    params(("facility_id" = Uuid, Path), ("guarantor_id" = Uuid, Path)), request_body = GuarantorInput,
    responses((status = 200, body = Guarantor), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn update_guarantor(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, guarantor_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<GuarantorInput>,
) -> ApiResult<Json<Guarantor>> {
    Ok(Json(
        uc::save_guarantor(
            &app,
            &meta,
            &a.principal,
            facility_id,
            Some(guarantor_id),
            &req,
        )
        .await?,
    ))
}

/// Deposits taken, used and given back in a period
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/deposits", operation_id = "listDeposits", tag = "billing",
    params(("facility_id" = Uuid, Path), CashPeriodQuery),
    responses((status = 200, body = List<Deposit>), (status = 403, body = ErrorBody)))]
pub async fn deposits(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Query(q): Query<CashPeriodQuery>,
) -> ApiResult<Json<List<Deposit>>> {
    Ok(Json(List {
        items: uc::deposits(&app, &a.principal, facility_id, &q).await?,
    }))
}

/// Patients with money on deposit
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/deposit-balances", operation_id = "listDepositBalances", tag = "billing",
    params(("facility_id" = Uuid, Path)),
    responses((status = 200, body = List<DepositBalance>), (status = 403, body = ErrorBody)))]
pub async fn deposit_balances(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
) -> ApiResult<Json<List<DepositBalance>>> {
    Ok(Json(List {
        items: uc::deposit_balances(&app, &a.principal, facility_id).await?,
    }))
}

/// A patient's deposit and its history
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/patients/{patient_id}/deposit", operation_id = "getPatientDeposit", tag = "billing",
    params(("facility_id" = Uuid, Path), ("patient_id" = Uuid, Path)),
    responses((status = 200, body = PatientDeposit), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody)))]
pub async fn patient_deposit(
    State(app): State<App>,
    a: Auth,
    Path((facility_id, patient_id)): Path<(Uuid, Uuid)>,
) -> ApiResult<Json<PatientDeposit>> {
    Ok(Json(
        uc::patient_deposit(&app, &a.principal, facility_id, patient_id).await?,
    ))
}

/// Takes a deposit or gives it back
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/patients/{patient_id}/deposit", operation_id = "recordDeposit", tag = "billing",
    params(("facility_id" = Uuid, Path), ("patient_id" = Uuid, Path)), request_body = DepositInput,
    responses((status = 200, body = PatientDeposit), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn save_deposit(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, patient_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<DepositInput>,
) -> ApiResult<Json<PatientDeposit>> {
    Ok(Json(
        uc::save_deposit(&app, &meta, &a.principal, facility_id, patient_id, &req).await?,
    ))
}

/// What patients, guarantors, BPJS and others owe
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/receivables", operation_id = "listReceivables", tag = "billing",
    params(("facility_id" = Uuid, Path), ReceivableQuery),
    responses((status = 200, body = List<Receivable>), (status = 403, body = ErrorBody)))]
pub async fn receivables(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Query(q): Query<ReceivableQuery>,
) -> ApiResult<Json<List<Receivable>>> {
    Ok(Json(List {
        items: uc::receivables(&app, &a.principal, facility_id, &q).await?,
    }))
}

/// Writes down a service outside a visit, or a loan
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/receivables", operation_id = "createReceivable", tag = "billing",
    params(("facility_id" = Uuid, Path)), request_body = ReceivableInput,
    responses((status = 201, body = ReceivableDetail), (status = 403, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn create_receivable(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Json(req): Json<ReceivableInput>,
) -> ApiResult<(StatusCode, Json<ReceivableDetail>)> {
    Ok((
        StatusCode::CREATED,
        Json(uc::create_receivable(&app, &meta, &a.principal, facility_id, &req).await?),
    ))
}

/// A receivable with its payments
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/receivables/{receivable_id}", operation_id = "getReceivable", tag = "billing",
    params(("facility_id" = Uuid, Path), ("receivable_id" = Uuid, Path)),
    responses((status = 200, body = ReceivableDetail), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody)))]
pub async fn receivable(
    State(app): State<App>,
    a: Auth,
    Path((facility_id, receivable_id)): Path<(Uuid, Uuid)>,
) -> ApiResult<Json<ReceivableDetail>> {
    Ok(Json(
        uc::receivable(&app, &a.principal, facility_id, receivable_id).await?,
    ))
}

/// Records a payment or a write-off
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/receivables/{receivable_id}/payments", operation_id = "payReceivable", tag = "billing",
    params(("facility_id" = Uuid, Path), ("receivable_id" = Uuid, Path)), request_body = ReceivablePaymentInput,
    responses((status = 200, body = ReceivableDetail), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn pay_receivable(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, receivable_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<ReceivablePaymentInput>,
) -> ApiResult<Json<ReceivableDetail>> {
    Ok(Json(
        uc::pay_receivable(&app, &meta, &a.principal, facility_id, receivable_id, &req).await?,
    ))
}

/// Bills to guarantors and BPJS
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/collections", operation_id = "listCollections", tag = "billing",
    params(("facility_id" = Uuid, Path)),
    responses((status = 200, body = List<Collection>), (status = 403, body = ErrorBody)))]
pub async fn collections(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
) -> ApiResult<Json<List<Collection>>> {
    Ok(Json(List {
        items: uc::collections(&app, &a.principal, facility_id).await?,
    }))
}

/// Bills several receivables at once
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/collections", operation_id = "createCollection", tag = "billing",
    params(("facility_id" = Uuid, Path)), request_body = CollectionInput,
    responses((status = 201, body = CollectionDetail), (status = 403, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn create_collection(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Json(req): Json<CollectionInput>,
) -> ApiResult<(StatusCode, Json<CollectionDetail>)> {
    Ok((
        StatusCode::CREATED,
        Json(uc::create_collection(&app, &meta, &a.principal, facility_id, &req).await?),
    ))
}

/// A bill with what is on it
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/collections/{collection_id}", operation_id = "getCollection", tag = "billing",
    params(("facility_id" = Uuid, Path), ("collection_id" = Uuid, Path)),
    responses((status = 200, body = CollectionDetail), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody)))]
pub async fn collection(
    State(app): State<App>,
    a: Auth,
    Path((facility_id, collection_id)): Path<(Uuid, Uuid)>,
) -> ApiResult<Json<CollectionDetail>> {
    Ok(Json(
        uc::collection(&app, &a.principal, facility_id, collection_id).await?,
    ))
}

/// Approves or cancels a draft bill
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/collections/{collection_id}/decision", operation_id = "decideCollection", tag = "billing",
    params(("facility_id" = Uuid, Path), ("collection_id" = Uuid, Path)), request_body = CollectionDecision,
    responses((status = 200, body = CollectionDetail), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn decide_collection(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, collection_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<CollectionDecision>,
) -> ApiResult<Json<CollectionDetail>> {
    Ok(Json(
        uc::decide_collection(&app, &meta, &a.principal, facility_id, collection_id, &req).await?,
    ))
}

/// Records one payment for a whole bill
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/collections/{collection_id}/payments", operation_id = "payCollection", tag = "billing",
    params(("facility_id" = Uuid, Path), ("collection_id" = Uuid, Path)), request_body = CollectionPaymentInput,
    responses((status = 200, body = CollectionDetail), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn pay_collection(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, collection_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<CollectionPaymentInput>,
) -> ApiResult<Json<CollectionDetail>> {
    Ok(Json(
        uc::pay_collection(&app, &meta, &a.principal, facility_id, collection_id, &req).await?,
    ))
}

/// Cashier shifts of a period
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/cashier-shifts", operation_id = "listCashierShifts", tag = "billing",
    params(("facility_id" = Uuid, Path), CashPeriodQuery),
    responses((status = 200, body = List<CashierShift>), (status = 403, body = ErrorBody)))]
pub async fn shifts(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Query(q): Query<CashPeriodQuery>,
) -> ApiResult<Json<List<CashierShift>>> {
    Ok(Json(List {
        items: uc::shifts(&app, &a.principal, facility_id, &q).await?,
    }))
}

/// The signed-in user's open shift
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/cashier-shifts/current", operation_id = "getCurrentCashierShift", tag = "billing",
    params(("facility_id" = Uuid, Path)),
    responses((status = 200, body = CurrentCashierShift), (status = 403, body = ErrorBody)))]
pub async fn current_shift(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
) -> ApiResult<Json<CurrentCashierShift>> {
    Ok(Json(
        uc::current_shift(&app, &a.principal, facility_id).await?,
    ))
}

/// Starts a shift with the cash in the drawer
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/cashier-shifts/open", operation_id = "openCashierShift", tag = "billing",
    params(("facility_id" = Uuid, Path)), request_body = OpenShiftInput,
    responses((status = 200, body = CurrentCashierShift), (status = 403, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn open_shift(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Json(req): Json<OpenShiftInput>,
) -> ApiResult<Json<CurrentCashierShift>> {
    Ok(Json(
        uc::open_shift(&app, &meta, &a.principal, facility_id, &req).await?,
    ))
}

/// Ends the shift with the cash counted
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/cashier-shifts/close", operation_id = "closeCashierShift", tag = "billing",
    params(("facility_id" = Uuid, Path)), request_body = CloseShiftInput,
    responses((status = 200, body = CashierShift), (status = 403, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn close_shift(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Json(req): Json<CloseShiftInput>,
) -> ApiResult<Json<CashierShift>> {
    Ok(Json(
        uc::close_shift(&app, &meta, &a.principal, facility_id, &req).await?,
    ))
}
