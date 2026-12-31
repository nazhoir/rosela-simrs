// SPDX-License-Identifier: AGPL-3.0-or-later
//! The examination: record of a visit, CPPT/SOAP notes, diagnoses,
//! procedures, allergies, the drug list and the prescription.

use crate::error::{ApiResult, ErrorBody};
use crate::extract::{Auth, Meta};
use axum::extract::{Path, Query, State};
use axum::routing::{get, post, put};
use axum::{Json, Router};
use http::StatusCode;
use rosela_app::App;
use rosela_app::dto::{
    Allergy, AllergyInput, ClinicalRecord, Diagnosis, DiagnosisInput, Drug, DrugInput, DrugQuery,
    List, Note, NoteCorrection, NoteInput, PatientOverview, Prescription, PrescriptionInput,
    Procedure, ProcedureInput, RemoveEntry, SignNote, Visit,
};
use rosela_app::usecase::{clinical as uc, pharmacy};
use uuid::Uuid;

pub fn routes() -> Router<App> {
    Router::new()
        .route(
            "/facilities/{facility_id}/visits/{visit_id}/record",
            get(record),
        )
        .route(
            "/facilities/{facility_id}/patients/{patient_id}/overview",
            get(patient_overview),
        )
        .route(
            "/facilities/{facility_id}/visits/{visit_id}/note",
            put(save_note),
        )
        .route(
            "/facilities/{facility_id}/visits/{visit_id}/note/sign",
            post(sign_note),
        )
        .route(
            "/facilities/{facility_id}/notes/{note_id}/correct",
            post(correct_note),
        )
        .route(
            "/facilities/{facility_id}/visits/{visit_id}/diagnoses",
            post(add_diagnosis),
        )
        .route(
            "/facilities/{facility_id}/visits/{visit_id}/diagnoses/{diagnosis_id}/remove",
            post(remove_diagnosis),
        )
        .route(
            "/facilities/{facility_id}/visits/{visit_id}/procedures",
            post(add_procedure),
        )
        .route(
            "/facilities/{facility_id}/visits/{visit_id}/procedures/{procedure_id}/remove",
            post(remove_procedure),
        )
        .route(
            "/facilities/{facility_id}/visits/{visit_id}/prescription",
            put(save_prescription),
        )
        .route(
            "/facilities/{facility_id}/visits/{visit_id}/prescription/submit",
            post(submit_prescription),
        )
        .route(
            "/facilities/{facility_id}/patients/{patient_id}/allergies",
            get(list_allergies).post(add_allergy),
        )
        .route(
            "/facilities/{facility_id}/patients/{patient_id}/allergies/{allergy_id}/remove",
            post(remove_allergy),
        )
        .route(
            "/facilities/{facility_id}/drugs",
            get(list_drugs).post(create_drug),
        )
        .route(
            "/facilities/{facility_id}/drugs/{drug_id}",
            put(update_drug),
        )
}

/// The finished visits of a patient with diagnoses, procedures and drugs (recorded in the audit log)
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/patients/{patient_id}/overview", operation_id = "getPatientOverview", tag = "clinical",
    params(("facility_id" = Uuid, Path), ("patient_id" = Uuid, Path)),
    responses((status = 200, body = PatientOverview), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody)))]
pub async fn patient_overview(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, patient_id)): Path<(Uuid, Uuid)>,
) -> ApiResult<Json<PatientOverview>> {
    Ok(Json(
        uc::patient_overview(&app, &meta, &a.principal, facility_id, patient_id).await?,
    ))
}

/// The record of a visit for the examination screen (recorded in the audit log)
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/visits/{visit_id}/record", operation_id = "getClinicalRecord", tag = "clinical",
    params(("facility_id" = Uuid, Path), ("visit_id" = Uuid, Path)),
    responses((status = 200, body = ClinicalRecord), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody)))]
pub async fn record(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, visit_id)): Path<(Uuid, Uuid)>,
) -> ApiResult<Json<ClinicalRecord>> {
    Ok(Json(
        uc::record(&app, &meta, &a.principal, facility_id, visit_id).await?,
    ))
}

