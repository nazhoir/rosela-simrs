// SPDX-License-Identifier: AGPL-3.0-or-later
//! The patient portal: access managed by registration staff, and the
//! patient's own sign-in and record.

use crate::error::{ApiResult, ErrorBody};
use crate::extract::{Auth, Meta, PORTAL_COOKIE, PORTAL_DEVICE_COOKIE, PortalAuth, cookie};
use crate::routes::auth::cookie_header;
use axum::extract::{Path, State};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use http::{HeaderMap, StatusCode, header};
use rosela_app::App;
use rosela_app::dto::{
    List, PortalAccess, PortalActivateInput, PortalFacility, PortalInvite, PortalInvoice,
    PortalLabOrder, PortalLoginInput, PortalProfile, PortalRadiologyReport, PortalSessionInfo,
    PortalVisit,
};
use rosela_app::usecase::portal as uc;
use uuid::Uuid;

pub fn routes() -> Router<App> {
    Router::new()
        .route("/portal/facilities", get(facilities))
        .route("/portal/activate", post(activate))
        .route("/portal/login", post(login))
        .route("/portal/logout", post(logout))
        .route("/portal/me", get(me))
        .route("/portal/visits", get(visits))
        .route("/portal/lab-results", get(lab_results))
        .route("/portal/radiology-reports", get(radiology_reports))
        .route("/portal/invoices", get(invoices))
        .route(
            "/facilities/{facility_id}/patients/{patient_id}/portal",
            get(access),
        )
        .route(
            "/facilities/{facility_id}/patients/{patient_id}/portal/invite",
            post(invite),
        )
        .route(
            "/facilities/{facility_id}/patients/{patient_id}/portal/revoke",
            post(revoke),
        )
}

/// Eight hours, the longest a portal session lives.
const COOKIE_SECS: u64 = 8 * 3600;
/// The device cookie outlives the time the server remembers the browser
/// (90 days after its last sign-in), like the staff device cookie.
const DEVICE_COOKIE_SECS: u64 = 400 * 86_400;

fn signed_in(app: &App, s: uc::PortalSignIn) -> Response {
    let mut res = Json(s.info).into_response();
    let headers = res.headers_mut();
    headers.append(
        header::SET_COOKIE,
        cookie_header(app, PORTAL_COOKIE, &s.token, COOKIE_SECS),
    );
    headers.append(
        header::SET_COOKIE,
        cookie_header(app, PORTAL_DEVICE_COOKIE, &s.device, DEVICE_COOKIE_SECS),
    );
    res
}

fn device(headers: &HeaderMap) -> Option<String> {
    cookie(headers, PORTAL_DEVICE_COOKIE).filter(|d| !d.is_empty())
}

#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/patients/{patient_id}/portal", operation_id = "getPortalAccess", tag = "portal",
    params(("facility_id" = Uuid, Path), ("patient_id" = Uuid, Path)),
    responses((status = 200, body = PortalAccess), (status = 403, body = ErrorBody)))]
pub async fn access(
    State(app): State<App>,
    a: Auth,
    Path((facility_id, patient_id)): Path<(Uuid, Uuid)>,
) -> ApiResult<Json<PortalAccess>> {
    Ok(Json(
        uc::access(&app, &a.principal, facility_id, patient_id).await?,
    ))
}

/// Invites the patient to the portal, or again after a forgotten password;
/// the activation code is shown only in this answer
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/patients/{patient_id}/portal/invite", operation_id = "invitePortal", tag = "portal",
    params(("facility_id" = Uuid, Path), ("patient_id" = Uuid, Path)),
    responses((status = 200, body = PortalInvite), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody)))]
pub async fn invite(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, patient_id)): Path<(Uuid, Uuid)>,
) -> ApiResult<Json<PortalInvite>> {
    Ok(Json(
        uc::invite(&app, &meta, &a.principal, facility_id, patient_id).await?,
    ))
}

#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/patients/{patient_id}/portal/revoke", operation_id = "revokePortal", tag = "portal",
    params(("facility_id" = Uuid, Path), ("patient_id" = Uuid, Path)),
    responses((status = 200, body = PortalAccess), (status = 403, body = ErrorBody), (status = 409, body = ErrorBody)))]
pub async fn revoke(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, patient_id)): Path<(Uuid, Uuid)>,
) -> ApiResult<Json<PortalAccess>> {
    Ok(Json(
        uc::revoke(&app, &meta, &a.principal, facility_id, patient_id).await?,
    ))
}

