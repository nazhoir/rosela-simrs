// SPDX-License-Identifier: AGPL-3.0-or-later
//! BPJS VClaim: settings, code mappings, participants, referrals, SEP and
//! control letters.

use crate::error::{ApiResult, ErrorBody};
use crate::extract::{Auth, Meta};
use axum::extract::{Path, Query, State};
use axum::routing::{get, post, put};
use axum::{Json, Router};
use http::StatusCode;
use rosela_app::App;
use rosela_app::dto::{
    BpjsCodeInput, BpjsMappings, BpjsSettings, BpjsSettingsInput, ControlLetter,
    ControlLetterInput, List, Participant, ParticipantQuery, Referral, ReferralQuery, Sep,
    SepDeleteInput, SepInput, VisitBpjs,
};
use rosela_app::usecase::bpjs as uc;
use uuid::Uuid;

pub fn routes() -> Router<App> {
    Router::new()
        .route(
            "/facilities/{facility_id}/bpjs/settings",
            get(settings).put(save_settings),
        )
        .route("/facilities/{facility_id}/bpjs/mappings", get(mappings))
        .route(
            "/facilities/{facility_id}/bpjs/units/{unit_id}",
            put(set_unit),
        )
        .route(
            "/facilities/{facility_id}/bpjs/doctors/{employee_id}",
            put(set_doctor),
        )
        .route(
            "/facilities/{facility_id}/bpjs/participant",
            get(participant),
        )
        .route("/facilities/{facility_id}/bpjs/referrals", get(referrals))
        .route(
            "/facilities/{facility_id}/visits/{visit_id}/bpjs",
            get(of_visit),
        )
        .route(
            "/facilities/{facility_id}/visits/{visit_id}/sep",
            post(create_sep),
        )
        .route(
            "/facilities/{facility_id}/visits/{visit_id}/sep/delete",
            post(delete_sep),
        )
        .route(
            "/facilities/{facility_id}/visits/{visit_id}/control-letters",
            post(create_control),
        )
}

#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/bpjs/settings", operation_id = "getBpjsSettings", tag = "bpjs",
    params(("facility_id" = Uuid, Path)),
    responses((status = 200, body = BpjsSettings), (status = 403, body = ErrorBody)))]
pub async fn settings(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
) -> ApiResult<Json<BpjsSettings>> {
    Ok(Json(uc::settings(&app, &a.principal, facility_id).await?))
}

/// Saves the facility's VClaim credentials; the secret and user key are kept when left empty
#[utoipa::path(put, path = "/api/v1/facilities/{facility_id}/bpjs/settings", operation_id = "saveBpjsSettings", tag = "bpjs",
    params(("facility_id" = Uuid, Path)), request_body = BpjsSettingsInput,
    responses((status = 200, body = BpjsSettings), (status = 422, body = ErrorBody)))]
pub async fn save_settings(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Json(req): Json<BpjsSettingsInput>,
) -> ApiResult<Json<BpjsSettings>> {
    Ok(Json(
        uc::save_settings(&app, &meta, &a.principal, facility_id, &req).await?,
    ))
}

#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/bpjs/mappings", operation_id = "getBpjsMappings", tag = "bpjs",
    params(("facility_id" = Uuid, Path)),
    responses((status = 200, body = BpjsMappings), (status = 403, body = ErrorBody)))]
pub async fn mappings(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
) -> ApiResult<Json<BpjsMappings>> {
    Ok(Json(uc::mappings(&app, &a.principal, facility_id).await?))
}

#[utoipa::path(put, path = "/api/v1/facilities/{facility_id}/bpjs/units/{unit_id}", operation_id = "setBpjsPoliCode", tag = "bpjs",
    params(("facility_id" = Uuid, Path), ("unit_id" = Uuid, Path)), request_body = BpjsCodeInput,
    responses((status = 200, body = BpjsMappings), (status = 404, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn set_unit(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, id)): Path<(Uuid, Uuid)>,
    Json(req): Json<BpjsCodeInput>,
) -> ApiResult<Json<BpjsMappings>> {
    Ok(Json(
        uc::set_unit_code(&app, &meta, &a.principal, facility_id, id, &req).await?,
    ))
}

