// SPDX-License-Identifier: AGPL-3.0-or-later
//! Sisrute and SIRS Online of the Ministry of Health.

use crate::error::{ApiResult, ErrorBody};
use crate::extract::{Auth, Meta};
use axum::extract::{Path, Query, State};
use axum::routing::{get, post, put};
use axum::{Json, Router};
use http::StatusCode;
use rosela_app::App;
use rosela_app::dto::{
    CodedName, KemkesSettings, KemkesSettingsInput, List, SirsRoom, SirsRoomInput,
    SisruteAnswerInput, SisruteDayQuery, SisruteDraft, SisruteIncoming, SisruteListQuery,
    SisruteOfficerInput, SisrutePeriod, SisruteReferralInput, SisruteSent, SisruteSentList,
};
use rosela_app::usecase::kemkes;
use rosela_domain::kemkes::KemkesService;
use uuid::Uuid;

pub fn routes() -> Router<App> {
    Router::new()
        .route("/facilities/{facility_id}/kemkes/services", get(settings))
        .route(
            "/facilities/{facility_id}/kemkes/services/{service}",
            put(save_settings),
        )
        .route(
            "/facilities/{facility_id}/kemkes/sirs/rooms",
            get(sirs_rooms),
        )
        .route(
            "/facilities/{facility_id}/kemkes/sirs/rooms/{room_id}",
            put(save_sirs_room),
        )
        .route(
            "/facilities/{facility_id}/kemkes/sirs/bed-types",
            get(sirs_bed_types),
        )
        .route(
            "/facilities/{facility_id}/kemkes/sirs/send",
            post(sirs_send_all),
        )
        .route("/facilities/{facility_id}/sisrute/lists", get(sisrute_list))
        .route("/facilities/{facility_id}/sisrute/sent", get(sisrute_sent))
        .route(
            "/facilities/{facility_id}/sisrute/incoming",
            get(sisrute_incoming),
        )
        .route(
            "/facilities/{facility_id}/sisrute/answers",
            post(sisrute_answer),
        )
        .route(
            "/facilities/{facility_id}/referrals/{referral_id}/sisrute",
            get(sisrute_draft).post(sisrute_send),
        )
        .route(
            "/facilities/{facility_id}/referrals/{referral_id}/sisrute/cancel",
            post(sisrute_cancel),
        )
}

/// The connections of Sisrute and SIRS Online
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/kemkes/services", operation_id = "listKemkesServices", tag = "kemkes",
    params(("facility_id" = Uuid, Path)),
    responses((status = 200, body = List<KemkesSettings>), (status = 403, body = ErrorBody)))]
pub async fn settings(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
) -> ApiResult<Json<List<KemkesSettings>>> {
    Ok(Json(List {
        items: kemkes::settings(&app, &a.principal, facility_id).await?,
    }))
}

/// Connects one of them, or turns it off
#[utoipa::path(put, path = "/api/v1/facilities/{facility_id}/kemkes/services/{service}", operation_id = "saveKemkesService", tag = "kemkes",
    params(("facility_id" = Uuid, Path), ("service" = KemkesService, Path)), request_body = KemkesSettingsInput,
    responses((status = 200, body = List<KemkesSettings>), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn save_settings(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, service)): Path<(Uuid, KemkesService)>,
    Json(input): Json<KemkesSettingsInput>,
) -> ApiResult<Json<List<KemkesSettings>>> {
    Ok(Json(List {
        items: kemkes::save_settings(&app, &meta, &a.principal, facility_id, service, &input)
            .await?,
    }))
}

/// Rooms and what SIRS Online was last told of them
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/kemkes/sirs/rooms", operation_id = "listSirsRooms", tag = "kemkes",
    params(("facility_id" = Uuid, Path)),
    responses((status = 200, body = List<SirsRoom>), (status = 403, body = ErrorBody)))]
pub async fn sirs_rooms(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
) -> ApiResult<Json<List<SirsRoom>>> {
    Ok(Json(List {
        items: kemkes::sirs_rooms(&app, &a.principal, facility_id).await?,
    }))
}

/// Says which kind of bed a room has there
#[utoipa::path(put, path = "/api/v1/facilities/{facility_id}/kemkes/sirs/rooms/{room_id}", operation_id = "saveSirsRoom", tag = "kemkes",
    params(("facility_id" = Uuid, Path), ("room_id" = Uuid, Path)), request_body = SirsRoomInput,
    responses((status = 200, body = List<SirsRoom>), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn save_sirs_room(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, room_id)): Path<(Uuid, Uuid)>,
    Json(input): Json<SirsRoomInput>,
) -> ApiResult<Json<List<SirsRoom>>> {
    Ok(Json(List {
        items: kemkes::save_sirs_room(&app, &meta, &a.principal, facility_id, room_id, &input)
            .await?,
    }))
}

/// The kinds of bed the ministry counts
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/kemkes/sirs/bed-types", operation_id = "listSirsBedTypes", tag = "kemkes",
    params(("facility_id" = Uuid, Path)),
    responses((status = 200, body = List<CodedName>), (status = 403, body = ErrorBody)))]
