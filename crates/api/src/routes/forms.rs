// SPDX-License-Identifier: AGPL-3.0-or-later
//! Clinical forms: the catalogue, live scoring, records and the register.

use crate::error::{ApiResult, ErrorBody};
use crate::extract::{Auth, Meta};
use axum::extract::{Path, Query, State};
use axum::routing::{get, post, put};
use axum::{Json, Router};
use http::StatusCode;
use rosela_app::App;
use rosela_app::dto::{
    FormAnswers, FormCheck, FormCorrection, FormDefinition, FormEntry, FormInput, FormRecord,
    FormRegister, FormRegisterQuery, FormSeries, FormSummary, FormUpdate, FormVoid, List,
    PatientFormsQuery, Phrase, PhraseInput, PhraseQuery,
};
use rosela_app::usecase::{forms as uc, phrases as phrase_uc};
use uuid::Uuid;

pub fn routes() -> Router<App> {
    Router::new()
        .route("/clinical-forms", get(catalogue))
        .route("/clinical-forms/{code}", get(definition))
        .route(
            "/facilities/{facility_id}/visits/{visit_id}/forms",
            get(visit_forms).post(create),
        )
        .route(
            "/facilities/{facility_id}/visits/{visit_id}/forms/{code}/evaluate",
            post(evaluate),
        )
        .route(
            "/facilities/{facility_id}/visits/{visit_id}/forms/{code}/series",
            get(series),
        )
        .route(
            "/facilities/{facility_id}/phrases",
            get(phrases).post(create_phrase),
        )
        .route(
            "/facilities/{facility_id}/phrases/{phrase_id}",
            put(update_phrase),
        )
        .route(
            "/facilities/{facility_id}/patients/{patient_id}/forms",
            get(patient_forms),
        )
        .route("/facilities/{facility_id}/forms", get(register))
        .route(
            "/facilities/{facility_id}/forms/{form_id}",
            get(record).put(update),
        )
        .route(
            "/facilities/{facility_id}/forms/{form_id}/correct",
            post(correct),
        )
        .route("/facilities/{facility_id}/forms/{form_id}/void", post(void))
}

/// Every clinical form that can be filled
#[utoipa::path(get, path = "/api/v1/clinical-forms", operation_id = "listClinicalForms", tag = "forms",
    responses((status = 200, body = List<FormSummary>)))]
pub async fn catalogue(_a: Auth) -> Json<List<FormSummary>> {
    Json(List {
        items: uc::catalogue(),
    })
}

/// The questions, scoring and sources of a form
#[utoipa::path(get, path = "/api/v1/clinical-forms/{code}", operation_id = "getClinicalForm", tag = "forms",
    params(("code" = String, Path)),
    responses((status = 200, body = FormDefinition), (status = 404, body = ErrorBody)))]
pub async fn definition(
    _a: Auth,
    Path(code): Path<String>,
) -> ApiResult<Json<&'static FormDefinition>> {
    Ok(Json(uc::definition(&code)?))
}

/// The forms of a visit; other people's drafts are left out
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/visits/{visit_id}/forms", operation_id = "listVisitForms", tag = "forms",
    params(("facility_id" = Uuid, Path), ("visit_id" = Uuid, Path)),
    responses((status = 200, body = List<FormEntry>), (status = 404, body = ErrorBody)))]
pub async fn visit_forms(
    State(app): State<App>,
    a: Auth,
    Path((facility_id, visit_id)): Path<(Uuid, Uuid)>,
) -> ApiResult<Json<List<FormEntry>>> {
    Ok(Json(List {
        items: uc::of_visit(&app, &a.principal, facility_id, visit_id).await?,
    }))
}

/// Scores answers without saving them
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/visits/{visit_id}/forms/{code}/evaluate", operation_id = "evaluateForm", tag = "forms",
    params(("facility_id" = Uuid, Path), ("visit_id" = Uuid, Path), ("code" = String, Path)), request_body = FormAnswers,
    responses((status = 200, body = FormCheck), (status = 404, body = ErrorBody)))]
pub async fn evaluate(
    State(app): State<App>,
    a: Auth,
    Path((facility_id, visit_id, code)): Path<(Uuid, Uuid, String)>,
    Json(req): Json<FormAnswers>,
) -> ApiResult<Json<FormCheck>> {
    Ok(Json(
        uc::evaluate(&app, &a.principal, facility_id, visit_id, &code, &req).await?,
    ))
}

#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/visits/{visit_id}/forms", operation_id = "createForm", tag = "forms",
    params(("facility_id" = Uuid, Path), ("visit_id" = Uuid, Path)), request_body = FormInput,
    responses((status = 201, body = FormRecord), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn create(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, visit_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<FormInput>,
) -> ApiResult<(StatusCode, Json<FormRecord>)> {
    Ok((
        StatusCode::CREATED,
        Json(uc::create(&app, &meta, &a.principal, facility_id, visit_id, &req).await?),
    ))
}

/// The signed forms of a patient over all visits, newest first
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/patients/{patient_id}/forms", operation_id = "listPatientForms", tag = "forms",
    params(("facility_id" = Uuid, Path), ("patient_id" = Uuid, Path), PatientFormsQuery),
    responses((status = 200, body = List<FormEntry>), (status = 404, body = ErrorBody)))]
