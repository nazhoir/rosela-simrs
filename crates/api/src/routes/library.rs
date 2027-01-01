// SPDX-License-Identifier: AGPL-3.0-or-later
//! The library of the facility.

use crate::error::{ApiResult, ErrorBody};
use crate::extract::{Auth, Meta};
use axum::extract::{DefaultBodyLimit, Path, Query, State};
use axum::routing::{get, post, put};
use axum::{Json, Router};
use http::StatusCode;
use rosela_app::App;
use rosela_app::dto::{
    LibraryCopy, LibraryCopyInput, LibraryExtension, LibraryFile, LibraryFine, LibraryFinePayment,
    LibraryFineQuery, LibraryFineWaiver, LibraryLoan, LibraryLoanInput, LibraryLoanQuery,
    LibraryMember, LibraryMemberInput, LibraryMemberQuery, LibraryReturn, LibraryReturnInput,
    LibrarySetting, LibraryTitle, LibraryTitleInput, LibraryTitleQuery, LibraryWords, List,
};
use rosela_app::usecase::library;
use rosela_domain::consultation::MAX_FILE_SIZE;
use uuid::Uuid;

pub fn routes() -> Router<App> {
    Router::new()
        .route(
            "/facilities/{facility_id}/library/settings",
            get(setting).put(save_setting),
        )
        .route(
            "/facilities/{facility_id}/library/titles",
            get(titles).post(add_title),
        )
        .route(
            "/facilities/{facility_id}/library/titles/{title_id}",
            put(save_title),
        )
        .route(
            "/facilities/{facility_id}/library/titles/{title_id}/file",
            put(save_file)
                .get(file)
                .layer(DefaultBodyLimit::max(MAX_FILE_SIZE / 3 * 4 + 64 * 1024)),
        )
        .route("/facilities/{facility_id}/library/words", get(words))
        .route(
            "/facilities/{facility_id}/library/titles/{title_id}/copies",
            get(copies).post(add_copy),
        )
        .route(
            "/facilities/{facility_id}/library/copies/{copy_id}",
            put(save_copy),
        )
        .route(
            "/facilities/{facility_id}/library/members",
            get(members).post(add_member),
        )
        .route(
            "/facilities/{facility_id}/library/members/{member_id}",
            put(save_member),
        )
        .route(
            "/facilities/{facility_id}/library/loans",
            get(loans).post(lend),
        )
        .route(
            "/facilities/{facility_id}/library/loans/{loan_id}/extend",
            post(extend),
        )
        .route(
            "/facilities/{facility_id}/library/loans/{loan_id}/return",
            post(give_back),
        )
        .route("/facilities/{facility_id}/library/fines", get(fines))
        .route(
            "/facilities/{facility_id}/library/fines/{fine_id}/pay",
            post(pay_fine),
        )
        .route(
            "/facilities/{facility_id}/library/fines/{fine_id}/waive",
            post(waive_fine),
        )
}

/// The rules of lending
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/library/settings", operation_id = "getLibrarySetting", tag = "library",
    params(("facility_id" = Uuid, Path)),
    responses((status = 200, body = LibrarySetting), (status = 403, body = ErrorBody)))]
pub async fn setting(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
) -> ApiResult<Json<LibrarySetting>> {
    Ok(Json(
        library::setting(&app, &a.principal, facility_id).await?,
    ))
}

/// Changes the rules of lending
#[utoipa::path(put, path = "/api/v1/facilities/{facility_id}/library/settings", operation_id = "setLibrarySetting", tag = "library",
    params(("facility_id" = Uuid, Path)), request_body = LibrarySetting,
    responses((status = 200, body = LibrarySetting), (status = 403, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn save_setting(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Json(input): Json<LibrarySetting>,
) -> ApiResult<Json<LibrarySetting>> {
    Ok(Json(
        library::save_setting(&app, &meta, &a.principal, facility_id, &input).await?,
    ))
}

/// Titles, with how many copies are free
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/library/titles", operation_id = "listLibraryTitles", tag = "library",
    params(("facility_id" = Uuid, Path), LibraryTitleQuery),
    responses((status = 200, body = List<LibraryTitle>), (status = 403, body = ErrorBody)))]
pub async fn titles(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Query(q): Query<LibraryTitleQuery>,
) -> ApiResult<Json<List<LibraryTitle>>> {
    Ok(Json(List {
        items: library::titles(&app, &a.principal, facility_id, &q).await?,
    }))
}

