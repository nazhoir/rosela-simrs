// SPDX-License-Identifier: AGPL-3.0-or-later
//! The outpatient pharmacy: work list, review and handover.

use crate::error::{ApiError, ApiResult, ErrorBody};
use crate::extract::{Auth, Meta};
use crate::stream::staff_events;
use axum::extract::{Path, Query, State};
use axum::response::sse::{Event, Sse};
use axum::routing::{get, post};
use axum::{Json, Router};
use futures_util::Stream;
use rosela_app::App;
use rosela_app::dto::{
    DispenseInput, List, PharmacyEntry, PharmacyPrescription, PharmacyQuery, ReviewInput,
};
use rosela_app::usecase::pharmacy as uc;
use std::convert::Infallible;
use uuid::Uuid;

pub fn routes() -> Router<App> {
    Router::new()
        .route(
            "/facilities/{facility_id}/pharmacy/prescriptions",
            get(list),
        )
        .route(
            "/facilities/{facility_id}/pharmacy/prescriptions/{prescription_id}",
            get(get_one),
        )
        .route(
            "/facilities/{facility_id}/pharmacy/prescriptions/{prescription_id}/review",
            post(review),
        )
        .route(
            "/facilities/{facility_id}/pharmacy/prescriptions/{prescription_id}/dispense",
            post(dispense),
        )
        .route("/facilities/{facility_id}/pharmacy/events", get(events))
}

/// Prescriptions sent to the pharmacy from the visits of a day, oldest first
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/pharmacy/prescriptions", operation_id = "listPharmacyPrescriptions", tag = "pharmacy",
    params(("facility_id" = Uuid, Path), PharmacyQuery),
    responses((status = 200, body = List<PharmacyEntry>), (status = 403, body = ErrorBody)))]
pub async fn list(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Query(q): Query<PharmacyQuery>,
) -> ApiResult<Json<List<PharmacyEntry>>> {
    Ok(Json(List {
        items: uc::work_list(&app, &a.principal, facility_id, &q).await?,
    }))
}

/// One prescription with the patient's allergies and diagnoses
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/pharmacy/prescriptions/{prescription_id}", operation_id = "getPharmacyPrescription", tag = "pharmacy",
    params(("facility_id" = Uuid, Path), ("prescription_id" = Uuid, Path)),
    responses((status = 200, body = PharmacyPrescription), (status = 404, body = ErrorBody)))]
pub async fn get_one(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, id)): Path<(Uuid, Uuid)>,
) -> ApiResult<Json<PharmacyPrescription>> {
    Ok(Json(
        uc::get(&app, &meta, &a.principal, facility_id, id).await?,
    ))
}

/// Records the pharmacist's review (telaah resep); every check must pass
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/pharmacy/prescriptions/{prescription_id}/review", operation_id = "reviewPrescription", tag = "pharmacy",
    params(("facility_id" = Uuid, Path), ("prescription_id" = Uuid, Path)), request_body = ReviewInput,
    responses((status = 200, body = PharmacyPrescription), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn review(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, id)): Path<(Uuid, Uuid)>,
    Json(req): Json<ReviewInput>,
) -> ApiResult<Json<PharmacyPrescription>> {
    Ok(Json(
        uc::review(&app, &meta, &a.principal, facility_id, id, &req).await?,
    ))
}

/// Hands a reviewed prescription over, with what was given of each item
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/pharmacy/prescriptions/{prescription_id}/dispense", operation_id = "dispensePrescription", tag = "pharmacy",
    params(("facility_id" = Uuid, Path), ("prescription_id" = Uuid, Path)), request_body = DispenseInput,
    responses((status = 200, body = PharmacyPrescription), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn dispense(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, id)): Path<(Uuid, Uuid)>,
    Json(req): Json<DispenseInput>,
) -> ApiResult<Json<PharmacyPrescription>> {
    Ok(Json(
        uc::dispense(&app, &meta, &a.principal, facility_id, id, &req).await?,
    ))
}

/// Live changes of the pharmacy's work list
///
/// `pharmacy.changed` carries `prescription_id` and `status`: reload the
/// list. Events missed while disconnected are not repeated.
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/pharmacy/events", operation_id = "pharmacyEvents", tag = "pharmacy",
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
