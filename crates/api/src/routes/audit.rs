// SPDX-License-Identifier: AGPL-3.0-or-later
use crate::error::{ApiResult, ErrorBody};
use crate::extract::Auth;
use axum::extract::{Path, Query, State};
use axum::routing::get;
use axum::{Json, Router};
use rosela_app::App;
use rosela_app::dto::{AuditEvent, List};
use rosela_app::usecase::audit_log;
use serde::Deserialize;
use utoipa::IntoParams;
use uuid::Uuid;

pub fn routes() -> Router<App> {
    Router::new().route("/facilities/{facility_id}/audit-events", get(list))
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct AuditQuery {
    /// Return events older than this sequence number (cursor).
    pub before: Option<i64>,
    pub limit: Option<i64>,
}

/// Audit events of one facility, newest first.
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/audit-events", operation_id = "listAuditEvents", tag = "audit",
    params(("facility_id" = Uuid, Path), AuditQuery),
    responses((status = 200, body = List<AuditEvent>), (status = 403, body = ErrorBody)))]
pub async fn list(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Query(q): Query<AuditQuery>,
) -> ApiResult<Json<List<AuditEvent>>> {
    Ok(Json(List {
        items: audit_log::list(&app, &a.principal, facility_id, q.before, q.limit).await?,
    }))
}
