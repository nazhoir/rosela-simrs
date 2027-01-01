// SPDX-License-Identifier: AGPL-3.0-or-later
//! The blood bank: donors, donations, bags and handing out.

use crate::error::{ApiResult, ErrorBody};
use crate::extract::{Auth, Meta};
use axum::extract::{Path, Query, State};
use axum::routing::{get, post, put};
use axum::{Json, Router};
use http::StatusCode;
use rosela_app::App;
use rosela_app::dto::{
    BloodBag, BloodComponent, BloodComponentInput, BloodIssue, BloodIssueInput, BloodIssueQuery,
    BloodIssueVoid, BloodReason, BloodStockQuery, Donation, DonationInput, DonationQuery,
    DonationTests, Donor, DonorDeferral, DonorInput, DonorQuery, List, PurchasedBags, Separation,
};
use rosela_app::usecase::blood as uc;
use uuid::Uuid;

pub fn routes() -> Router<App> {
    Router::new()
        .route(
            "/facilities/{facility_id}/blood/components",
            get(components).post(add_component),
        )
        .route(
            "/facilities/{facility_id}/blood/components/{component_id}",
            put(save_component),
        )
        .route(
            "/facilities/{facility_id}/blood/donors",
            get(donors).post(add_donor),
        )
        .route(
            "/facilities/{facility_id}/blood/donors/{donor_id}",
            put(save_donor),
        )
        .route(
            "/facilities/{facility_id}/blood/donors/{donor_id}/deferral",
            post(defer_donor),
        )
        .route(
            "/facilities/{facility_id}/blood/donations",
            get(donations).post(add_donation),
        )
        .route(
            "/facilities/{facility_id}/blood/donations/{donation_id}/tests",
            put(save_tests),
        )
        .route(
            "/facilities/{facility_id}/blood/donations/{donation_id}/reject",
            post(reject_donation),
        )
        .route(
            "/facilities/{facility_id}/blood/donations/{donation_id}/bags",
            post(separate),
        )
        .route(
            "/facilities/{facility_id}/blood/bags",
            get(bags).post(receive_bags),
        )
        .route(
            "/facilities/{facility_id}/blood/bags/{bag_id}/discard",
            post(discard_bag),
        )
        .route(
            "/facilities/{facility_id}/blood/issues",
            get(issues).post(issue),
        )
        .route(
            "/facilities/{facility_id}/blood/issues/{issue_id}/void",
            post(void_issue),
        )
}

/// Blood components, with how long they keep and what they cost
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/blood/components", operation_id = "listBloodComponents", tag = "blood",
    params(("facility_id" = Uuid, Path)),
    responses((status = 200, body = List<BloodComponent>), (status = 403, body = ErrorBody)))]
pub async fn components(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
) -> ApiResult<Json<List<BloodComponent>>> {
    Ok(Json(List {
        items: uc::components(&app, &a.principal, facility_id).await?,
    }))
}

