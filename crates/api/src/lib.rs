// SPDX-License-Identifier: AGPL-3.0-or-later
//! HTTP layer of Rosela-SIMRS: routing, extractors, middleware and the
//! mapping of use-case errors to JSON. No business rules and no SQL here.

pub mod error;
pub mod extract;
pub mod idempotency;
pub mod openapi;
pub mod routes;
mod stream;

use axum::Router;
use http::{HeaderName, HeaderValue, Method, header};
use rosela_app::App;
use std::time::Duration;
use tower::ServiceBuilder;
use tower_http::cors::{AllowOrigin, CorsLayer};
use tower_http::request_id::{MakeRequestUuid, PropagateRequestIdLayer, SetRequestIdLayer};
use tower_http::set_header::SetResponseHeaderLayer;
use tower_http::timeout::TimeoutLayer;
use tower_http::trace::TraceLayer;

pub const REQUEST_ID: HeaderName = HeaderName::from_static("x-request-id");
pub const CSRF_HEADER: HeaderName = HeaderName::from_static("x-csrf-token");
pub const CLIENT_HEADER: HeaderName = HeaderName::from_static("x-rosela-client");
pub const DEVICE_HEADER: HeaderName = HeaderName::from_static("x-rosela-device");

/// Builds the full API router with middleware.
pub fn router(app: App) -> Router {
    let cors = cors(&app.config.server.allowed_origins);
    let middleware = ServiceBuilder::new()
        .layer(SetRequestIdLayer::new(REQUEST_ID, MakeRequestUuid))
        .layer(TraceLayer::new_for_http())
        .layer(PropagateRequestIdLayer::new(REQUEST_ID))
        .layer(TimeoutLayer::with_status_code(
            http::StatusCode::REQUEST_TIMEOUT,
            Duration::from_secs(30),
        ))
        .layer(SetResponseHeaderLayer::overriding(
            header::CACHE_CONTROL,
            HeaderValue::from_static("no-store"),
        ))
        .layer(SetResponseHeaderLayer::overriding(
            header::X_CONTENT_TYPE_OPTIONS,
            HeaderValue::from_static("nosniff"),
        ))
        .layer(cors);
    Router::new()
        .route(
            "/.well-known/openid-configuration",
            axum::routing::get(routes::sso_provider::discovery),
        )
        .nest("/fhir/r4", routes::fhir_api::fhir_routes())
        .nest("/iclock", routes::clock::machine_routes())
        .nest(
            "/api/v1",
            routes::v1().layer(axum::middleware::from_fn(error::uniform_rejections)),
        )
        .layer(axum::middleware::from_fn_with_state(
            app.clone(),
            idempotency::layer,
        ))
        .layer(axum::extract::DefaultBodyLimit::max(1024 * 1024))
        .layer(middleware)
        .with_state(app)
}

/// Only listed origins may call the API with credentials. Same-origin
/// requests (web behind Caddy) need no CORS at all.
fn cors(origins: &[String]) -> CorsLayer {
    let list: Vec<HeaderValue> = origins
        .iter()
        .filter_map(|o| HeaderValue::from_str(o).ok())
        .collect();
    CorsLayer::new()
        .allow_origin(AllowOrigin::list(list))
        .allow_credentials(true)
        .allow_methods([
            Method::GET,
            Method::POST,
            Method::PUT,
            Method::PATCH,
            Method::DELETE,
        ])
        .allow_headers([
            header::CONTENT_TYPE,
            header::AUTHORIZATION,
            CSRF_HEADER,
            CLIENT_HEADER,
            DEVICE_HEADER,
            idempotency::KEY_HEADER,
        ])
        .expose_headers([idempotency::REPLAYED_HEADER, header::RETRY_AFTER])
        .max_age(Duration::from_secs(600))
}
