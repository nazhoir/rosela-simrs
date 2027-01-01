// SPDX-License-Identifier: AGPL-3.0-or-later
//! The medical record that goes to BPJS with a claim.

use crate::error::{ApiResult, ErrorBody};
use crate::extract::{Auth, Meta};
use axum::extract::{Path, Query, State};
use axum::routing::{get, post};
use axum::{Json, Router};
use http::StatusCode;
use rosela_app::App;
use rosela_app::dto::{
    BpjsRecord, BpjsRecordPreview, List, PeriodQuery, SnomedQuery, SnomedTerm, SnomedTermInput,
};
use rosela_app::usecase::bpjs_record;
use uuid::Uuid;

pub fn routes() -> Router<App> {
    Router::new()
        .route("/facilities/{facility_id}/bpjs/records", get(list))
        .route(
            "/facilities/{facility_id}/bpjs/records/{sep_id}",
            get(preview),
        )
        .route(
            "/facilities/{facility_id}/bpjs/records/{sep_id}/send",
            post(send),
        )
        .route(
            "/facilities/{facility_id}/bpjs/snomed-terms",
            get(snomed_terms).put(set_snomed_term),
        )
}

/// Visits with a guarantee letter and what became of their record
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/bpjs/records", operation_id = "listBpjsRecords", tag = "bpjs",
    params(("facility_id" = Uuid, Path), PeriodQuery),
    responses((status = 200, body = List<BpjsRecord>), (status = 403, body = ErrorBody)))]
pub async fn list(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Query(q): Query<PeriodQuery>,
) -> ApiResult<Json<List<BpjsRecord>>> {
    Ok(Json(List {
        items: bpjs_record::list(&app, &a.principal, facility_id, &q).await?,
    }))
}

/// What would be sent for a visit
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/bpjs/records/{sep_id}", operation_id = "previewBpjsRecord", tag = "bpjs",
    params(("facility_id" = Uuid, Path), ("sep_id" = Uuid, Path)),
    responses((status = 200, body = BpjsRecordPreview), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody)))]
pub async fn preview(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, sep_id)): Path<(Uuid, Uuid)>,
) -> ApiResult<Json<BpjsRecordPreview>> {
    Ok(Json(
        bpjs_record::preview(&app, &meta, &a.principal, facility_id, sep_id).await?,
    ))
}

/// Sends the record of a finished visit
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/bpjs/records/{sep_id}/send", operation_id = "sendBpjsRecord", tag = "bpjs",
    params(("facility_id" = Uuid, Path), ("sep_id" = Uuid, Path)),
    responses((status = 200, body = BpjsRecord), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn send(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, sep_id)): Path<(Uuid, Uuid)>,
) -> ApiResult<Json<BpjsRecord>> {
    Ok(Json(
        bpjs_record::send(&app, &meta, &a.principal, facility_id, sep_id).await?,
    ))
}

/// Codes in use here and their SNOMED CT terms
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/bpjs/snomed-terms", operation_id = "listSnomedTerms", tag = "bpjs",
    params(("facility_id" = Uuid, Path), SnomedQuery),
    responses((status = 200, body = List<SnomedTerm>), (status = 403, body = ErrorBody)))]
pub async fn snomed_terms(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Query(q): Query<SnomedQuery>,
) -> ApiResult<Json<List<SnomedTerm>>> {
    Ok(Json(List {
        items: bpjs_record::snomed_terms(&app, &a.principal, facility_id, &q).await?,
    }))
}

/// Gives a code its term, or takes it away
#[utoipa::path(put, path = "/api/v1/facilities/{facility_id}/bpjs/snomed-terms", operation_id = "setSnomedTerm", tag = "bpjs",
    params(("facility_id" = Uuid, Path)), request_body = SnomedTermInput,
    responses((status = 204, description = "Done"), (status = 403, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn set_snomed_term(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Json(input): Json<SnomedTermInput>,
) -> ApiResult<StatusCode> {
    bpjs_record::set_snomed_term(&app, &meta, &a.principal, facility_id, &input).await?;
    Ok(StatusCode::NO_CONTENT)
}
