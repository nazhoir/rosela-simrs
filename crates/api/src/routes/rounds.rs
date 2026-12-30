// SPDX-License-Identifier: AGPL-3.0-or-later
//! The round list of the mobile app.

use crate::error::{ApiResult, ErrorBody};
use crate::extract::Auth;
use axum::extract::{Path, Query, State};
use axum::routing::get;
use axum::{Json, Router};
use rosela_app::App;
use rosela_app::dto::{Rounds, RoundsQuery};
use rosela_app::usecase::rounds as uc;
use uuid::Uuid;

pub fn routes() -> Router<App> {
    Router::new().route("/facilities/{facility_id}/rounds", get(list))
}

/// The signed-in practitioner's open visits, or every open visit of a unit
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/rounds", operation_id = "listRounds", tag = "clinical",
    params(("facility_id" = Uuid, Path), RoundsQuery),
    responses((status = 200, body = Rounds), (status = 403, body = ErrorBody)))]
pub async fn list(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Query(q): Query<RoundsQuery>,
) -> ApiResult<Json<Rounds>> {
    Ok(Json(uc::list(&app, &a.principal, facility_id, &q).await?))
}
