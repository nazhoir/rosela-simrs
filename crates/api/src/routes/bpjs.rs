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
    AdmissionOrderInput, BackReferralInput, BpjsCodeInput, BpjsLetter, BpjsLookupInfo,
    BpjsLookupQuery, BpjsMappings, BpjsReferralInput, BpjsServiceInput, BpjsServiceSettings,
    BpjsSettings, BpjsSettingsInput, BpjsTable, CareHistoryLink, ControlLetter, ControlLetterInput,
    List, Participant, ParticipantQuery, Referral, ReferralQuery, Sep, SepDeleteInput, SepInput,
    SpecialReferralInput, VisitBpjs,
};
use rosela_app::usecase::{bpjs as uc, bpjs_letter, bpjs_lookup, bpjs_service};
use rosela_domain::bpjs::BpjsService;
use rosela_domain::bpjs_lookup::BpjsLookup;
use uuid::Uuid;

pub fn routes() -> Router<App> {
    Router::new()
        .route("/facilities/{facility_id}/bpjs/lookups", get(lookups))
        .route(
            "/facilities/{facility_id}/bpjs/lookups/{lookup}",
            get(look_up),
        )
        .route("/facilities/{facility_id}/bpjs/services", get(services))
        .route(
            "/facilities/{facility_id}/bpjs/services/{service}",
            put(save_service),
        )
        .route(
            "/facilities/{facility_id}/visits/{visit_id}/bpjs/admission-orders",
            post(admission_order),
        )
        .route(
            "/facilities/{facility_id}/visits/{visit_id}/bpjs/referrals",
            post(refer),
        )
        .route(
            "/facilities/{facility_id}/visits/{visit_id}/bpjs/special-referrals",
            post(refer_specially),
        )
        .route(
            "/facilities/{facility_id}/visits/{visit_id}/bpjs/back-referrals",
            post(refer_back),
        )
        .route(
            "/facilities/{facility_id}/visits/{visit_id}/bpjs/care-history",
            post(care_history),
        )
        .route(
            "/facilities/{facility_id}/bpjs/letters/{letter_id}/delete",
            post(delete_letter),
        )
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

/// What can be asked of BPJS
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/bpjs/lookups", operation_id = "listBpjsLookups", tag = "bpjs",
    params(("facility_id" = Uuid, Path)),
    responses((status = 200, body = List<BpjsLookupInfo>), (status = 403, body = ErrorBody), (status = 409, body = ErrorBody)))]
pub async fn lookups(
    a: Auth,
    Path(facility_id): Path<Uuid>,
) -> ApiResult<Json<List<BpjsLookupInfo>>> {
    Ok(Json(List {
        items: bpjs_lookup::list(&a.principal, facility_id)?,
    }))
}

/// Asks BPJS and answers with a table
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/bpjs/lookups/{lookup}", operation_id = "askBpjs", tag = "bpjs",
    params(("facility_id" = Uuid, Path), ("lookup" = BpjsLookup, Path), BpjsLookupQuery),
    responses((status = 200, body = BpjsTable), (status = 403, body = ErrorBody), (status = 409, body = ErrorBody)))]
pub async fn look_up(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, lookup)): Path<(Uuid, BpjsLookup)>,
    Query(q): Query<BpjsLookupQuery>,
) -> ApiResult<Json<BpjsTable>> {
    Ok(Json(
        bpjs_lookup::ask(&app, &meta, &a.principal, facility_id, lookup, &q).await?,
    ))
}

/// The gateways beside VClaim; secrets are never returned
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/bpjs/services", operation_id = "listBpjsServices", tag = "bpjs",
    params(("facility_id" = Uuid, Path)),
    responses((status = 200, body = List<BpjsServiceSettings>), (status = 403, body = ErrorBody), (status = 409, body = ErrorBody)))]
pub async fn services(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
) -> ApiResult<Json<List<BpjsServiceSettings>>> {
    Ok(Json(List {
        items: bpjs_service::list(&app, &a.principal, facility_id).await?,
    }))
}

/// Saves a gateway; secrets are kept when left empty
#[utoipa::path(put, path = "/api/v1/facilities/{facility_id}/bpjs/services/{service}", operation_id = "saveBpjsService", tag = "bpjs",
    params(("facility_id" = Uuid, Path), ("service" = BpjsService, Path)), request_body = BpjsServiceInput,
    responses((status = 200, body = List<BpjsServiceSettings>), (status = 422, body = ErrorBody), (status = 403, body = ErrorBody), (status = 409, body = ErrorBody)))]
pub async fn save_service(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, service)): Path<(Uuid, BpjsService)>,
    Json(input): Json<BpjsServiceInput>,
) -> ApiResult<Json<List<BpjsServiceSettings>>> {
    Ok(Json(List {
        items: bpjs_service::save(&app, &meta, &a.principal, facility_id, service, &input).await?,
    }))
}

