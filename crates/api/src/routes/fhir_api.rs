// SPDX-License-Identifier: AGPL-3.0-or-later
//! The read-only FHIR R4 API for outside parties, under `/fhir/r4`, and its
//! administration under `/api/v1`.

use super::sso_provider::basic;
use crate::error::{ApiResult, ErrorBody};
use crate::extract::{Auth, Meta};
use axum::extract::{Path, Query, State};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Form, Json, Router};
use http::{HeaderMap, HeaderValue, StatusCode, header};
use rosela_app::App;
use rosela_app::dto::{
    FhirClient, FhirClientInput, FhirClientSecret, FhirClientUpdate, FhirTokenRequest,
    FhirTokenResponse, List,
};
use rosela_app::usecase::fhir_api::{self as uc, FhirFailure, Params};
use serde_json::{Value, json};
use uuid::Uuid;

const FHIR_JSON: &str = "application/fhir+json; charset=utf-8";

/// The routes under `/fhir/r4`.
pub fn routes() -> Router<App> {
    Router::new()
        .route("/metadata", get(metadata))
        .route("/auth/token", post(token))
        .route("/{kind}", get(search))
        .route("/{kind}/{id}", get(read))
}

fn fhir(status: StatusCode, body: &Value) -> Response {
    let mut res = (status, body.to_string()).into_response();
    res.headers_mut()
        .insert(header::CONTENT_TYPE, HeaderValue::from_static(FHIR_JSON));
    res
}

fn failure(f: &FhirFailure) -> Response {
    let status = StatusCode::from_u16(f.status).unwrap_or(StatusCode::BAD_REQUEST);
    let mut res = fhir(status, &f.outcome());
    if status == StatusCode::UNAUTHORIZED {
        res.headers_mut().insert(
            header::WWW_AUTHENTICATE,
            HeaderValue::from_static("Bearer error=\"invalid_token\""),
        );
    }
    if let Some(s) = f.retry_after
        && let Ok(v) = HeaderValue::from_str(&s.to_string())
    {
        res.headers_mut().insert(header::RETRY_AFTER, v);
    }
    res
}

fn answer(result: Result<Value, FhirFailure>) -> Response {
    match result {
        Ok(v) => fhir(StatusCode::OK, &v),
        Err(f) => failure(&f),
    }
}

fn bearer(headers: &HeaderMap) -> Option<&str> {
    headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
        .map(str::trim)
}

async fn metadata(State(app): State<App>) -> Response {
    answer(uc::capability(&app))
}

/// Exchanges a FHIR client's id and secret for an access token
/// (client credentials)
#[utoipa::path(post, path = "/fhir/r4/auth/token", operation_id = "fhirToken", tag = "fhir",
    request_body(content = FhirTokenRequest, content_type = "application/x-www-form-urlencoded"),
    responses((status = 200, body = FhirTokenResponse), (status = 400), (status = 401)))]
pub async fn token(
    State(app): State<App>,
    Meta(meta): Meta,
    headers: HeaderMap,
    Form(req): Form<FhirTokenRequest>,
) -> Response {
    match uc::token(&app, &meta, basic(&headers), &req).await {
        Ok(t) => Json(t).into_response(),
        Err(f) => {
            let status = StatusCode::from_u16(f.status).unwrap_or(StatusCode::BAD_REQUEST);
            let mut res = (status, Json(json!({ "error": f.error }))).into_response();
            if status == StatusCode::UNAUTHORIZED {
                res.headers_mut().insert(
                    header::WWW_AUTHENTICATE,
                    HeaderValue::from_static("Basic realm=\"rosela-fhir\""),
                );
            }
            res
        }
    }
}

async fn search(
    State(app): State<App>,
    Meta(meta): Meta,
    headers: HeaderMap,
    Path(kind): Path<String>,
    Query(params): Query<Params>,
) -> Response {
    let client = match uc::authenticate(&app, bearer(&headers)).await {
        Ok(c) => c,
        Err(f) => return failure(&f),
    };
    answer(uc::search(&app, &meta, &client, &kind, &params).await)
}

async fn read(
    State(app): State<App>,
    Meta(meta): Meta,
    headers: HeaderMap,
    Path((kind, id)): Path<(String, String)>,
) -> Response {
    let client = match uc::authenticate(&app, bearer(&headers)).await {
        Ok(c) => c,
        Err(f) => return failure(&f),
    };
    answer(uc::read(&app, &meta, &client, &kind, &id).await)
}

#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/fhir/clients", operation_id = "listFhirClients", tag = "fhir",
    params(("facility_id" = Uuid, Path)),
    responses((status = 200, body = List<FhirClient>), (status = 403, body = ErrorBody)))]
pub async fn clients(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
) -> ApiResult<Json<List<FhirClient>>> {
    Ok(Json(List {
        items: uc::clients(&app, &a.principal, facility_id).await?,
    }))
}

/// Registers an outside party; its secret is shown only in this answer
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/fhir/clients", operation_id = "createFhirClient", tag = "fhir",
    params(("facility_id" = Uuid, Path)), request_body = FhirClientInput,
    responses((status = 201, body = FhirClientSecret), (status = 403, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn create_client(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Json(req): Json<FhirClientInput>,
) -> ApiResult<(StatusCode, Json<FhirClientSecret>)> {
    Ok((
        StatusCode::CREATED,
        Json(uc::create_client(&app, &meta, &a.principal, facility_id, &req).await?),
    ))
}

#[utoipa::path(put, path = "/api/v1/facilities/{facility_id}/fhir/clients/{client_id}", operation_id = "updateFhirClient", tag = "fhir",
    params(("facility_id" = Uuid, Path), ("client_id" = Uuid, Path)), request_body = FhirClientUpdate,
    responses((status = 200, body = FhirClient), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody)))]
pub async fn update_client(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, id)): Path<(Uuid, Uuid)>,
    Json(req): Json<FhirClientUpdate>,
) -> ApiResult<Json<FhirClient>> {
    Ok(Json(
        uc::update_client(&app, &meta, &a.principal, facility_id, id, &req).await?,
    ))
}

/// Gives an outside party a new secret; the old one and its tokens end
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/fhir/clients/{client_id}/secret", operation_id = "rotateFhirSecret", tag = "fhir",
    params(("facility_id" = Uuid, Path), ("client_id" = Uuid, Path)),
    responses((status = 200, body = FhirClientSecret), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody)))]
pub async fn rotate_secret(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, id)): Path<(Uuid, Uuid)>,
) -> ApiResult<Json<FhirClientSecret>> {
    Ok(Json(
        uc::rotate_secret(&app, &meta, &a.principal, facility_id, id).await?,
    ))
}
