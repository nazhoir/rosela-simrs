// SPDX-License-Identifier: AGPL-3.0-or-later
//! The archive of letters, and the car park.

use crate::error::{ApiResult, ErrorBody};
use crate::extract::{Auth, Meta};
use axum::extract::{DefaultBodyLimit, Path, Query, State};
use axum::routing::{get, post, put};
use axum::{Json, Router};
use http::StatusCode;
use rosela_app::App;
use rosela_app::dto::{
    Letter, LetterInput, LetterQuery, LetterRemoval, LetterScan, LetterWords, List, ParkingCard,
    ParkingCardInput, ParkingEntry, ParkingQuery, ParkingRate, ParkingRateInput, ParkingStay,
};
use rosela_app::usecase::office as uc;
use rosela_domain::consultation::MAX_FILE_SIZE;
use uuid::Uuid;

pub fn routes() -> Router<App> {
    Router::new()
        .route(
            "/facilities/{facility_id}/letters",
            get(letters).post(add_letter),
        )
        .route("/facilities/{facility_id}/letters/words", get(letter_words))
        .route(
            "/facilities/{facility_id}/letters/{letter_id}",
            put(save_letter),
        )
        .route(
            "/facilities/{facility_id}/letters/{letter_id}/remove",
            post(remove_letter),
        )
        .route(
            "/facilities/{facility_id}/letters/{letter_id}/scan",
            get(open_scan)
                .put(save_scan)
                .layer(DefaultBodyLimit::max(MAX_FILE_SIZE / 3 * 4 + 64 * 1024)),
        )
        .route(
            "/facilities/{facility_id}/parking/rates",
            get(rates).post(add_rate),
        )
        .route(
            "/facilities/{facility_id}/parking/rates/{rate_id}",
            put(save_rate),
        )
        .route(
            "/facilities/{facility_id}/parking/cards",
            get(cards).post(add_card),
        )
        .route(
            "/facilities/{facility_id}/parking/cards/{card_id}",
            put(save_card),
        )
        .route(
            "/facilities/{facility_id}/parking/stays",
            get(stays).post(enter),
        )
        .route(
            "/facilities/{facility_id}/parking/stays/{stay_id}/leave",
            post(leave),
        )
}

/// Letters of a period, or found by a word
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/letters", operation_id = "listLetters", tag = "office",
    params(("facility_id" = Uuid, Path), LetterQuery),
    responses((status = 200, body = List<Letter>), (status = 403, body = ErrorBody)))]
pub async fn letters(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Query(q): Query<LetterQuery>,
) -> ApiResult<Json<List<Letter>>> {
    Ok(Json(List {
        items: uc::letters(&app, &a.principal, facility_id, &q).await?,
    }))
}

/// Registers a letter
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/letters", operation_id = "createLetter", tag = "office",
    params(("facility_id" = Uuid, Path)), request_body = LetterInput,
    responses((status = 201, body = Letter), (status = 403, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn add_letter(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Json(req): Json<LetterInput>,
) -> ApiResult<(StatusCode, Json<Letter>)> {
    Ok((
        StatusCode::CREATED,
        Json(uc::add_letter(&app, &meta, &a.principal, facility_id, &req).await?),
    ))
}

/// Words used before to file letters
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/letters/words", operation_id = "listLetterWords", tag = "office",
    params(("facility_id" = Uuid, Path)),
    responses((status = 200, body = LetterWords), (status = 403, body = ErrorBody)))]
pub async fn letter_words(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
) -> ApiResult<Json<LetterWords>> {
    Ok(Json(
        uc::letter_words(&app, &a.principal, facility_id).await?,
    ))
}

