// SPDX-License-Identifier: AGPL-3.0-or-later
//! Drugs of a visit after the handover, and drug prices.

use crate::error::{ApiResult, ErrorBody};
use crate::extract::{Auth, Meta};
use axum::extract::{Path, State};
use axum::routing::{get, post};
use axum::{Json, Router};
use rosela_app::App;
use rosela_app::dto::{
    CancelEntry, DoseInput, DrugPricing, DrugPricingInput, DrugReturnInput, UseInput,
    VisitMedication,
};
use rosela_app::usecase::medication as uc;
use uuid::Uuid;

pub fn routes() -> Router<App> {
    Router::new()
        .route(
            "/facilities/{facility_id}/visits/{visit_id}/medication",
            get(of_visit),
        )
        .route(
            "/facilities/{facility_id}/visits/{visit_id}/doses",
            post(give),
        )
        .route(
            "/facilities/{facility_id}/doses/{dose_id}/cancel",
            post(cancel_dose),
        )
        .route(
            "/facilities/{facility_id}/visits/{visit_id}/drugs-used",
            post(use_drugs),
        )
        .route(
            "/facilities/{facility_id}/drugs-used/{use_id}/cancel",
            post(cancel_use),
        )
        .route(
            "/facilities/{facility_id}/visits/{visit_id}/drug-returns",
            post(take_back),
        )
        .route(
            "/facilities/{facility_id}/pharmacy/pricing",
            get(pricing).put(save_pricing),
        )
}

/// The drugs of a visit, the doses given, goods used and returns
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/visits/{visit_id}/medication", operation_id = "getVisitMedication", tag = "pharmacy",
    params(("facility_id" = Uuid, Path), ("visit_id" = Uuid, Path)),
    responses((status = 200, body = VisitMedication), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody)))]
pub async fn of_visit(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, visit_id)): Path<(Uuid, Uuid)>,
) -> ApiResult<Json<VisitMedication>> {
    Ok(Json(
        uc::of_visit(&app, &meta, &a.principal, facility_id, visit_id).await?,
    ))
}

/// Record a dose given to the patient, or why it was not
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/visits/{visit_id}/doses", operation_id = "recordDose", tag = "pharmacy",
    params(("facility_id" = Uuid, Path), ("visit_id" = Uuid, Path)), request_body = DoseInput,
    responses((status = 200, body = VisitMedication), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn give(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, visit_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<DoseInput>,
) -> ApiResult<Json<VisitMedication>> {
    Ok(Json(
        uc::give(&app, &meta, &a.principal, facility_id, visit_id, &req).await?,
    ))
}

/// Cancel a dose recorded by mistake
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/doses/{dose_id}/cancel", operation_id = "cancelDose", tag = "pharmacy",
    params(("facility_id" = Uuid, Path), ("dose_id" = Uuid, Path)), request_body = CancelEntry,
    responses((status = 200, body = VisitMedication), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn cancel_dose(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, dose_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<CancelEntry>,
) -> ApiResult<Json<VisitMedication>> {
    Ok(Json(
        uc::cancel_dose(&app, &meta, &a.principal, facility_id, dose_id, &req).await?,
    ))
}

/// Record goods used for a patient without a prescription
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/visits/{visit_id}/drugs-used", operation_id = "useDrugs", tag = "pharmacy",
    params(("facility_id" = Uuid, Path), ("visit_id" = Uuid, Path)), request_body = UseInput,
    responses((status = 200, body = VisitMedication), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn use_drugs(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, visit_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<UseInput>,
) -> ApiResult<Json<VisitMedication>> {
    Ok(Json(
        uc::use_drugs(&app, &meta, &a.principal, facility_id, visit_id, &req).await?,
    ))
}

/// Cancel goods used and put them back
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/drugs-used/{use_id}/cancel", operation_id = "cancelDrugUse", tag = "pharmacy",
    params(("facility_id" = Uuid, Path), ("use_id" = Uuid, Path)), request_body = CancelEntry,
    responses((status = 200, body = VisitMedication), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn cancel_use(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, use_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<CancelEntry>,
) -> ApiResult<Json<VisitMedication>> {
    Ok(Json(
        uc::cancel_use(&app, &meta, &a.principal, facility_id, use_id, &req).await?,
    ))
}

/// Take drugs back from the ward
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/visits/{visit_id}/drug-returns", operation_id = "returnDrugs", tag = "pharmacy",
    params(("facility_id" = Uuid, Path), ("visit_id" = Uuid, Path)), request_body = DrugReturnInput,
    responses((status = 200, body = VisitMedication), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn take_back(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, visit_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<DrugReturnInput>,
) -> ApiResult<Json<VisitMedication>> {
    Ok(Json(
        uc::take_back(&app, &meta, &a.principal, facility_id, visit_id, &req).await?,
    ))
}

/// What decides the price of a drug
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/pharmacy/pricing", operation_id = "getDrugPricing", tag = "pharmacy",
    params(("facility_id" = Uuid, Path)),
    responses((status = 200, body = DrugPricing), (status = 403, body = ErrorBody)))]
pub async fn pricing(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
) -> ApiResult<Json<DrugPricing>> {
    Ok(Json(uc::pricing(&app, &a.principal, facility_id).await?))
}

/// Change what decides the price of a drug
#[utoipa::path(put, path = "/api/v1/facilities/{facility_id}/pharmacy/pricing", operation_id = "saveDrugPricing", tag = "pharmacy",
    params(("facility_id" = Uuid, Path)), request_body = DrugPricingInput,
    responses((status = 200, body = DrugPricing), (status = 403, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn save_pricing(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Json(req): Json<DrugPricingInput>,
) -> ApiResult<Json<DrugPricing>> {
    Ok(Json(
        uc::save_pricing(&app, &meta, &a.principal, facility_id, &req).await?,
    ))
}
