// SPDX-License-Identifier: AGPL-3.0-or-later
//! Hospital reports: inpatient census and indicators, morbidity and
//! outpatient visits, and reports that the user puts together.

use crate::error::{ApiResult, ErrorBody};
use crate::extract::{Auth, Meta};
use axum::extract::{Path, Query, State};
use axum::routing::{get, post};
use axum::{Json, Router};
use rosela_app::App;
use rosela_app::dto::{
    BedCount, InpatientReport, List, MorbidityQuery, MorbidityReport, OutpatientReport, PivotQuery,
    PivotReport, ReportDataset, ReportQuery,
};
use rosela_app::usecase::{pivot, report as uc};
use uuid::Uuid;

pub fn routes() -> Router<App> {
    Router::new()
        .route(
            "/facilities/{facility_id}/reports/inpatient",
            get(inpatient),
        )
        .route("/facilities/{facility_id}/reports/beds", get(beds))
        .route(
            "/facilities/{facility_id}/reports/morbidity",
            get(morbidity),
        )
        .route(
            "/facilities/{facility_id}/reports/outpatient",
            get(outpatient),
        )
        .route("/facilities/{facility_id}/reports/datasets", get(datasets))
        .route("/facilities/{facility_id}/reports/pivot", post(count))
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

/// The beds of each ward and care class as they are now
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/reports/beds", operation_id = "bedReport", tag = "reports",
    params(("facility_id" = Uuid, Path)),
    responses((status = 200, body = List<BedCount>), (status = 403, body = ErrorBody)))]
pub async fn beds(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
) -> ApiResult<Json<List<BedCount>>> {
    Ok(Json(List {
        items: uc::beds(&app, &a.principal, facility_id).await?,
    }))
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

/// What the user can count, by what
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/reports/datasets", operation_id = "listReportDatasets", tag = "reports",
    params(("facility_id" = Uuid, Path)),
    responses((status = 200, body = List<ReportDataset>), (status = 403, body = ErrorBody)))]
pub async fn datasets(
    a: Auth,
    Path(facility_id): Path<Uuid>,
) -> ApiResult<Json<List<ReportDataset>>> {
    Ok(Json(List {
        items: pivot::datasets(&a.principal, facility_id)?,
    }))
}

/// Counts records by their properties. A POST because of its filters; it
/// changes nothing.
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/reports/pivot", operation_id = "pivotReport", tag = "reports",
    params(("facility_id" = Uuid, Path)), request_body = PivotQuery,
    responses((status = 200, body = PivotReport), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn count(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Json(q): Json<PivotQuery>,
) -> ApiResult<Json<PivotReport>> {
    Ok(Json(
        pivot::report(&app, &meta, &a.principal, facility_id, &q).await?,
    ))
}
