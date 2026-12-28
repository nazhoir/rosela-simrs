// SPDX-License-Identifier: AGPL-3.0-or-later
//! The outpatient cashier: polyclinic tariffs, invoices and payments.

use crate::error::{ApiError, ApiResult, ErrorBody};
use crate::extract::{Auth, Meta};
use crate::stream::staff_events;
use axum::extract::{Path, Query, State};
use axum::response::sse::{Event, Sse};
use axum::routing::{get, post, put};
use axum::{Json, Router};
use futures_util::Stream;
use rosela_app::App;
use rosela_app::dto::{
    CashierDay, CashierQuery, Invoice, List, PaymentInput, UnitTariff, UnitTariffInput, VoidInvoice,
};
use rosela_app::usecase::billing as uc;
use std::convert::Infallible;
use uuid::Uuid;

pub fn routes() -> Router<App> {
    Router::new()
        .route(
            "/facilities/{facility_id}/billing/unit-tariffs",
            get(unit_tariffs),
        )
        .route(
            "/facilities/{facility_id}/billing/unit-tariffs/{unit_id}",
            put(set_unit_tariff),
        )
        .route("/facilities/{facility_id}/billing/day", get(day))
        .route("/facilities/{facility_id}/billing/events", get(events))
        .route(
            "/facilities/{facility_id}/visits/{visit_id}/invoice",
            post(prepare),
        )
        .route(
            "/facilities/{facility_id}/invoices/{invoice_id}",
            get(get_one),
        )
        .route(
            "/facilities/{facility_id}/invoices/{invoice_id}/pay",
            post(pay),
        )
        .route(
            "/facilities/{facility_id}/invoices/{invoice_id}/void",
            post(void),
        )
}

/// The tariffs each outpatient polyclinic charges by itself
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/billing/unit-tariffs", operation_id = "listUnitTariffs", tag = "billing",
    params(("facility_id" = Uuid, Path)),
    responses((status = 200, body = List<UnitTariff>), (status = 403, body = ErrorBody)))]
pub async fn unit_tariffs(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
) -> ApiResult<Json<List<UnitTariff>>> {
    Ok(Json(List {
        items: uc::unit_tariffs(&app, &a.principal, facility_id).await?,
    }))
}

/// Chooses the registration and consultation tariffs of a polyclinic
#[utoipa::path(put, path = "/api/v1/facilities/{facility_id}/billing/unit-tariffs/{unit_id}", operation_id = "setUnitTariff", tag = "billing",
    params(("facility_id" = Uuid, Path), ("unit_id" = Uuid, Path)), request_body = UnitTariffInput,
    responses((status = 200, body = UnitTariff), (status = 404, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn set_unit_tariff(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, unit_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<UnitTariffInput>,
) -> ApiResult<Json<UnitTariff>> {
    Ok(Json(
        uc::set_unit_tariff(&app, &meta, &a.principal, facility_id, unit_id, &req).await?,
    ))
}

/// The cashier's day: visits with what they owe, and money received
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/billing/day", operation_id = "cashierDay", tag = "billing",
    params(("facility_id" = Uuid, Path), CashierQuery),
    responses((status = 200, body = CashierDay), (status = 403, body = ErrorBody)))]
pub async fn day(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Query(q): Query<CashierQuery>,
) -> ApiResult<Json<CashierDay>> {
    Ok(Json(
        uc::day(&app, &a.principal, facility_id, q.date).await?,
    ))
}

/// Prepares the invoice of a finished visit, or brings an open one up to date
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/visits/{visit_id}/invoice", operation_id = "prepareInvoice", tag = "billing",
    params(("facility_id" = Uuid, Path), ("visit_id" = Uuid, Path)),
    responses((status = 200, body = Invoice), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody)))]
pub async fn prepare(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, visit_id)): Path<(Uuid, Uuid)>,
) -> ApiResult<Json<Invoice>> {
    Ok(Json(
        uc::prepare(&app, &meta, &a.principal, facility_id, visit_id).await?,
    ))
}

/// One invoice with its payment, as printed on the receipt
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/invoices/{invoice_id}", operation_id = "getInvoice", tag = "billing",
    params(("facility_id" = Uuid, Path), ("invoice_id" = Uuid, Path)),
    responses((status = 200, body = Invoice), (status = 404, body = ErrorBody)))]
pub async fn get_one(
    State(app): State<App>,
    a: Auth,
    Path((facility_id, id)): Path<(Uuid, Uuid)>,
) -> ApiResult<Json<Invoice>> {
    Ok(Json(uc::get(&app, &a.principal, facility_id, id).await?))
}

/// Takes payment in full, in cash or by card on the EDC terminal
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/invoices/{invoice_id}/pay", operation_id = "payInvoice", tag = "billing",
    params(("facility_id" = Uuid, Path), ("invoice_id" = Uuid, Path)), request_body = PaymentInput,
    responses((status = 200, body = Invoice), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn pay(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, id)): Path<(Uuid, Uuid)>,
    Json(req): Json<PaymentInput>,
) -> ApiResult<Json<Invoice>> {
    Ok(Json(
        uc::pay(&app, &meta, &a.principal, facility_id, id, &req).await?,
    ))
}

/// Voids an invoice with a reason; money is given back outside the system
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/invoices/{invoice_id}/void", operation_id = "voidInvoice", tag = "billing",
    params(("facility_id" = Uuid, Path), ("invoice_id" = Uuid, Path)), request_body = VoidInvoice,
    responses((status = 200, body = Invoice), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody)))]
pub async fn void(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, id)): Path<(Uuid, Uuid)>,
    Json(req): Json<VoidInvoice>,
) -> ApiResult<Json<Invoice>> {
    Ok(Json(
        uc::void(&app, &meta, &a.principal, facility_id, id, &req.reason).await?,
    ))
}

/// Live changes of what the cashier can charge
///
/// `billing.changed` carries `visit_id`: reload the day. Events missed
/// while disconnected are not repeated.
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/billing/events", operation_id = "billingEvents", tag = "billing",
    params(("facility_id" = Uuid, Path)),
    responses((status = 200, description = "Event stream", content_type = "text/event-stream"), (status = 403, body = ErrorBody)))]
pub async fn events(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
) -> Result<Sse<impl Stream<Item = Result<Event, Infallible>>>, ApiError> {
    let subscription = uc::subscribe(&app, &a.principal, facility_id).await?;
    Ok(staff_events(app, &a, subscription))
}
