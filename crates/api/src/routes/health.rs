// SPDX-License-Identifier: AGPL-3.0-or-later
use axum::routing::get;
use axum::{Json, Router};
use rosela_app::App;
use rosela_app::dto::Health;

pub fn routes() -> Router<App> {
    Router::new().route("/health", get(health))
}

/// Liveness check; does not touch the database.
#[utoipa::path(get, path = "/api/v1/health", operation_id = "getHealth", tag = "system", responses((status = 200, body = Health)))]
pub async fn health() -> Json<Health> {
    Json(Health {
        status: "ok".into(),
        version: rosela_app::VERSION.into(),
    })
}