/// Issues an order letter for admission (SPRI) at BPJS
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/visits/{visit_id}/bpjs/admission-orders", operation_id = "createAdmissionOrder", tag = "bpjs",
    params(("facility_id" = Uuid, Path), ("visit_id" = Uuid, Path)), request_body = AdmissionOrderInput,
    responses((status = 201, body = BpjsLetter), (status = 422, body = ErrorBody), (status = 403, body = ErrorBody), (status = 409, body = ErrorBody)))]
pub async fn admission_order(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, visit_id)): Path<(Uuid, Uuid)>,
    Json(input): Json<AdmissionOrderInput>,
) -> ApiResult<(StatusCode, Json<BpjsLetter>)> {
    let made =
        bpjs_letter::admission_order(&app, &meta, &a.principal, facility_id, visit_id, &input)
            .await?;
    Ok((StatusCode::CREATED, Json(made)))
}

/// Refers the patient to another facility at BPJS
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/visits/{visit_id}/bpjs/referrals", operation_id = "createBpjsReferral", tag = "bpjs",
    params(("facility_id" = Uuid, Path), ("visit_id" = Uuid, Path)), request_body = BpjsReferralInput,
    responses((status = 201, body = BpjsLetter), (status = 422, body = ErrorBody), (status = 403, body = ErrorBody), (status = 409, body = ErrorBody)))]
pub async fn refer(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, visit_id)): Path<(Uuid, Uuid)>,
    Json(input): Json<BpjsReferralInput>,
) -> ApiResult<(StatusCode, Json<BpjsLetter>)> {
    let made =
        bpjs_letter::referral(&app, &meta, &a.principal, facility_id, visit_id, &input).await?;
    Ok((StatusCode::CREATED, Json(made)))
}

/// Extends the primary care referral for dialysis and the like
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/visits/{visit_id}/bpjs/special-referrals", operation_id = "createSpecialReferral", tag = "bpjs",
    params(("facility_id" = Uuid, Path), ("visit_id" = Uuid, Path)), request_body = SpecialReferralInput,
    responses((status = 201, body = BpjsLetter), (status = 422, body = ErrorBody), (status = 403, body = ErrorBody), (status = 409, body = ErrorBody)))]
pub async fn refer_specially(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, visit_id)): Path<(Uuid, Uuid)>,
    Json(input): Json<SpecialReferralInput>,
) -> ApiResult<(StatusCode, Json<BpjsLetter>)> {
    let made =
        bpjs_letter::special_referral(&app, &meta, &a.principal, facility_id, visit_id, &input)
            .await?;
    Ok((StatusCode::CREATED, Json(made)))
}

/// Enrols the patient in the back-referral programme (PRB)
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/visits/{visit_id}/bpjs/back-referrals", operation_id = "createBackReferral", tag = "bpjs",
    params(("facility_id" = Uuid, Path), ("visit_id" = Uuid, Path)), request_body = BackReferralInput,
    responses((status = 201, body = BpjsLetter), (status = 422, body = ErrorBody), (status = 403, body = ErrorBody), (status = 409, body = ErrorBody)))]
pub async fn refer_back(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, visit_id)): Path<(Uuid, Uuid)>,
    Json(input): Json<BackReferralInput>,
) -> ApiResult<(StatusCode, Json<BpjsLetter>)> {
    let made = bpjs_letter::back_referral(&app, &meta, &a.principal, facility_id, visit_id, &input)
        .await?;
    Ok((StatusCode::CREATED, Json(made)))
}

/// Where the care history of the participant (i-Care) opens
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/visits/{visit_id}/bpjs/care-history", operation_id = "openCareHistory", tag = "bpjs",
    params(("facility_id" = Uuid, Path), ("visit_id" = Uuid, Path)),
    responses((status = 200, body = CareHistoryLink), (status = 403, body = ErrorBody), (status = 409, body = ErrorBody)))]
pub async fn care_history(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, visit_id)): Path<(Uuid, Uuid)>,
) -> ApiResult<Json<CareHistoryLink>> {
    Ok(Json(
        bpjs_service::care_history(&app, &meta, &a.principal, facility_id, visit_id).await?,
    ))
}

/// Deletes a letter at BPJS and here
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/bpjs/letters/{letter_id}/delete", operation_id = "deleteBpjsLetter", tag = "bpjs",
    params(("facility_id" = Uuid, Path), ("letter_id" = Uuid, Path)), request_body = SepDeleteInput,
    responses((status = 204), (status = 422, body = ErrorBody), (status = 403, body = ErrorBody), (status = 409, body = ErrorBody)))]
pub async fn delete_letter(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, letter_id)): Path<(Uuid, Uuid)>,
    Json(input): Json<SepDeleteInput>,
) -> ApiResult<StatusCode> {
    bpjs_letter::delete(&app, &meta, &a.principal, facility_id, letter_id, &input).await?;
    Ok(StatusCode::NO_CONTENT)
}
