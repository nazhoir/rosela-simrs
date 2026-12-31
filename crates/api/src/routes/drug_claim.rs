// SPDX-License-Identifier: AGPL-3.0-or-later
//! Claims of medicines at Apotek Online.

use crate::error::{ApiResult, ErrorBody};
use crate::extract::{Auth, Meta};
use axum::extract::{Path, Query, State};
use axum::routing::{get, post};
use axum::{Json, Router};
use rosela_app::App;
use rosela_app::dto::{
    DrugClaimEntry, DrugClaimInput, List, PeriodQuery, PrescriptionClaim, SepDeleteInput,
};
use rosela_app::usecase::drug_claim;
use uuid::Uuid;

pub fn routes() -> Router<App> {
    Router::new()
        .route(
            "/facilities/{facility_id}/pharmacy/prescriptions/{prescription_id}/bpjs-claim",
            get(of_prescription).post(send),
        )
        .route(
            "/facilities/{facility_id}/pharmacy/prescriptions/{prescription_id}/bpjs-claim/delete",
            post(delete),
        )
        .route("/facilities/{facility_id}/bpjs/drug-claims", get(list))
}

/// The prescription at Apotek Online
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/pharmacy/prescriptions/{prescription_id}/bpjs-claim", operation_id = "getDrugClaim", tag = "bpjs",
    params(("facility_id" = Uuid, Path), ("prescription_id" = Uuid, Path)),
    responses((status = 200, body = PrescriptionClaim), (status = 403, body = ErrorBody), (status = 409, body = ErrorBody)))]
pub async fn of_prescription(
    State(app): State<App>,
    a: Auth,
    Path((facility_id, prescription_id)): Path<(Uuid, Uuid)>,
) -> ApiResult<Json<PrescriptionClaim>> {
    Ok(Json(
        drug_claim::of_prescription(&app, &a.principal, facility_id, prescription_id).await?,
    ))
}

/// Claims the medicines handed over, or sends again what is missing
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/pharmacy/prescriptions/{prescription_id}/bpjs-claim", operation_id = "sendDrugClaim", tag = "bpjs",
    params(("facility_id" = Uuid, Path), ("prescription_id" = Uuid, Path)), request_body = DrugClaimInput,
    responses((status = 200, body = PrescriptionClaim), (status = 422, body = ErrorBody), (status = 403, body = ErrorBody), (status = 409, body = ErrorBody)))]
pub async fn send(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, prescription_id)): Path<(Uuid, Uuid)>,
    Json(input): Json<DrugClaimInput>,
) -> ApiResult<Json<PrescriptionClaim>> {
    Ok(Json(
        drug_claim::send(
            &app,
            &meta,
            &a.principal,
            facility_id,
            prescription_id,
            &input,
        )
        .await?,
    ))
}

/// Deletes the claim at Apotek Online and here
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/pharmacy/prescriptions/{prescription_id}/bpjs-claim/delete", operation_id = "deleteDrugClaim", tag = "bpjs",
    params(("facility_id" = Uuid, Path), ("prescription_id" = Uuid, Path)), request_body = SepDeleteInput,
    responses((status = 200, body = PrescriptionClaim), (status = 422, body = ErrorBody), (status = 403, body = ErrorBody), (status = 409, body = ErrorBody)))]
pub async fn delete(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, prescription_id)): Path<(Uuid, Uuid)>,
    Json(input): Json<SepDeleteInput>,
) -> ApiResult<Json<PrescriptionClaim>> {
    Ok(Json(
        drug_claim::delete(
            &app,
            &meta,
            &a.principal,
            facility_id,
            prescription_id,
            &input,
        )
        .await?,
    ))
}

/// Claims by the day of the handover, with when the medicines run out
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/bpjs/drug-claims", operation_id = "listDrugClaims", tag = "bpjs",
    params(("facility_id" = Uuid, Path), PeriodQuery),
    responses((status = 200, body = List<DrugClaimEntry>), (status = 403, body = ErrorBody), (status = 409, body = ErrorBody)))]
pub async fn list(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Query(q): Query<PeriodQuery>,
) -> ApiResult<Json<List<DrugClaimEntry>>> {
    Ok(Json(List {
        items: drug_claim::list(&app, &a.principal, facility_id, &q).await?,
    }))
}