/// Adds a component
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/blood/components", operation_id = "createBloodComponent", tag = "blood",
    params(("facility_id" = Uuid, Path)), request_body = BloodComponentInput,
    responses((status = 201, body = BloodComponent), (status = 403, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn add_component(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Json(req): Json<BloodComponentInput>,
) -> ApiResult<(StatusCode, Json<BloodComponent>)> {
    Ok((
        StatusCode::CREATED,
        Json(uc::add_component(&app, &meta, &a.principal, facility_id, &req).await?),
    ))
}

/// Changes a component
#[utoipa::path(put, path = "/api/v1/facilities/{facility_id}/blood/components/{component_id}", operation_id = "updateBloodComponent", tag = "blood",
    params(("facility_id" = Uuid, Path), ("component_id" = Uuid, Path)), request_body = BloodComponentInput,
    responses((status = 200, body = BloodComponent), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn save_component(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, component_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<BloodComponentInput>,
) -> ApiResult<Json<BloodComponent>> {
    Ok(Json(
        uc::save_component(&app, &meta, &a.principal, facility_id, component_id, &req).await?,
    ))
}

/// Donors by name, number, NIK or phone
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/blood/donors", operation_id = "listDonors", tag = "blood",
    params(("facility_id" = Uuid, Path), DonorQuery),
    responses((status = 200, body = List<Donor>), (status = 403, body = ErrorBody)))]
pub async fn donors(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Query(q): Query<DonorQuery>,
) -> ApiResult<Json<List<Donor>>> {
    Ok(Json(List {
        items: uc::donors(&app, &a.principal, facility_id, &q).await?,
    }))
}

/// Adds a donor
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/blood/donors", operation_id = "createDonor", tag = "blood",
    params(("facility_id" = Uuid, Path)), request_body = DonorInput,
    responses((status = 201, body = Donor), (status = 403, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn add_donor(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Json(req): Json<DonorInput>,
) -> ApiResult<(StatusCode, Json<Donor>)> {
    Ok((
        StatusCode::CREATED,
        Json(uc::add_donor(&app, &meta, &a.principal, facility_id, &req).await?),
    ))
}

/// Changes a donor
#[utoipa::path(put, path = "/api/v1/facilities/{facility_id}/blood/donors/{donor_id}", operation_id = "updateDonor", tag = "blood",
    params(("facility_id" = Uuid, Path), ("donor_id" = Uuid, Path)), request_body = DonorInput,
    responses((status = 200, body = Donor), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn save_donor(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, donor_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<DonorInput>,
) -> ApiResult<Json<Donor>> {
    Ok(Json(
        uc::save_donor(&app, &meta, &a.principal, facility_id, donor_id, &req).await?,
    ))
}

/// Bars a donor from giving blood, or lifts that
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/blood/donors/{donor_id}/deferral", operation_id = "deferDonor", tag = "blood",
    params(("facility_id" = Uuid, Path), ("donor_id" = Uuid, Path)), request_body = DonorDeferral,
    responses((status = 200, body = Donor), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn defer_donor(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, donor_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<DonorDeferral>,
) -> ApiResult<Json<Donor>> {
    Ok(Json(
        uc::defer_donor(&app, &meta, &a.principal, facility_id, donor_id, &req).await?,
    ))
}

/// Donations of a period or of one donor
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/blood/donations", operation_id = "listDonations", tag = "blood",
    params(("facility_id" = Uuid, Path), DonationQuery),
    responses((status = 200, body = List<Donation>), (status = 403, body = ErrorBody)))]
pub async fn donations(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Query(q): Query<DonationQuery>,
) -> ApiResult<Json<List<Donation>>> {
    Ok(Json(List {
        items: uc::donations(&app, &a.principal, facility_id, &q).await?,
    }))
}

/// Records a donation
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/blood/donations", operation_id = "createDonation", tag = "blood",
    params(("facility_id" = Uuid, Path)), request_body = DonationInput,
    responses((status = 201, body = Donation), (status = 403, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn add_donation(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Json(req): Json<DonationInput>,
) -> ApiResult<(StatusCode, Json<Donation>)> {
    Ok((
        StatusCode::CREATED,
        Json(uc::add_donation(&app, &meta, &a.principal, facility_id, &req).await?),
    ))
}

/// Enters the tests of a donation
#[utoipa::path(put, path = "/api/v1/facilities/{facility_id}/blood/donations/{donation_id}/tests", operation_id = "saveDonationTests", tag = "blood",
    params(("facility_id" = Uuid, Path), ("donation_id" = Uuid, Path)), request_body = DonationTests,
    responses((status = 200, body = Donation), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn save_tests(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, donation_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<DonationTests>,
) -> ApiResult<Json<Donation>> {
    Ok(Json(
        uc::save_tests(&app, &meta, &a.principal, facility_id, donation_id, &req).await?,
    ))
}

/// Rejects a donation
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/blood/donations/{donation_id}/reject", operation_id = "rejectDonation", tag = "blood",
    params(("facility_id" = Uuid, Path), ("donation_id" = Uuid, Path)), request_body = BloodReason,
    responses((status = 200, body = Donation), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn reject_donation(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, donation_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<BloodReason>,
) -> ApiResult<Json<Donation>> {
    Ok(Json(
        uc::reject_donation(&app, &meta, &a.principal, facility_id, donation_id, &req).await?,
    ))
}

/// Makes a cleared donation into bags
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/blood/donations/{donation_id}/bags", operation_id = "separateDonation", tag = "blood",
    params(("facility_id" = Uuid, Path), ("donation_id" = Uuid, Path)), request_body = Separation,
    responses((status = 200, body = List<BloodBag>), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn separate(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, donation_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<Separation>,
) -> ApiResult<Json<List<BloodBag>>> {
    Ok(Json(List {
        items: uc::separate(&app, &meta, &a.principal, facility_id, donation_id, &req).await?,
    }))
}

/// The blood in stock, or what left it
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/blood/bags", operation_id = "listBloodBags", tag = "blood",
    params(("facility_id" = Uuid, Path), BloodStockQuery),
    responses((status = 200, body = List<BloodBag>), (status = 403, body = ErrorBody)))]
pub async fn bags(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Query(q): Query<BloodStockQuery>,
) -> ApiResult<Json<List<BloodBag>>> {
    Ok(Json(List {
        items: uc::bags(&app, &a.principal, facility_id, &q).await?,
    }))
}

/// Takes in bags from another blood centre
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/blood/bags", operation_id = "receiveBloodBags", tag = "blood",
    params(("facility_id" = Uuid, Path)), request_body = PurchasedBags,
    responses((status = 200, body = List<BloodBag>), (status = 403, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn receive_bags(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Json(req): Json<PurchasedBags>,
) -> ApiResult<Json<List<BloodBag>>> {
    Ok(Json(List {
        items: uc::receive_bags(&app, &meta, &a.principal, facility_id, &req).await?,
    }))
}

/// Discards a bag
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/blood/bags/{bag_id}/discard", operation_id = "discardBloodBag", tag = "blood",
    params(("facility_id" = Uuid, Path), ("bag_id" = Uuid, Path)), request_body = BloodReason,
    responses((status = 204), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn discard_bag(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, bag_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<BloodReason>,
) -> ApiResult<StatusCode> {
    uc::discard_bag(&app, &meta, &a.principal, facility_id, bag_id, &req).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Blood handed out in a period or for a visit
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/blood/issues", operation_id = "listBloodIssues", tag = "blood",
    params(("facility_id" = Uuid, Path), BloodIssueQuery),
    responses((status = 200, body = List<BloodIssue>), (status = 403, body = ErrorBody)))]
pub async fn issues(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Query(q): Query<BloodIssueQuery>,
) -> ApiResult<Json<List<BloodIssue>>> {
    Ok(Json(List {
        items: uc::issues(&app, &a.principal, facility_id, &q).await?,
    }))
}

/// Hands out bags
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/blood/issues", operation_id = "issueBlood", tag = "blood",
    params(("facility_id" = Uuid, Path)), request_body = BloodIssueInput,
    responses((status = 201, body = BloodIssue), (status = 403, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn issue(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Json(req): Json<BloodIssueInput>,
) -> ApiResult<(StatusCode, Json<BloodIssue>)> {
    Ok((
        StatusCode::CREATED,
        Json(uc::issue(&app, &meta, &a.principal, facility_id, &req).await?),
    ))
}

/// Takes back what was handed out
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/blood/issues/{issue_id}/void", operation_id = "voidBloodIssue", tag = "blood",
    params(("facility_id" = Uuid, Path), ("issue_id" = Uuid, Path)), request_body = BloodIssueVoid,
    responses((status = 200, body = BloodIssue), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn void_issue(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, issue_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<BloodIssueVoid>,
) -> ApiResult<Json<BloodIssue>> {
    Ok(Json(
        uc::void_issue(&app, &meta, &a.principal, facility_id, issue_id, &req).await?,
    ))
}
