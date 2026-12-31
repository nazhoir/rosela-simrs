// SPDX-License-Identifier: AGPL-3.0-or-later
//! The environmental laboratory: customers, limits, samples and results.

use crate::error::{ApiResult, ErrorBody};
use crate::extract::{Auth, Meta};
use axum::extract::{Path, Query, State};
use axum::routing::{get, post, put};
use axum::{Json, Router};
use http::StatusCode;
use rosela_app::App;
use rosela_app::dto::{
    EnvAcceptance, EnvCustomer, EnvCustomerInput, EnvParameter, EnvParameterInput, EnvPaymentInput,
    EnvReason, EnvRelease, EnvResults, EnvSample, EnvSampleDetail, EnvSampleInput, EnvSampleKind,
    EnvSampleKindInput, EnvSampleQuery, List,
};
use rosela_app::usecase::envlab as uc;
use uuid::Uuid;

pub fn routes() -> Router<App> {
    Router::new()
        .route(
            "/facilities/{facility_id}/env-lab/customers",
            get(customers).post(add_customer),
        )
        .route(
            "/facilities/{facility_id}/env-lab/customers/{customer_id}",
            put(save_customer),
        )
        .route(
            "/facilities/{facility_id}/env-lab/parameters",
            get(parameters).post(add_parameter),
        )
        .route(
            "/facilities/{facility_id}/env-lab/parameters/{parameter_id}",
            put(save_parameter),
        )
        .route(
            "/facilities/{facility_id}/env-lab/sample-kinds",
            get(sample_kinds).post(add_sample_kind),
        )
        .route(
            "/facilities/{facility_id}/env-lab/sample-kinds/{sample_kind_id}",
            put(save_sample_kind),
        )
        .route(
            "/facilities/{facility_id}/env-lab/samples",
            get(samples).post(add_sample),
        )
        .route(
            "/facilities/{facility_id}/env-lab/samples/{sample_id}",
            get(sample).put(save_sample),
        )
        .route(
            "/facilities/{facility_id}/env-lab/samples/{sample_id}/refuse",
            post(refuse),
        )
        .route(
            "/facilities/{facility_id}/env-lab/samples/{sample_id}/accept",
            post(accept),
        )
        .route(
            "/facilities/{facility_id}/env-lab/samples/{sample_id}/results",
            put(save_results),
        )
        .route(
            "/facilities/{facility_id}/env-lab/samples/{sample_id}/verify",
            post(verify),
        )
        .route(
            "/facilities/{facility_id}/env-lab/samples/{sample_id}/return",
            post(send_back),
        )
        .route(
            "/facilities/{facility_id}/env-lab/samples/{sample_id}/release",
            post(release),
        )
        .route(
            "/facilities/{facility_id}/env-lab/samples/{sample_id}/pay",
            post(pay),
        )
        .route(
            "/facilities/{facility_id}/env-lab/samples/{sample_id}/pay/void",
            post(void_payment),
        )
}

/// Customers of the environmental laboratory
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/env-lab/customers", operation_id = "listEnvCustomers", tag = "environment-lab",
    params(("facility_id" = Uuid, Path)),
    responses((status = 200, body = List<EnvCustomer>), (status = 403, body = ErrorBody)))]
pub async fn customers(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
) -> ApiResult<Json<List<EnvCustomer>>> {
    Ok(Json(List {
        items: uc::customers(&app, &a.principal, facility_id).await?,
    }))
}

