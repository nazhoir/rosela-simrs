// SPDX-License-Identifier: AGPL-3.0-or-later
//! Mandiri Inhealth: members, guarantee letters, codes and bills.

use crate::error::{ApiResult, ErrorBody};
use crate::extract::{Auth, Meta};
use axum::extract::{Path, Query, State};
use axum::routing::{get, post, put};
use axum::{Json, Router};
use http::StatusCode;
use rosela_app::App;
use rosela_app::dto::{
    CodedName, InhealthBill, InhealthCode, InhealthCodeInput, InhealthCodeQuery,
    InhealthDeleteInput, InhealthLetter, InhealthLetterInput, InhealthLetterQuery,
    InhealthListQuery, InhealthMember, InhealthMemberQuery, InhealthSettings,
    InhealthSettingsInput, List, VisitInhealth,
};
use rosela_app::usecase::inhealth;
use uuid::Uuid;

pub fn routes() -> Router<App> {
    Router::new()
        .route(
            "/facilities/{facility_id}/inhealth/settings",
            get(settings).put(save_settings),
        )
        .route("/facilities/{facility_id}/inhealth/lookup", get(search))
        .route("/facilities/{facility_id}/inhealth/codes", get(list_codes))
        .route(
            "/facilities/{facility_id}/inhealth/codes/{local_id}",
            put(set_code),
        )
        .route("/facilities/{facility_id}/inhealth/members", post(member))
        .route(
            "/facilities/{facility_id}/visits/{visit_id}/inhealth",
            get(of_visit),
        )
        .route(
            "/facilities/{facility_id}/visits/{visit_id}/inhealth/letters",
            post(issue),
        )
        .route("/facilities/{facility_id}/inhealth/letters", get(letters))
        .route(
            "/facilities/{facility_id}/inhealth/letters/{letter_id}",
            put(change),
        )
        .route(
            "/facilities/{facility_id}/inhealth/letters/{letter_id}/delete",
            post(delete),
        )
        .route(
            "/facilities/{facility_id}/inhealth/letters/{letter_id}/bill",
            get(bill),
        )
}

/// The connection with Mandiri Inhealth
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/inhealth/settings", operation_id = "getInhealthSettings", tag = "inhealth",
    params(("facility_id" = Uuid, Path)),
    responses((status = 200, body = InhealthSettings), (status = 403, body = ErrorBody)))]
pub async fn settings(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
) -> ApiResult<Json<InhealthSettings>> {
    Ok(Json(
        inhealth::settings(&app, &a.principal, facility_id).await?,
    ))
}

/// Connects Inhealth, or turns it off
#[utoipa::path(put, path = "/api/v1/facilities/{facility_id}/inhealth/settings", operation_id = "saveInhealthSettings", tag = "inhealth",
    params(("facility_id" = Uuid, Path)), request_body = InhealthSettingsInput,
    responses((status = 200, body = InhealthSettings), (status = 403, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn save_settings(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Json(input): Json<InhealthSettingsInput>,
) -> ApiResult<Json<InhealthSettings>> {
    Ok(Json(
        inhealth::save_settings(&app, &meta, &a.principal, facility_id, &input).await?,
    ))
}

/// A list of Inhealth: polyclinics or referring facilities
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/inhealth/lookup", operation_id = "searchInhealth", tag = "inhealth",
    params(("facility_id" = Uuid, Path), InhealthListQuery),
    responses((status = 200, body = List<CodedName>), (status = 403, body = ErrorBody)))]
pub async fn search(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Query(q): Query<InhealthListQuery>,
) -> ApiResult<Json<List<CodedName>>> {
    Ok(Json(List {
        items: inhealth::search(&app, &a.principal, facility_id, &q).await?,
    }))
}

/// What the facility has, with its codes at Inhealth
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/inhealth/codes", operation_id = "listInhealthCodes", tag = "inhealth",
    params(("facility_id" = Uuid, Path), InhealthCodeQuery),
    responses((status = 200, body = List<InhealthCode>), (status = 403, body = ErrorBody)))]
pub async fn list_codes(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Query(q): Query<InhealthCodeQuery>,
) -> ApiResult<Json<List<InhealthCode>>> {
    Ok(Json(List {
        items: inhealth::list_codes(&app, &a.principal, facility_id, &q).await?,
    }))
}

