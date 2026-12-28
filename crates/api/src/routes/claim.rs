// SPDX-License-Identifier: AGPL-3.0-or-later
//! INA-CBG claims and the connection to E-Klaim.

use crate::error::{ApiResult, ErrorBody};
use crate::extract::{Auth, Meta};
use axum::extract::{Path, Query, State};
use axum::{Json, Router};
use rosela_app::App;
use rosela_app::dto::{
    Claim, ClaimOverview, ClaimPrepareInput, ClaimQuery, EklaimSettings, EklaimSettingsInput,
};
use rosela_app::usecase::claim as uc;
use uuid::Uuid;

pub fn routes() -> Router<App> {
    use axum::routing::{get, post};

    Router::new()
        .route(
            "/facilities/{facility_id}/claims",
            get(overview).post(prepare),
        )
        .route(
            "/facilities/{facility_id}/claims/eklaim",
            get(settings).put(save_settings),
        )
        .route(
            "/facilities/{facility_id}/claims/{claim_id}",
            get(self::get),
        )
        .route(
            "/facilities/{facility_id}/claims/{claim_id}/group",
            post(group),
        )
        .route(
            "/facilities/{facility_id}/claims/{claim_id}/final",
            post(finalise),
        )
        .route(
            "/facilities/{facility_id}/claims/{claim_id}/reopen",
            post(reopen),
        )
        .route(
            "/facilities/{facility_id}/claims/{claim_id}/send",
            post(send),
        )
}

#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/claims/eklaim", operation_id = "getEklaimSettings", tag = "claims",
    params(("facility_id" = Uuid, Path)),
    responses((status = 200, body = EklaimSettings), (status = 403, body = ErrorBody)))]
pub async fn settings(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
) -> ApiResult<Json<EklaimSettings>> {
    Ok(Json(uc::settings(&app, &a.principal, facility_id).await?))
}

#[utoipa::path(put, path = "/api/v1/facilities/{facility_id}/claims/eklaim", operation_id = "saveEklaimSettings", tag = "claims",
    params(("facility_id" = Uuid, Path)), request_body = EklaimSettingsInput,
    responses((status = 200, body = EklaimSettings), (status = 403, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn save_settings(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Json(req): Json<EklaimSettingsInput>,
) -> ApiResult<Json<EklaimSettings>> {
    Ok(Json(
        uc::save_settings(&app, &meta, &a.principal, facility_id, &req).await?,
    ))
}

/// Claims of a period, their totals and the visits ready to be claimed
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/claims", operation_id = "claimOverview", tag = "claims",
    params(("facility_id" = Uuid, Path), ClaimQuery),
    responses((status = 200, body = ClaimOverview), (status = 403, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn overview(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Query(q): Query<ClaimQuery>,
) -> ApiResult<Json<ClaimOverview>> {
    Ok(Json(
        uc::overview(&app, &a.principal, facility_id, &q).await?,
    ))
}

/// Prepares the claim of a visit from its record, or prepares it again
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/claims", operation_id = "prepareClaim", tag = "claims",
    params(("facility_id" = Uuid, Path)), request_body = ClaimPrepareInput,
    responses((status = 200, body = Claim), (status = 403, body = ErrorBody), (status = 409, body = ErrorBody)))]
pub async fn prepare(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Json(req): Json<ClaimPrepareInput>,
) -> ApiResult<Json<Claim>> {
    Ok(Json(
        uc::prepare(&app, &meta, &a.principal, facility_id, &req).await?,
    ))
}

#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/claims/{claim_id}", operation_id = "getClaim", tag = "claims",
    params(("facility_id" = Uuid, Path), ("claim_id" = Uuid, Path)),
    responses((status = 200, body = Claim), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody)))]
pub async fn get(
    State(app): State<App>,
    a: Auth,
    Path((facility_id, id)): Path<(Uuid, Uuid)>,
) -> ApiResult<Json<Claim>> {
    Ok(Json(uc::get(&app, &a.principal, facility_id, id).await?))
}

/// Sends the claim's data to E-Klaim and runs the INA-CBG grouper
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/claims/{claim_id}/group", operation_id = "groupClaim", tag = "claims",
    params(("facility_id" = Uuid, Path), ("claim_id" = Uuid, Path)),
    responses((status = 200, body = Claim), (status = 403, body = ErrorBody), (status = 409, body = ErrorBody)))]
pub async fn group(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, id)): Path<(Uuid, Uuid)>,
) -> ApiResult<Json<Claim>> {
    Ok(Json(
        uc::group(&app, &meta, &a.principal, facility_id, id).await?,
    ))
}

/// Confirms a grouped claim in E-Klaim
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/claims/{claim_id}/final", operation_id = "finaliseClaim", tag = "claims",
    params(("facility_id" = Uuid, Path), ("claim_id" = Uuid, Path)),
    responses((status = 200, body = Claim), (status = 403, body = ErrorBody), (status = 409, body = ErrorBody)))]
pub async fn finalise(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, id)): Path<(Uuid, Uuid)>,
) -> ApiResult<Json<Claim>> {
    Ok(Json(
        uc::finalise(&app, &meta, &a.principal, facility_id, id).await?,
    ))
}

/// Opens a final claim for changes again
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/claims/{claim_id}/reopen", operation_id = "reopenClaim", tag = "claims",
    params(("facility_id" = Uuid, Path), ("claim_id" = Uuid, Path)),
    responses((status = 200, body = Claim), (status = 403, body = ErrorBody), (status = 409, body = ErrorBody)))]
pub async fn reopen(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, id)): Path<(Uuid, Uuid)>,
) -> ApiResult<Json<Claim>> {
    Ok(Json(
        uc::reopen(&app, &meta, &a.principal, facility_id, id).await?,
    ))
}

/// Sends a final claim to BPJS Kesehatan through E-Klaim
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/claims/{claim_id}/send", operation_id = "sendClaim", tag = "claims",
    params(("facility_id" = Uuid, Path), ("claim_id" = Uuid, Path)),
    responses((status = 200, body = Claim), (status = 403, body = ErrorBody), (status = 409, body = ErrorBody)))]
pub async fn send(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, id)): Path<(Uuid, Uuid)>,
) -> ApiResult<Json<Claim>> {
    Ok(Json(
        uc::send(&app, &meta, &a.principal, facility_id, id).await?,
    ))
}