/// Adds a customer
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/env-lab/customers", operation_id = "createEnvCustomer", tag = "environment-lab",
    params(("facility_id" = Uuid, Path)), request_body = EnvCustomerInput,
    responses((status = 201, body = EnvCustomer), (status = 403, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn add_customer(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Json(req): Json<EnvCustomerInput>,
) -> ApiResult<(StatusCode, Json<EnvCustomer>)> {
    Ok((
        StatusCode::CREATED,
        Json(uc::add_customer(&app, &meta, &a.principal, facility_id, &req).await?),
    ))
}

/// Changes a customer
#[utoipa::path(put, path = "/api/v1/facilities/{facility_id}/env-lab/customers/{customer_id}", operation_id = "updateEnvCustomer", tag = "environment-lab",
    params(("facility_id" = Uuid, Path), ("customer_id" = Uuid, Path)), request_body = EnvCustomerInput,
    responses((status = 200, body = EnvCustomer), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn save_customer(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, customer_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<EnvCustomerInput>,
) -> ApiResult<Json<EnvCustomer>> {
    Ok(Json(
        uc::save_customer(&app, &meta, &a.principal, facility_id, customer_id, &req).await?,
    ))
}

/// What can be tested, with method and price
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/env-lab/parameters", operation_id = "listEnvParameters", tag = "environment-lab",
    params(("facility_id" = Uuid, Path)),
    responses((status = 200, body = List<EnvParameter>), (status = 403, body = ErrorBody)))]
pub async fn parameters(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
) -> ApiResult<Json<List<EnvParameter>>> {
    Ok(Json(List {
        items: uc::parameters(&app, &a.principal, facility_id).await?,
    }))
}

/// Adds a parameter
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/env-lab/parameters", operation_id = "createEnvParameter", tag = "environment-lab",
    params(("facility_id" = Uuid, Path)), request_body = EnvParameterInput,
    responses((status = 201, body = EnvParameter), (status = 403, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn add_parameter(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Json(req): Json<EnvParameterInput>,
) -> ApiResult<(StatusCode, Json<EnvParameter>)> {
    Ok((
        StatusCode::CREATED,
        Json(uc::add_parameter(&app, &meta, &a.principal, facility_id, &req).await?),
    ))
}

/// Changes a parameter
#[utoipa::path(put, path = "/api/v1/facilities/{facility_id}/env-lab/parameters/{parameter_id}", operation_id = "updateEnvParameter", tag = "environment-lab",
    params(("facility_id" = Uuid, Path), ("parameter_id" = Uuid, Path)), request_body = EnvParameterInput,
    responses((status = 200, body = EnvParameter), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn save_parameter(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, parameter_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<EnvParameterInput>,
) -> ApiResult<Json<EnvParameter>> {
    Ok(Json(
        uc::save_parameter(&app, &meta, &a.principal, facility_id, parameter_id, &req).await?,
    ))
}

/// Kinds of sample with their limits
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/env-lab/sample-kinds", operation_id = "listEnvSampleKinds", tag = "environment-lab",
    params(("facility_id" = Uuid, Path)),
    responses((status = 200, body = List<EnvSampleKind>), (status = 403, body = ErrorBody)))]
pub async fn sample_kinds(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
) -> ApiResult<Json<List<EnvSampleKind>>> {
    Ok(Json(List {
        items: uc::sample_kinds(&app, &a.principal, facility_id).await?,
    }))
}

/// Adds a kind of sample
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/env-lab/sample-kinds", operation_id = "createEnvSampleKind", tag = "environment-lab",
    params(("facility_id" = Uuid, Path)), request_body = EnvSampleKindInput,
    responses((status = 201, body = EnvSampleKind), (status = 403, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn add_sample_kind(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Json(req): Json<EnvSampleKindInput>,
) -> ApiResult<(StatusCode, Json<EnvSampleKind>)> {
    Ok((
        StatusCode::CREATED,
        Json(uc::add_sample_kind(&app, &meta, &a.principal, facility_id, &req).await?),
    ))
}

/// Changes a kind of sample and its limits
#[utoipa::path(put, path = "/api/v1/facilities/{facility_id}/env-lab/sample-kinds/{sample_kind_id}", operation_id = "updateEnvSampleKind", tag = "environment-lab",
    params(("facility_id" = Uuid, Path), ("sample_kind_id" = Uuid, Path)), request_body = EnvSampleKindInput,
    responses((status = 200, body = EnvSampleKind), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn save_sample_kind(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, sample_kind_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<EnvSampleKindInput>,
) -> ApiResult<Json<EnvSampleKind>> {
    Ok(Json(
        uc::save_sample_kind(&app, &meta, &a.principal, facility_id, sample_kind_id, &req).await?,
    ))
}

/// Samples that came in during a period
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/env-lab/samples", operation_id = "listEnvSamples", tag = "environment-lab",
    params(("facility_id" = Uuid, Path), EnvSampleQuery),
    responses((status = 200, body = List<EnvSample>), (status = 403, body = ErrorBody)))]
pub async fn samples(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Query(q): Query<EnvSampleQuery>,
) -> ApiResult<Json<List<EnvSample>>> {
    Ok(Json(List {
        items: uc::samples(&app, &a.principal, facility_id, &q).await?,
    }))
}

/// Takes a sample in
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/env-lab/samples", operation_id = "createEnvSample", tag = "environment-lab",
    params(("facility_id" = Uuid, Path)), request_body = EnvSampleInput,
    responses((status = 201, body = EnvSampleDetail), (status = 403, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn add_sample(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Json(req): Json<EnvSampleInput>,
) -> ApiResult<(StatusCode, Json<EnvSampleDetail>)> {
    Ok((
        StatusCode::CREATED,
        Json(uc::add_sample(&app, &meta, &a.principal, facility_id, &req).await?),
    ))
}

/// A sample with its tests
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/env-lab/samples/{sample_id}", operation_id = "getEnvSample", tag = "environment-lab",
    params(("facility_id" = Uuid, Path), ("sample_id" = Uuid, Path)),
    responses((status = 200, body = EnvSampleDetail), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody)))]
pub async fn sample(
    State(app): State<App>,
    a: Auth,
    Path((facility_id, sample_id)): Path<(Uuid, Uuid)>,
) -> ApiResult<Json<EnvSampleDetail>> {
    Ok(Json(
        uc::sample(&app, &a.principal, facility_id, sample_id).await?,
    ))
}

/// Changes a sample nobody decided on yet
#[utoipa::path(put, path = "/api/v1/facilities/{facility_id}/env-lab/samples/{sample_id}", operation_id = "updateEnvSample", tag = "environment-lab",
    params(("facility_id" = Uuid, Path), ("sample_id" = Uuid, Path)), request_body = EnvSampleInput,
    responses((status = 200, body = EnvSampleDetail), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn save_sample(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, sample_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<EnvSampleInput>,
) -> ApiResult<Json<EnvSampleDetail>> {
    Ok(Json(
        uc::save_sample(&app, &meta, &a.principal, facility_id, sample_id, &req).await?,
    ))
}

/// Refuses a sample
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/env-lab/samples/{sample_id}/refuse", operation_id = "refuseEnvSample", tag = "environment-lab",
    params(("facility_id" = Uuid, Path), ("sample_id" = Uuid, Path)), request_body = EnvReason,
    responses((status = 200, body = EnvSampleDetail), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn refuse(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, sample_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<EnvReason>,
) -> ApiResult<Json<EnvSampleDetail>> {
    Ok(Json(
        uc::refuse(&app, &meta, &a.principal, facility_id, sample_id, &req).await?,
    ))
}

/// Accepts a sample for tests
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/env-lab/samples/{sample_id}/accept", operation_id = "acceptEnvSample", tag = "environment-lab",
    params(("facility_id" = Uuid, Path), ("sample_id" = Uuid, Path)), request_body = EnvAcceptance,
    responses((status = 200, body = EnvSampleDetail), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn accept(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, sample_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<EnvAcceptance>,
) -> ApiResult<Json<EnvSampleDetail>> {
    Ok(Json(
        uc::accept(&app, &meta, &a.principal, facility_id, sample_id, &req).await?,
    ))
}

/// Enters results
#[utoipa::path(put, path = "/api/v1/facilities/{facility_id}/env-lab/samples/{sample_id}/results", operation_id = "saveEnvResults", tag = "environment-lab",
    params(("facility_id" = Uuid, Path), ("sample_id" = Uuid, Path)), request_body = EnvResults,
    responses((status = 200, body = EnvSampleDetail), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn save_results(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, sample_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<EnvResults>,
) -> ApiResult<Json<EnvSampleDetail>> {
    Ok(Json(
        uc::save_results(&app, &meta, &a.principal, facility_id, sample_id, &req).await?,
    ))
}

/// Verifies the results of someone else
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/env-lab/samples/{sample_id}/verify", operation_id = "verifyEnvSample", tag = "environment-lab",
    params(("facility_id" = Uuid, Path), ("sample_id" = Uuid, Path)),
    responses((status = 200, body = EnvSampleDetail), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn verify(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, sample_id)): Path<(Uuid, Uuid)>,
) -> ApiResult<Json<EnvSampleDetail>> {
    Ok(Json(
        uc::verify(&app, &meta, &a.principal, facility_id, sample_id).await?,
    ))
}

/// Sends the results back to the analyst
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/env-lab/samples/{sample_id}/return", operation_id = "returnEnvSample", tag = "environment-lab",
    params(("facility_id" = Uuid, Path), ("sample_id" = Uuid, Path)), request_body = EnvReason,
    responses((status = 200, body = EnvSampleDetail), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn send_back(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, sample_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<EnvReason>,
) -> ApiResult<Json<EnvSampleDetail>> {
    Ok(Json(
        uc::send_back(&app, &meta, &a.principal, facility_id, sample_id, &req).await?,
    ))
}

/// Releases verified results
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/env-lab/samples/{sample_id}/release", operation_id = "releaseEnvSample", tag = "environment-lab",
    params(("facility_id" = Uuid, Path), ("sample_id" = Uuid, Path)), request_body = EnvRelease,
    responses((status = 200, body = EnvSampleDetail), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn release(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, sample_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<EnvRelease>,
) -> ApiResult<Json<EnvSampleDetail>> {
    Ok(Json(
        uc::release(&app, &meta, &a.principal, facility_id, sample_id, &req).await?,
    ))
}

/// Records the payment for a sample
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/env-lab/samples/{sample_id}/pay", operation_id = "payEnvSample", tag = "environment-lab",
    params(("facility_id" = Uuid, Path), ("sample_id" = Uuid, Path)), request_body = EnvPaymentInput,
    responses((status = 200, body = EnvSampleDetail), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn pay(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, sample_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<EnvPaymentInput>,
) -> ApiResult<Json<EnvSampleDetail>> {
    Ok(Json(
        uc::pay(&app, &meta, &a.principal, facility_id, sample_id, &req).await?,
    ))
}

/// Voids the payment for a sample
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/env-lab/samples/{sample_id}/pay/void", operation_id = "voidEnvPayment", tag = "environment-lab",
    params(("facility_id" = Uuid, Path), ("sample_id" = Uuid, Path)), request_body = EnvReason,
    responses((status = 200, body = EnvSampleDetail), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn void_payment(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, sample_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<EnvReason>,
) -> ApiResult<Json<EnvSampleDetail>> {
    Ok(Json(
        uc::void_payment(&app, &meta, &a.principal, facility_id, sample_id, &req).await?,
    ))
}