#[utoipa::path(put, path = "/api/v1/facilities/{facility_id}/bpjs/doctors/{employee_id}", operation_id = "setBpjsDoctorCode", tag = "bpjs",
    params(("facility_id" = Uuid, Path), ("employee_id" = Uuid, Path)), request_body = BpjsCodeInput,
    responses((status = 200, body = BpjsMappings), (status = 404, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn set_doctor(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, id)): Path<(Uuid, Uuid)>,
    Json(req): Json<BpjsCodeInput>,
) -> ApiResult<Json<BpjsMappings>> {
    Ok(Json(
        uc::set_doctor_code(&app, &meta, &a.principal, facility_id, id, &req).await?,
    ))
}

/// Checks a participant by card number or NIK for today
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/bpjs/participant", operation_id = "getBpjsParticipant", tag = "bpjs",
    params(("facility_id" = Uuid, Path), ParticipantQuery),
    responses((status = 200, body = Participant), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn participant(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Query(q): Query<ParticipantQuery>,
) -> ApiResult<Json<Participant>> {
    Ok(Json(
        uc::participant(&app, &a.principal, facility_id, &q).await?,
    ))
}

/// Referrals of a participant from primary care and other hospitals
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/bpjs/referrals", operation_id = "listBpjsReferrals", tag = "bpjs",
    params(("facility_id" = Uuid, Path), ReferralQuery),
    responses((status = 200, body = List<Referral>), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn referrals(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Query(q): Query<ReferralQuery>,
) -> ApiResult<Json<List<Referral>>> {
    Ok(Json(List {
        items: uc::referrals(&app, &a.principal, facility_id, &q.card).await?,
    }))
}

/// The SEP and control letters of a visit
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/visits/{visit_id}/bpjs", operation_id = "getVisitBpjs", tag = "bpjs",
    params(("facility_id" = Uuid, Path), ("visit_id" = Uuid, Path)),
    responses((status = 200, body = VisitBpjs), (status = 404, body = ErrorBody)))]
pub async fn of_visit(
    State(app): State<App>,
    a: Auth,
    Path((facility_id, id)): Path<(Uuid, Uuid)>,
) -> ApiResult<Json<VisitBpjs>> {
    Ok(Json(
        uc::of_visit(&app, &a.principal, facility_id, id).await?,
    ))
}

/// Issues the SEP of a BPJS visit
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/visits/{visit_id}/sep", operation_id = "createSep", tag = "bpjs",
    params(("facility_id" = Uuid, Path), ("visit_id" = Uuid, Path)), request_body = SepInput,
    responses((status = 201, body = Sep), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn create_sep(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, id)): Path<(Uuid, Uuid)>,
    Json(req): Json<SepInput>,
) -> ApiResult<(StatusCode, Json<Sep>)> {
    Ok((
        StatusCode::CREATED,
        Json(uc::create_sep(&app, &meta, &a.principal, facility_id, id, &req).await?),
    ))
}

/// Deletes the SEP of a visit at BPJS, with a reason
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/visits/{visit_id}/sep/delete", operation_id = "deleteSep", tag = "bpjs",
    params(("facility_id" = Uuid, Path), ("visit_id" = Uuid, Path)), request_body = SepDeleteInput,
    responses((status = 200, body = VisitBpjs), (status = 404, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn delete_sep(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, id)): Path<(Uuid, Uuid)>,
    Json(req): Json<SepDeleteInput>,
) -> ApiResult<Json<VisitBpjs>> {
    Ok(Json(
        uc::delete_sep(&app, &meta, &a.principal, facility_id, id, &req).await?,
    ))
}

/// Issues a control letter for a later visit, on the visit's SEP
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/visits/{visit_id}/control-letters", operation_id = "createControlLetter", tag = "bpjs",
    params(("facility_id" = Uuid, Path), ("visit_id" = Uuid, Path)), request_body = ControlLetterInput,
    responses((status = 201, body = ControlLetter), (status = 404, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn create_control(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, id)): Path<(Uuid, Uuid)>,
    Json(req): Json<ControlLetterInput>,
) -> ApiResult<(StatusCode, Json<ControlLetter>)> {
    Ok((
        StatusCode::CREATED,
        Json(uc::create_control(&app, &meta, &a.principal, facility_id, id, &req).await?),
    ))
}