pub async fn patient_forms(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, patient_id)): Path<(Uuid, Uuid)>,
    Query(q): Query<PatientFormsQuery>,
) -> ApiResult<Json<List<FormEntry>>> {
    Ok(Json(List {
        items: uc::of_patient(
            &app,
            &meta,
            &a.principal,
            facility_id,
            patient_id,
            q.form.as_deref(),
        )
        .await?,
    }))
}

/// Signed forms of a period with a recap by level
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/forms", operation_id = "getFormRegister", tag = "forms",
    params(("facility_id" = Uuid, Path), FormRegisterQuery),
    responses((status = 200, body = FormRegister), (status = 422, body = ErrorBody)))]
pub async fn register(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Query(q): Query<FormRegisterQuery>,
) -> ApiResult<Json<FormRegister>> {
    Ok(Json(
        uc::register(&app, &meta, &a.principal, facility_id, &q).await?,
    ))
}

#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/forms/{form_id}", operation_id = "getForm", tag = "forms",
    params(("facility_id" = Uuid, Path), ("form_id" = Uuid, Path)),
    responses((status = 200, body = FormRecord), (status = 404, body = ErrorBody)))]
pub async fn record(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, id)): Path<(Uuid, Uuid)>,
) -> ApiResult<Json<FormRecord>> {
    Ok(Json(
        uc::get(&app, &meta, &a.principal, facility_id, id).await?,
    ))
}

/// Saves the author's draft, and signs it when asked to
#[utoipa::path(put, path = "/api/v1/facilities/{facility_id}/forms/{form_id}", operation_id = "updateForm", tag = "forms",
    params(("facility_id" = Uuid, Path), ("form_id" = Uuid, Path)), request_body = FormUpdate,
    responses((status = 200, body = FormRecord), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn update(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, id)): Path<(Uuid, Uuid)>,
    Json(req): Json<FormUpdate>,
) -> ApiResult<Json<FormRecord>> {
    Ok(Json(
        uc::update(&app, &meta, &a.principal, facility_id, id, &req).await?,
    ))
}

/// Corrects a signed form with a new signed one
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/forms/{form_id}/correct", operation_id = "correctForm", tag = "forms",
    params(("facility_id" = Uuid, Path), ("form_id" = Uuid, Path)), request_body = FormCorrection,
    responses((status = 200, body = FormRecord), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn correct(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, id)): Path<(Uuid, Uuid)>,
    Json(req): Json<FormCorrection>,
) -> ApiResult<Json<FormRecord>> {
    Ok(Json(
        uc::correct(&app, &meta, &a.principal, facility_id, id, &req).await?,
    ))
}

/// Marks a form as entered in error, or drops a draft
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/forms/{form_id}/void", operation_id = "voidForm", tag = "forms",
    params(("facility_id" = Uuid, Path), ("form_id" = Uuid, Path)), request_body = FormVoid,
    responses((status = 200, body = FormRecord), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn void(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, id)): Path<(Uuid, Uuid)>,
    Json(req): Json<FormVoid>,
) -> ApiResult<Json<FormRecord>> {
    Ok(Json(
        uc::void(&app, &meta, &a.principal, facility_id, id, &req).await?,
    ))
}

/// The signed records of one form at a visit, side by side
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/visits/{visit_id}/forms/{code}/series", operation_id = "getFormSeries", tag = "forms",
    params(("facility_id" = Uuid, Path), ("visit_id" = Uuid, Path), ("code" = String, Path)),
    responses((status = 200, body = FormSeries), (status = 404, body = ErrorBody)))]
pub async fn series(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, visit_id, code)): Path<(Uuid, Uuid, String)>,
) -> ApiResult<Json<FormSeries>> {
    Ok(Json(
        uc::series(&app, &meta, &a.principal, facility_id, visit_id, &code).await?,
    ))
}

/// The phrases and templates of a list
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/phrases", operation_id = "listPhrases", tag = "forms",
    params(("facility_id" = Uuid, Path), PhraseQuery),
    responses((status = 200, body = List<Phrase>), (status = 403, body = ErrorBody)))]
pub async fn phrases(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Query(q): Query<PhraseQuery>,
) -> ApiResult<Json<List<Phrase>>> {
    Ok(Json(List {
        items: phrase_uc::list(&app, &a.principal, facility_id, &q.list, q.all).await?,
    }))
}

/// Adds a phrase or template
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/phrases", operation_id = "createPhrase", tag = "forms",
    params(("facility_id" = Uuid, Path)), request_body = PhraseInput,
    responses((status = 201, body = Phrase), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn create_phrase(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Json(req): Json<PhraseInput>,
) -> ApiResult<(StatusCode, Json<Phrase>)> {
    let saved = phrase_uc::save(&app, &meta, &a.principal, facility_id, None, &req).await?;
    Ok((StatusCode::CREATED, Json(saved)))
}

/// Changes a phrase or template, or stops offering it
#[utoipa::path(put, path = "/api/v1/facilities/{facility_id}/phrases/{phrase_id}", operation_id = "updatePhrase", tag = "forms",
    params(("facility_id" = Uuid, Path), ("phrase_id" = Uuid, Path)), request_body = PhraseInput,
    responses((status = 200, body = Phrase), (status = 404, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn update_phrase(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, phrase_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<PhraseInput>,
) -> ApiResult<Json<Phrase>> {
    Ok(Json(
        phrase_uc::save(
            &app,
            &meta,
            &a.principal,
            facility_id,
            Some(phrase_id),
            &req,
        )
        .await?,
    ))
}