/// Facilities a patient can sign in to
#[utoipa::path(get, path = "/api/v1/portal/facilities", operation_id = "portalFacilities", tag = "portal",
    responses((status = 200, body = List<PortalFacility>)))]
pub async fn facilities(State(app): State<App>) -> ApiResult<Json<List<PortalFacility>>> {
    Ok(Json(List {
        items: uc::facilities(&app).await?,
    }))
}

/// Sets the password with the activation code and signs in
#[utoipa::path(post, path = "/api/v1/portal/activate", operation_id = "portalActivate", tag = "portal",
    request_body = PortalActivateInput,
    responses((status = 200, body = PortalSessionInfo), (status = 401, body = ErrorBody), (status = 422, body = ErrorBody), (status = 429, body = ErrorBody)))]
pub async fn activate(
    State(app): State<App>,
    Meta(meta): Meta,
    headers: HeaderMap,
    Json(req): Json<PortalActivateInput>,
) -> ApiResult<Response> {
    let done = uc::activate(&app, &meta, &req, device(&headers).as_deref()).await?;
    Ok(signed_in(&app, done))
}

#[utoipa::path(post, path = "/api/v1/portal/login", operation_id = "portalLogin", tag = "portal",
    request_body = PortalLoginInput,
    responses((status = 200, body = PortalSessionInfo), (status = 401, body = ErrorBody), (status = 429, body = ErrorBody)))]
pub async fn login(
    State(app): State<App>,
    Meta(meta): Meta,
    headers: HeaderMap,
    Json(req): Json<PortalLoginInput>,
) -> ApiResult<Response> {
    let done = uc::login(&app, &meta, &req, device(&headers).as_deref()).await?;
    Ok(signed_in(&app, done))
}

#[utoipa::path(post, path = "/api/v1/portal/logout", operation_id = "portalLogout", tag = "portal",
    responses((status = 204)))]
pub async fn logout(State(app): State<App>, a: PortalAuth) -> ApiResult<Response> {
    uc::logout(&app, &a.token).await?;
    let mut res = StatusCode::NO_CONTENT.into_response();
    res.headers_mut().insert(
        header::SET_COOKIE,
        cookie_header(&app, PORTAL_COOKIE, "", 0),
    );
    Ok(res)
}

/// The signed-in patient, with the session's CSRF token
#[utoipa::path(get, path = "/api/v1/portal/me", operation_id = "portalMe", tag = "portal",
    responses((status = 200, body = PortalProfile), (status = 401, body = ErrorBody)))]
pub async fn me(State(app): State<App>, a: PortalAuth) -> ApiResult<Json<PortalProfile>> {
    Ok(Json(uc::profile(&app, &a.session).await?))
}

#[utoipa::path(get, path = "/api/v1/portal/visits", operation_id = "portalVisits", tag = "portal",
    responses((status = 200, body = List<PortalVisit>), (status = 401, body = ErrorBody)))]
pub async fn visits(State(app): State<App>, a: PortalAuth) -> ApiResult<Json<List<PortalVisit>>> {
    Ok(Json(List {
        items: uc::visits(&app, &a.session).await?,
    }))
}

#[utoipa::path(get, path = "/api/v1/portal/lab-results", operation_id = "portalLabResults", tag = "portal",
    responses((status = 200, body = List<PortalLabOrder>), (status = 401, body = ErrorBody)))]
pub async fn lab_results(
    State(app): State<App>,
    a: PortalAuth,
) -> ApiResult<Json<List<PortalLabOrder>>> {
    Ok(Json(List {
        items: uc::lab_results(&app, &a.session).await?,
    }))
}

#[utoipa::path(get, path = "/api/v1/portal/radiology-reports", operation_id = "portalRadiologyReports", tag = "portal",
    responses((status = 200, body = List<PortalRadiologyReport>), (status = 401, body = ErrorBody)))]
pub async fn radiology_reports(
    State(app): State<App>,
    a: PortalAuth,
) -> ApiResult<Json<List<PortalRadiologyReport>>> {
    Ok(Json(List {
        items: uc::radiology_reports(&app, &a.session).await?,
    }))
}

#[utoipa::path(get, path = "/api/v1/portal/invoices", operation_id = "portalInvoices", tag = "portal",
    responses((status = 200, body = List<PortalInvoice>), (status = 401, body = ErrorBody)))]
pub async fn invoices(
    State(app): State<App>,
    a: PortalAuth,
) -> ApiResult<Json<List<PortalInvoice>>> {
    Ok(Json(List {
        items: uc::invoices(&app, &a.session).await?,
    }))
}