/// Saves the signed-in user's draft CPPT/SOAP note of the visit
#[utoipa::path(put, path = "/api/v1/facilities/{facility_id}/visits/{visit_id}/note", operation_id = "saveNoteDraft", tag = "clinical",
    params(("facility_id" = Uuid, Path), ("visit_id" = Uuid, Path)), request_body = NoteInput,
    responses((status = 200, body = Note), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn save_note(
    State(app): State<App>,
    a: Auth,
    Path((facility_id, visit_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<NoteInput>,
) -> ApiResult<Json<Note>> {
    Ok(Json(
        uc::save_draft(&app, &a.principal, facility_id, visit_id, &req).await?,
    ))
}

/// Signs the draft note; with `finish`, ends the examination
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/visits/{visit_id}/note/sign", operation_id = "signNote", tag = "clinical",
    params(("facility_id" = Uuid, Path), ("visit_id" = Uuid, Path)), request_body = SignNote,
    responses((status = 200, body = Visit), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn sign_note(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, visit_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<SignNote>,
) -> ApiResult<Json<Visit>> {
    Ok(Json(
        uc::sign(&app, &meta, &a.principal, facility_id, visit_id, req.finish).await?,
    ))
}

/// Corrects a signed note with a new one (author only, within 2 x 24 hours)
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/notes/{note_id}/correct", operation_id = "correctNote", tag = "clinical",
    params(("facility_id" = Uuid, Path), ("note_id" = Uuid, Path)), request_body = NoteCorrection,
    responses((status = 201, body = Note), (status = 403, body = ErrorBody), (status = 409, body = ErrorBody)))]
pub async fn correct_note(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, note_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<NoteCorrection>,
) -> ApiResult<(StatusCode, Json<Note>)> {
    Ok((
        StatusCode::CREATED,
        Json(uc::correct(&app, &meta, &a.principal, facility_id, note_id, &req).await?),
    ))
}

/// Codes an ICD-10 diagnosis for the visit
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/visits/{visit_id}/diagnoses", operation_id = "addDiagnosis", tag = "clinical",
    params(("facility_id" = Uuid, Path), ("visit_id" = Uuid, Path)), request_body = DiagnosisInput,
    responses((status = 201, body = Diagnosis), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn add_diagnosis(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, visit_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<DiagnosisInput>,
) -> ApiResult<(StatusCode, Json<Diagnosis>)> {
    Ok((
        StatusCode::CREATED,
        Json(uc::add_diagnosis(&app, &meta, &a.principal, facility_id, visit_id, &req).await?),
    ))
}

/// Sets a diagnosis aside; it stays in the record with the reason
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/visits/{visit_id}/diagnoses/{diagnosis_id}/remove", operation_id = "removeDiagnosis", tag = "clinical",
    params(("facility_id" = Uuid, Path), ("visit_id" = Uuid, Path), ("diagnosis_id" = Uuid, Path)), request_body = RemoveEntry,
    responses((status = 204), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody)))]
pub async fn remove_diagnosis(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, visit_id, id)): Path<(Uuid, Uuid, Uuid)>,
    Json(req): Json<RemoveEntry>,
) -> ApiResult<StatusCode> {
    uc::remove_diagnosis(
        &app,
        &meta,
        &a.principal,
        facility_id,
        visit_id,
        id,
        &req.reason,
    )
    .await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Codes an ICD-9-CM procedure for the visit
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/visits/{visit_id}/procedures", operation_id = "addProcedure", tag = "clinical",
    params(("facility_id" = Uuid, Path), ("visit_id" = Uuid, Path)), request_body = ProcedureInput,
    responses((status = 201, body = Procedure), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn add_procedure(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, visit_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<ProcedureInput>,
) -> ApiResult<(StatusCode, Json<Procedure>)> {
    Ok((
        StatusCode::CREATED,
        Json(uc::add_procedure(&app, &meta, &a.principal, facility_id, visit_id, &req).await?),
    ))
}

/// Sets a procedure aside; it stays in the record with the reason
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/visits/{visit_id}/procedures/{procedure_id}/remove", operation_id = "removeProcedure", tag = "clinical",
    params(("facility_id" = Uuid, Path), ("visit_id" = Uuid, Path), ("procedure_id" = Uuid, Path)), request_body = RemoveEntry,
    responses((status = 204), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody)))]