/// Gives something its code, or takes it away
#[utoipa::path(put, path = "/api/v1/facilities/{facility_id}/inhealth/codes/{local_id}", operation_id = "setInhealthCode", tag = "inhealth",
    params(("facility_id" = Uuid, Path), ("local_id" = Uuid, Path)), request_body = InhealthCodeInput,
    responses((status = 204, description = "Done"), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn set_code(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, local_id)): Path<(Uuid, Uuid)>,
    Json(input): Json<InhealthCodeInput>,
) -> ApiResult<StatusCode> {
    inhealth::set_code(&app, &meta, &a.principal, facility_id, local_id, &input).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Looks up a member by card
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/inhealth/members", operation_id = "checkInhealthMember", tag = "inhealth",
    params(("facility_id" = Uuid, Path)), request_body = InhealthMemberQuery,
    responses((status = 200, body = InhealthMember), (status = 403, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn member(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Json(input): Json<InhealthMemberQuery>,
) -> ApiResult<Json<InhealthMember>> {
    Ok(Json(
        inhealth::member(&app, &meta, &a.principal, facility_id, &input).await?,
    ))
}

/// The Inhealth side of a visit
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/visits/{visit_id}/inhealth", operation_id = "getVisitInhealth", tag = "inhealth",
    params(("facility_id" = Uuid, Path), ("visit_id" = Uuid, Path)),
    responses((status = 200, body = VisitInhealth), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody)))]
pub async fn of_visit(
    State(app): State<App>,
    a: Auth,
    Path((facility_id, visit_id)): Path<(Uuid, Uuid)>,
) -> ApiResult<Json<VisitInhealth>> {
    Ok(Json(
        inhealth::of_visit(&app, &a.principal, facility_id, visit_id).await?,
    ))
}

/// Issues the guarantee letter of a visit
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/visits/{visit_id}/inhealth/letters", operation_id = "issueInhealthLetter", tag = "inhealth",
    params(("facility_id" = Uuid, Path), ("visit_id" = Uuid, Path)), request_body = InhealthLetterInput,
    responses((status = 201, body = InhealthLetter), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn issue(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, visit_id)): Path<(Uuid, Uuid)>,
    Json(input): Json<InhealthLetterInput>,
) -> ApiResult<(StatusCode, Json<InhealthLetter>)> {
    let made = inhealth::issue(&app, &meta, &a.principal, facility_id, visit_id, &input).await?;
    Ok((StatusCode::CREATED, Json(made)))
}

/// Letters of a period
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/inhealth/letters", operation_id = "listInhealthLetters", tag = "inhealth",
    params(("facility_id" = Uuid, Path), InhealthLetterQuery),
    responses((status = 200, body = List<InhealthLetter>), (status = 403, body = ErrorBody)))]
pub async fn letters(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Query(q): Query<InhealthLetterQuery>,
) -> ApiResult<Json<List<InhealthLetter>>> {
    Ok(Json(List {
        items: inhealth::letters(&app, &a.principal, facility_id, &q).await?,
    }))
}

/// Changes a letter
#[utoipa::path(put, path = "/api/v1/facilities/{facility_id}/inhealth/letters/{letter_id}", operation_id = "changeInhealthLetter", tag = "inhealth",
    params(("facility_id" = Uuid, Path), ("letter_id" = Uuid, Path)), request_body = InhealthLetterInput,
    responses((status = 200, body = InhealthLetter), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn change(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, letter_id)): Path<(Uuid, Uuid)>,
    Json(input): Json<InhealthLetterInput>,
) -> ApiResult<Json<InhealthLetter>> {
    Ok(Json(
        inhealth::change(&app, &meta, &a.principal, facility_id, letter_id, &input).await?,
    ))
}

/// Deletes a letter at Inhealth and here
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/inhealth/letters/{letter_id}/delete", operation_id = "deleteInhealthLetter", tag = "inhealth",
    params(("facility_id" = Uuid, Path), ("letter_id" = Uuid, Path)), request_body = InhealthDeleteInput,
    responses((status = 204, description = "Done"), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn delete(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, letter_id)): Path<(Uuid, Uuid)>,
    Json(input): Json<InhealthDeleteInput>,
) -> ApiResult<StatusCode> {
    inhealth::delete(&app, &meta, &a.principal, facility_id, letter_id, &input).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// The bill of a letter, with codes and agreed prices
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/inhealth/letters/{letter_id}/bill", operation_id = "getInhealthBill", tag = "inhealth",
    params(("facility_id" = Uuid, Path), ("letter_id" = Uuid, Path)),
    responses((status = 200, body = InhealthBill), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody)))]
pub async fn bill(
    State(app): State<App>,
    a: Auth,
    Path((facility_id, letter_id)): Path<(Uuid, Uuid)>,
) -> ApiResult<Json<InhealthBill>> {
    Ok(Json(
        inhealth::bill(&app, &a.principal, facility_id, letter_id).await?,
    ))
}