/// Adds a title
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/library/titles", operation_id = "createLibraryTitle", tag = "library",
    params(("facility_id" = Uuid, Path)), request_body = LibraryTitleInput,
    responses((status = 201, body = LibraryTitle), (status = 403, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn add_title(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Json(input): Json<LibraryTitleInput>,
) -> ApiResult<(StatusCode, Json<LibraryTitle>)> {
    let made = library::add_title(&app, &meta, &a.principal, facility_id, &input).await?;
    Ok((StatusCode::CREATED, Json(made)))
}

/// Changes a title
#[utoipa::path(put, path = "/api/v1/facilities/{facility_id}/library/titles/{title_id}", operation_id = "updateLibraryTitle", tag = "library",
    params(("facility_id" = Uuid, Path), ("title_id" = Uuid, Path)), request_body = LibraryTitleInput,
    responses((status = 200, body = LibraryTitle), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn save_title(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, title_id)): Path<(Uuid, Uuid)>,
    Json(input): Json<LibraryTitleInput>,
) -> ApiResult<Json<LibraryTitle>> {
    Ok(Json(
        library::save_title(&app, &meta, &a.principal, facility_id, title_id, &input).await?,
    ))
}

/// Keeps the file of an e-book
#[utoipa::path(put, path = "/api/v1/facilities/{facility_id}/library/titles/{title_id}/file", operation_id = "saveLibraryFile", tag = "library",
    params(("facility_id" = Uuid, Path), ("title_id" = Uuid, Path)), request_body = LibraryFile,
    responses((status = 200, body = LibraryTitle), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn save_file(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, title_id)): Path<(Uuid, Uuid)>,
    Json(input): Json<LibraryFile>,
) -> ApiResult<Json<LibraryTitle>> {
    Ok(Json(
        library::save_file(&app, &meta, &a.principal, facility_id, title_id, &input).await?,
    ))
}

/// Opens the file of an e-book
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/library/titles/{title_id}/file", operation_id = "openLibraryFile", tag = "library",
    params(("facility_id" = Uuid, Path), ("title_id" = Uuid, Path)),
    responses((status = 200, description = "The file", content_type = "application/octet-stream"), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody)))]
pub async fn file(
    State(app): State<App>,
    a: Auth,
    Path((facility_id, title_id)): Path<(Uuid, Uuid)>,
) -> ApiResult<axum::response::Response> {
    let (media_type, content) = library::file(&app, &a.principal, facility_id, title_id).await?;
    Ok(super::consultation::document(media_type, content))
}

/// Words used before
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/library/words", operation_id = "listLibraryWords", tag = "library",
    params(("facility_id" = Uuid, Path)),
    responses((status = 200, body = LibraryWords), (status = 403, body = ErrorBody)))]
pub async fn words(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
) -> ApiResult<Json<LibraryWords>> {
    Ok(Json(library::words(&app, &a.principal, facility_id).await?))
}

/// Copies of a title
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/library/titles/{title_id}/copies", operation_id = "listLibraryCopies", tag = "library",
    params(("facility_id" = Uuid, Path), ("title_id" = Uuid, Path)),
    responses((status = 200, body = List<LibraryCopy>), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody)))]
pub async fn copies(
    State(app): State<App>,
    a: Auth,
    Path((facility_id, title_id)): Path<(Uuid, Uuid)>,
) -> ApiResult<Json<List<LibraryCopy>>> {
    Ok(Json(List {
        items: library::copies(&app, &a.principal, facility_id, title_id).await?,
    }))
}

/// Adds a copy
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/library/titles/{title_id}/copies", operation_id = "createLibraryCopy", tag = "library",
    params(("facility_id" = Uuid, Path), ("title_id" = Uuid, Path)), request_body = LibraryCopyInput,
    responses((status = 201, body = LibraryCopy), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn add_copy(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, title_id)): Path<(Uuid, Uuid)>,
    Json(input): Json<LibraryCopyInput>,
) -> ApiResult<(StatusCode, Json<LibraryCopy>)> {
    let made = library::add_copy(&app, &meta, &a.principal, facility_id, title_id, &input).await?;
    Ok((StatusCode::CREATED, Json(made)))
}

/// Changes a copy
#[utoipa::path(put, path = "/api/v1/facilities/{facility_id}/library/copies/{copy_id}", operation_id = "updateLibraryCopy", tag = "library",
    params(("facility_id" = Uuid, Path), ("copy_id" = Uuid, Path)), request_body = LibraryCopyInput,
    responses((status = 200, body = LibraryCopy), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn save_copy(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, copy_id)): Path<(Uuid, Uuid)>,
    Json(input): Json<LibraryCopyInput>,
) -> ApiResult<Json<LibraryCopy>> {
    Ok(Json(
        library::save_copy(&app, &meta, &a.principal, facility_id, copy_id, &input).await?,
    ))
}

/// Members
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/library/members", operation_id = "listLibraryMembers", tag = "library",
    params(("facility_id" = Uuid, Path), LibraryMemberQuery),
    responses((status = 200, body = List<LibraryMember>), (status = 403, body = ErrorBody)))]
pub async fn members(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Query(q): Query<LibraryMemberQuery>,
) -> ApiResult<Json<List<LibraryMember>>> {
    Ok(Json(List {
        items: library::members(&app, &a.principal, facility_id, &q).await?,
    }))
}