pub async fn remove_procedure(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, visit_id, id)): Path<(Uuid, Uuid, Uuid)>,
    Json(req): Json<RemoveEntry>,
) -> ApiResult<StatusCode> {
    uc::remove_procedure(
        &app,
        &meta,
        &a.principal,
        facility_id,
        visit_id,
        id,
        &req.reason,
    )
    .await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Replaces the draft prescription of the visit
#[utoipa::path(put, path = "/api/v1/facilities/{facility_id}/visits/{visit_id}/prescription", operation_id = "savePrescription", tag = "clinical",
    params(("facility_id" = Uuid, Path), ("visit_id" = Uuid, Path)), request_body = PrescriptionInput,
    responses((status = 200, body = Prescription), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn save_prescription(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, visit_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<PrescriptionInput>,
) -> ApiResult<Json<Prescription>> {
    Ok(Json(
        uc::save_prescription(&app, &meta, &a.principal, facility_id, visit_id, &req).await?,
    ))
}

/// Sends the draft prescription of an inpatient to the pharmacy now
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/visits/{visit_id}/prescription/submit", operation_id = "submitPrescription", tag = "clinical",
    params(("facility_id" = Uuid, Path), ("visit_id" = Uuid, Path)),
    responses((status = 200, body = Prescription), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn submit_prescription(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, visit_id)): Path<(Uuid, Uuid)>,
) -> ApiResult<Json<Prescription>> {
    Ok(Json(
        uc::submit_prescription(&app, &meta, &a.principal, facility_id, visit_id).await?,
    ))
}

#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/patients/{patient_id}/allergies", operation_id = "listAllergies", tag = "clinical",
    params(("facility_id" = Uuid, Path), ("patient_id" = Uuid, Path)),
    responses((status = 200, body = List<Allergy>), (status = 403, body = ErrorBody)))]
pub async fn list_allergies(
    State(app): State<App>,
    a: Auth,
    Path((facility_id, patient_id)): Path<(Uuid, Uuid)>,
) -> ApiResult<Json<List<Allergy>>> {
    Ok(Json(List {
        items: uc::list_allergies(&app, &a.principal, facility_id, patient_id).await?,
    }))
}

#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/patients/{patient_id}/allergies", operation_id = "addAllergy", tag = "clinical",
    params(("facility_id" = Uuid, Path), ("patient_id" = Uuid, Path)), request_body = AllergyInput,
    responses((status = 201, body = Allergy), (status = 404, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn add_allergy(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, patient_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<AllergyInput>,
) -> ApiResult<(StatusCode, Json<Allergy>)> {
    Ok((
        StatusCode::CREATED,
        Json(uc::add_allergy(&app, &meta, &a.principal, facility_id, patient_id, &req).await?),
    ))
}

/// Sets an allergy aside (recorded by mistake); it stays in the record
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/patients/{patient_id}/allergies/{allergy_id}/remove", operation_id = "removeAllergy", tag = "clinical",
    params(("facility_id" = Uuid, Path), ("patient_id" = Uuid, Path), ("allergy_id" = Uuid, Path)), request_body = RemoveEntry,
    responses((status = 204), (status = 404, body = ErrorBody)))]
pub async fn remove_allergy(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, patient_id, id)): Path<(Uuid, Uuid, Uuid)>,
    Json(req): Json<RemoveEntry>,
) -> ApiResult<StatusCode> {
    uc::remove_allergy(
        &app,
        &meta,
        &a.principal,
        facility_id,
        patient_id,
        id,
        &req.reason,
    )
    .await?;
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/drugs", operation_id = "listDrugs", tag = "pharmacy",
    params(("facility_id" = Uuid, Path), DrugQuery),
    responses((status = 200, body = List<Drug>), (status = 403, body = ErrorBody)))]
pub async fn list_drugs(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Query(q): Query<DrugQuery>,
) -> ApiResult<Json<List<Drug>>> {
    Ok(Json(List {
        items: pharmacy::list(&app, &a.principal, facility_id, &q).await?,
    }))
}

#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/drugs", operation_id = "createDrug", tag = "pharmacy",
    params(("facility_id" = Uuid, Path)), request_body = DrugInput,
    responses((status = 201, body = Drug), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn create_drug(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Json(req): Json<DrugInput>,
) -> ApiResult<(StatusCode, Json<Drug>)> {
    Ok((
        StatusCode::CREATED,
        Json(pharmacy::create(&app, &meta, &a.principal, facility_id, &req).await?),
    ))
}

#[utoipa::path(put, path = "/api/v1/facilities/{facility_id}/drugs/{drug_id}", operation_id = "updateDrug", tag = "pharmacy",
    params(("facility_id" = Uuid, Path), ("drug_id" = Uuid, Path)), request_body = DrugInput,
    responses((status = 200, body = Drug), (status = 404, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn update_drug(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, drug_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<DrugInput>,
) -> ApiResult<Json<Drug>> {
    Ok(Json(
        pharmacy::update(&app, &meta, &a.principal, facility_id, drug_id, &req).await?,
    ))
}