pub async fn sirs_bed_types(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
) -> ApiResult<Json<List<CodedName>>> {
    Ok(Json(List {
        items: kemkes::sirs_bed_types(&app, &a.principal, facility_id).await?,
    }))
}

/// Reports every room again
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/kemkes/sirs/send", operation_id = "sendSirsRooms", tag = "kemkes",
    params(("facility_id" = Uuid, Path)),
    responses((status = 200, body = List<SirsRoom>), (status = 403, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn sirs_send_all(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path(facility_id): Path<Uuid>,
) -> ApiResult<Json<List<SirsRoom>>> {
    Ok(Json(List {
        items: kemkes::sirs_send_all(&app, &meta, &a.principal, facility_id).await?,
    }))
}

/// A code list of Sisrute
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/sisrute/lists", operation_id = "listSisruteCodes", tag = "kemkes",
    params(("facility_id" = Uuid, Path), SisruteListQuery),
    responses((status = 200, body = List<CodedName>), (status = 403, body = ErrorBody)))]
pub async fn sisrute_list(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Query(q): Query<SisruteListQuery>,
) -> ApiResult<Json<List<CodedName>>> {
    Ok(Json(List {
        items: kemkes::sisrute_list(&app, &a.principal, facility_id, &q).await?,
    }))
}

/// Whether Sisrute is on, and the referrals it knows
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/sisrute/sent", operation_id = "listSisruteSent", tag = "kemkes",
    params(("facility_id" = Uuid, Path), SisrutePeriod),
    responses((status = 200, body = SisruteSentList), (status = 403, body = ErrorBody)))]
pub async fn sisrute_sent(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Query(q): Query<SisrutePeriod>,
) -> ApiResult<Json<SisruteSentList>> {
    Ok(Json(
        kemkes::sisrute_sent(&app, &a.principal, facility_id, &q).await?,
    ))
}

/// Referrals that other facilities send here on a day
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/sisrute/incoming", operation_id = "listSisruteIncoming", tag = "kemkes",
    params(("facility_id" = Uuid, Path), SisruteDayQuery),
    responses((status = 200, body = List<SisruteIncoming>), (status = 403, body = ErrorBody)))]
pub async fn sisrute_incoming(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Query(q): Query<SisruteDayQuery>,
) -> ApiResult<Json<List<SisruteIncoming>>> {
    Ok(Json(List {
        items: kemkes::sisrute_incoming(&app, &meta, &a.principal, facility_id, &q).await?,
    }))
}

/// Answers a referral that came in
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/sisrute/answers", operation_id = "answerSisruteReferral", tag = "kemkes",
    params(("facility_id" = Uuid, Path)), request_body = SisruteAnswerInput,
    responses((status = 204, description = "Done"), (status = 403, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn sisrute_answer(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Json(input): Json<SisruteAnswerInput>,
) -> ApiResult<StatusCode> {
    kemkes::sisrute_answer(&app, &meta, &a.principal, facility_id, &input).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// What is known of the patient of an outgoing referral
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/referrals/{referral_id}/sisrute", operation_id = "getSisruteDraft", tag = "kemkes",
    params(("facility_id" = Uuid, Path), ("referral_id" = Uuid, Path)),
    responses((status = 200, body = SisruteDraft), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody)))]
pub async fn sisrute_draft(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, referral_id)): Path<(Uuid, Uuid)>,
) -> ApiResult<Json<SisruteDraft>> {
    Ok(Json(
        kemkes::sisrute_draft(&app, &meta, &a.principal, facility_id, referral_id).await?,
    ))
}

/// Sends an outgoing referral through Sisrute
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/referrals/{referral_id}/sisrute", operation_id = "sendSisruteReferral", tag = "kemkes",
    params(("facility_id" = Uuid, Path), ("referral_id" = Uuid, Path)), request_body = SisruteReferralInput,
    responses((status = 200, body = SisruteSent), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn sisrute_send(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, referral_id)): Path<(Uuid, Uuid)>,
    Json(input): Json<SisruteReferralInput>,
) -> ApiResult<Json<SisruteSent>> {
    Ok(Json(
        kemkes::sisrute_send(&app, &meta, &a.principal, facility_id, referral_id, &input).await?,
    ))
}

/// Takes a referral back at Sisrute
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/referrals/{referral_id}/sisrute/cancel", operation_id = "cancelSisruteReferral", tag = "kemkes",
    params(("facility_id" = Uuid, Path), ("referral_id" = Uuid, Path)), request_body = SisruteOfficerInput,
    responses((status = 204, description = "Done"), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn sisrute_cancel(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, referral_id)): Path<(Uuid, Uuid)>,
    Json(input): Json<SisruteOfficerInput>,
) -> ApiResult<StatusCode> {
    kemkes::sisrute_cancel(&app, &meta, &a.principal, facility_id, referral_id, &input).await?;
    Ok(StatusCode::NO_CONTENT)
}
