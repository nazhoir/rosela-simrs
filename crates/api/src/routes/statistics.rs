// SPDX-License-Identifier: AGPL-3.0-or-later
//! Basic statistics of a facility.

use crate::error::{ApiResult, ErrorBody};
use crate::extract::Auth;
use axum::extract::{Path, Query, State};
use axum::{Json, Router};
use rosela_app::App;
use rosela_app::dto::{Statistics, StatisticsQuery};
use rosela_app::usecase::statistics as uc;
use uuid::Uuid;

pub fn routes() -> Router<App> {
    use axum::routing::get;

    Router::new().route("/facilities/{facility_id}/statistics", get(self::get))
}

/// Visits, patients, diagnoses, the emergency department, orders and receipts over a range of days
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/statistics", operation_id = "getStatistics", tag = "statistics",
    params(("facility_id" = Uuid, Path), StatisticsQuery),
    responses((status = 200, body = Statistics), (status = 403, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn get(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Query(q): Query<StatisticsQuery>,
) -> ApiResult<Json<Statistics>> {
    Ok(Json(uc::get(&app, &a.principal, facility_id, &q).await?))
}
