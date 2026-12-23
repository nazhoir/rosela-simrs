// SPDX-License-Identifier: AGPL-3.0-or-later
use axum::Json;
use rosela_app::dto::Health;

/// Liveness check; does not touch the database.
#[utoipa::path(get, path = "/api/v1/health", operation_id = "getHealth", tag = "system", responses((status = 200, body = Health)))]
pub async fn health() -> Json<Health> {
    Json(Health {
        status: "ok".into(),
        version: rosela_app::VERSION.into(),
    })
}