/// Adds a member
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/library/members", operation_id = "createLibraryMember", tag = "library",
    params(("facility_id" = Uuid, Path)), request_body = LibraryMemberInput,
    responses((status = 201, body = LibraryMember), (status = 403, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn add_member(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Json(input): Json<LibraryMemberInput>,
) -> ApiResult<(StatusCode, Json<LibraryMember>)> {
    let made = library::add_member(&app, &meta, &a.principal, facility_id, &input).await?;
    Ok((StatusCode::CREATED, Json(made)))
}

/// Changes a member
#[utoipa::path(put, path = "/api/v1/facilities/{facility_id}/library/members/{member_id}", operation_id = "updateLibraryMember", tag = "library",
    params(("facility_id" = Uuid, Path), ("member_id" = Uuid, Path)), request_body = LibraryMemberInput,
    responses((status = 200, body = LibraryMember), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn save_member(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, member_id)): Path<(Uuid, Uuid)>,
    Json(input): Json<LibraryMemberInput>,
) -> ApiResult<Json<LibraryMember>> {
    Ok(Json(
        library::save_member(&app, &meta, &a.principal, facility_id, member_id, &input).await?,
    ))
}

/// Loans
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/library/loans", operation_id = "listLibraryLoans", tag = "library",
    params(("facility_id" = Uuid, Path), LibraryLoanQuery),
    responses((status = 200, body = List<LibraryLoan>), (status = 403, body = ErrorBody)))]
pub async fn loans(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Query(q): Query<LibraryLoanQuery>,
) -> ApiResult<Json<List<LibraryLoan>>> {
    Ok(Json(List {
        items: library::loans(&app, &a.principal, facility_id, &q).await?,
    }))
}

/// Lends a copy
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/library/loans", operation_id = "createLibraryLoan", tag = "library",
    params(("facility_id" = Uuid, Path)), request_body = LibraryLoanInput,
    responses((status = 201, body = LibraryLoan), (status = 403, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn lend(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Json(input): Json<LibraryLoanInput>,
) -> ApiResult<(StatusCode, Json<LibraryLoan>)> {
    let made = library::lend(&app, &meta, &a.principal, facility_id, &input).await?;
    Ok((StatusCode::CREATED, Json(made)))
}

/// Lets a member keep it longer
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/library/loans/{loan_id}/extend", operation_id = "extendLibraryLoan", tag = "library",
    params(("facility_id" = Uuid, Path), ("loan_id" = Uuid, Path)), request_body = LibraryExtension,
    responses((status = 200, body = LibraryLoan), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn extend(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, loan_id)): Path<(Uuid, Uuid)>,
    Json(input): Json<LibraryExtension>,
) -> ApiResult<Json<LibraryLoan>> {
    Ok(Json(
        library::extend(&app, &meta, &a.principal, facility_id, loan_id, &input).await?,
    ))
}

/// Takes a copy back
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/library/loans/{loan_id}/return", operation_id = "returnLibraryLoan", tag = "library",
    params(("facility_id" = Uuid, Path), ("loan_id" = Uuid, Path)), request_body = LibraryReturnInput,
    responses((status = 200, body = LibraryReturn), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn give_back(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, loan_id)): Path<(Uuid, Uuid)>,
    Json(input): Json<LibraryReturnInput>,
) -> ApiResult<Json<LibraryReturn>> {
    Ok(Json(
        library::give_back(&app, &meta, &a.principal, facility_id, loan_id, &input).await?,
    ))
}

/// Fines
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/library/fines", operation_id = "listLibraryFines", tag = "library",
    params(("facility_id" = Uuid, Path), LibraryFineQuery),
    responses((status = 200, body = List<LibraryFine>), (status = 403, body = ErrorBody)))]
pub async fn fines(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Query(q): Query<LibraryFineQuery>,
) -> ApiResult<Json<List<LibraryFine>>> {
    Ok(Json(List {
        items: library::fines(&app, &a.principal, facility_id, &q).await?,
    }))
}

/// Takes the money of a fine
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/library/fines/{fine_id}/pay", operation_id = "payLibraryFine", tag = "library",
    params(("facility_id" = Uuid, Path), ("fine_id" = Uuid, Path)), request_body = LibraryFinePayment,
    responses((status = 200, body = LibraryFine), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn pay_fine(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, fine_id)): Path<(Uuid, Uuid)>,
    Json(input): Json<LibraryFinePayment>,
) -> ApiResult<Json<LibraryFine>> {
    Ok(Json(
        library::pay_fine(&app, &meta, &a.principal, facility_id, fine_id, &input).await?,
    ))
}

/// Lets a fine off
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/library/fines/{fine_id}/waive", operation_id = "waiveLibraryFine", tag = "library",
    params(("facility_id" = Uuid, Path), ("fine_id" = Uuid, Path)), request_body = LibraryFineWaiver,
    responses((status = 200, body = LibraryFine), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn waive_fine(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, fine_id)): Path<(Uuid, Uuid)>,
    Json(input): Json<LibraryFineWaiver>,
) -> ApiResult<Json<LibraryFine>> {
    Ok(Json(
        library::waive_fine(&app, &meta, &a.principal, facility_id, fine_id, &input).await?,
    ))
}