/// Changes a letter
#[utoipa::path(put, path = "/api/v1/facilities/{facility_id}/letters/{letter_id}", operation_id = "updateLetter", tag = "office",
    params(("facility_id" = Uuid, Path), ("letter_id" = Uuid, Path)), request_body = LetterInput,
    responses((status = 200, body = Letter), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn save_letter(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, letter_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<LetterInput>,
) -> ApiResult<Json<Letter>> {
    Ok(Json(
        uc::save_letter(&app, &meta, &a.principal, facility_id, letter_id, &req).await?,
    ))
}

/// Takes a letter out of the archive
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/letters/{letter_id}/remove", operation_id = "removeLetter", tag = "office",
    params(("facility_id" = Uuid, Path), ("letter_id" = Uuid, Path)), request_body = LetterRemoval,
    responses((status = 204), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn remove_letter(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, letter_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<LetterRemoval>,
) -> ApiResult<StatusCode> {
    uc::remove_letter(&app, &meta, &a.principal, facility_id, letter_id, &req).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Keeps the scan of a letter
#[utoipa::path(put, path = "/api/v1/facilities/{facility_id}/letters/{letter_id}/scan", operation_id = "saveLetterScan", tag = "office",
    params(("facility_id" = Uuid, Path), ("letter_id" = Uuid, Path)), request_body = LetterScan,
    responses((status = 200, body = Letter), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn save_scan(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, letter_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<LetterScan>,
) -> ApiResult<Json<Letter>> {
    Ok(Json(
        uc::save_scan(&app, &meta, &a.principal, facility_id, letter_id, &req).await?,
    ))
}

/// What parking costs
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/parking/rates", operation_id = "listParkingRates", tag = "office",
    params(("facility_id" = Uuid, Path)),
    responses((status = 200, body = List<ParkingRate>), (status = 403, body = ErrorBody)))]
pub async fn rates(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
) -> ApiResult<Json<List<ParkingRate>>> {
    Ok(Json(List {
        items: uc::rates(&app, &a.principal, facility_id).await?,
    }))
}

/// Adds a rate
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/parking/rates", operation_id = "createParkingRate", tag = "office",
    params(("facility_id" = Uuid, Path)), request_body = ParkingRateInput,
    responses((status = 201, body = ParkingRate), (status = 403, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn add_rate(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Json(req): Json<ParkingRateInput>,
) -> ApiResult<(StatusCode, Json<ParkingRate>)> {
    Ok((
        StatusCode::CREATED,
        Json(uc::add_rate(&app, &meta, &a.principal, facility_id, &req).await?),
    ))
}

/// Changes a rate
#[utoipa::path(put, path = "/api/v1/facilities/{facility_id}/parking/rates/{rate_id}", operation_id = "updateParkingRate", tag = "office",
    params(("facility_id" = Uuid, Path), ("rate_id" = Uuid, Path)), request_body = ParkingRateInput,
    responses((status = 200, body = ParkingRate), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn save_rate(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, rate_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<ParkingRateInput>,
) -> ApiResult<Json<ParkingRate>> {
    Ok(Json(
        uc::save_rate(&app, &meta, &a.principal, facility_id, rate_id, &req).await?,
    ))
}

/// Cards with a barcode
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/parking/cards", operation_id = "listParkingCards", tag = "office",
    params(("facility_id" = Uuid, Path)),
    responses((status = 200, body = List<ParkingCard>), (status = 403, body = ErrorBody)))]
pub async fn cards(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
) -> ApiResult<Json<List<ParkingCard>>> {
    Ok(Json(List {
        items: uc::cards(&app, &a.principal, facility_id).await?,
    }))
}

/// Adds a card
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/parking/cards", operation_id = "createParkingCard", tag = "office",
    params(("facility_id" = Uuid, Path)), request_body = ParkingCardInput,
    responses((status = 201, body = ParkingCard), (status = 403, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn add_card(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Json(req): Json<ParkingCardInput>,
) -> ApiResult<(StatusCode, Json<ParkingCard>)> {
    Ok((
        StatusCode::CREATED,
        Json(uc::add_card(&app, &meta, &a.principal, facility_id, &req).await?),
    ))
}

/// Changes a card
#[utoipa::path(put, path = "/api/v1/facilities/{facility_id}/parking/cards/{card_id}", operation_id = "updateParkingCard", tag = "office",
    params(("facility_id" = Uuid, Path), ("card_id" = Uuid, Path)), request_body = ParkingCardInput,
    responses((status = 200, body = ParkingCard), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn save_card(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, card_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<ParkingCardInput>,
) -> ApiResult<Json<ParkingCard>> {
    Ok(Json(
        uc::save_card(&app, &meta, &a.principal, facility_id, card_id, &req).await?,
    ))
}

/// Vehicles inside, or that left in a period
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/parking/stays", operation_id = "listParkingStays", tag = "office",
    params(("facility_id" = Uuid, Path), ParkingQuery),
    responses((status = 200, body = List<ParkingStay>), (status = 403, body = ErrorBody)))]
pub async fn stays(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Query(q): Query<ParkingQuery>,
) -> ApiResult<Json<List<ParkingStay>>> {
    Ok(Json(List {
        items: uc::stays(&app, &a.principal, facility_id, &q).await?,
    }))
}

/// Lets a vehicle in
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/parking/stays", operation_id = "createParkingStay", tag = "office",
    params(("facility_id" = Uuid, Path)), request_body = ParkingEntry,
    responses((status = 201, body = ParkingStay), (status = 403, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn enter(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Json(req): Json<ParkingEntry>,
) -> ApiResult<(StatusCode, Json<ParkingStay>)> {
    Ok((
        StatusCode::CREATED,
        Json(uc::enter(&app, &meta, &a.principal, facility_id, &req).await?),
    ))
}

/// Lets a vehicle out
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/parking/stays/{stay_id}/leave", operation_id = "leaveParking", tag = "office",
    params(("facility_id" = Uuid, Path), ("stay_id" = Uuid, Path)),
    responses((status = 200, body = ParkingStay), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn leave(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, stay_id)): Path<(Uuid, Uuid)>,
) -> ApiResult<Json<ParkingStay>> {
    Ok(Json(
        uc::leave(&app, &meta, &a.principal, facility_id, stay_id).await?,
    ))
}

/// Opens the scan of a letter
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/letters/{letter_id}/scan", operation_id = "openLetterScan", tag = "office",
    params(("facility_id" = Uuid, Path), ("letter_id" = Uuid, Path)),
    responses((status = 200, description = "The scan", content_type = "application/octet-stream"), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody)))]
pub async fn open_scan(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, letter_id)): Path<(Uuid, Uuid)>,
) -> ApiResult<axum::response::Response> {
    let (media, content) = uc::scan(&app, &meta, &a.principal, facility_id, letter_id).await?;
    Ok(super::consultation::document(media, content))
}
