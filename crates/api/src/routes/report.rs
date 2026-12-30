// SPDX-License-Identifier: AGPL-3.0-or-later
//! Hospital reports: inpatient census and indicators, morbidity and
//! outpatient visits.

use crate::error::{ApiResult, ErrorBody};
use crate::extract::Auth;
use axum::extract::{Path, Query, State};
use axum::routing::get;
use axum::{Json, Router};
use rosela_app::App;
use rosela_app::dto::{
    InpatientReport, MorbidityQuery, MorbidityReport, OutpatientReport, ReportQuery,
};
use rosela_app::usecase::report as uc;
use uuid::Uuid;

pub fn routes() -> Router<App> {
    Router::new()
        .route(
            "/facilities/{facility_id}/reports/inpatient",
            get(inpatient),
        )
        .route(
            "/facilities/{facility_id}/reports/morbidity",
            get(morbidity),
        )
        .route(
            "/facilities/{facility_id}/reports/outpatient",
            get(outpatient),
        )
}

/// The inpatient census of each ward with BOR, ALOS, TOI, BTO, GDR and NDR
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/reports/inpatient", operation_id = "inpatientReport", tag = "reports",
    params(("facility_id" = Uuid, Path), ReportQuery),
    responses((status = 200, body = InpatientReport), (status = 403, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn inpatient(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Query(q): Query<ReportQuery>,
) -> ApiResult<Json<InpatientReport>> {
    Ok(Json(
        uc::inpatient(&app, &a.principal, facility_id, &q).await?,
    ))
}

/// Cases by ICD-10 code, age group and sex
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/reports/morbidity", operation_id = "morbidityReport", tag = "reports",
    params(("facility_id" = Uuid, Path), MorbidityQuery),
    responses((status = 200, body = MorbidityReport), (status = 403, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn morbidity(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Query(q): Query<MorbidityQuery>,
) -> ApiResult<Json<MorbidityReport>> {
    Ok(Json(
        uc::morbidity(&app, &a.principal, facility_id, &q).await?,
    ))
}

/// Outpatient and emergency visits per unit by new and returning patients
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/reports/outpatient", operation_id = "outpatientReport", tag = "reports",
    params(("facility_id" = Uuid, Path), ReportQuery),
    responses((status = 200, body = OutpatientReport), (status = 403, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn outpatient(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Query(q): Query<ReportQuery>,
) -> ApiResult<Json<OutpatientReport>> {
    Ok(Json(
        uc::outpatient(&app, &a.principal, facility_id, &q).await?,
    ))
}
