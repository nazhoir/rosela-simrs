// SPDX-License-Identifier: AGPL-3.0-or-later
//! Paper medical record folders.

use crate::error::{ApiResult, ErrorBody};
use crate::extract::{Auth, Meta};
use axum::extract::{Path, Query, State};
use axum::routing::{get, post, put};
use axum::{Json, Router};
use http::StatusCode;
use rosela_app::App;
use rosela_app::dto::{
    DisposedFolder, FilingPeriod, FolderDisposal, FolderDisposalInput, FolderLoan, FolderLoanInput,
    FolderLoanReturn, FolderMoveInput, FolderSummary, FoldersChanged, List, RecordCompleteness,
    RecordCompletenessQuery, RecordFolder, RecordFolderInput, RecordFolderQuery, RegisterFolders,
    RetentionSetting, RetireFolders, VisitFolder, VisitFolderQuery,
};
use rosela_app::usecase::filing as uc;
use uuid::Uuid;

pub fn routes() -> Router<App> {
    Router::new()
        .route(
            "/facilities/{facility_id}/paper-records/folders",
            get(folders),
        )
        .route(
            "/facilities/{facility_id}/paper-records/folders/{patient_id}",
            put(save_folder),
        )
        .route(
            "/facilities/{facility_id}/paper-records/folders/register",
            post(register_folders),
        )
        .route(
            "/facilities/{facility_id}/paper-records/folders/retire",
            post(retire_folders),
        )
        .route(
            "/facilities/{facility_id}/paper-records/visits",
            get(visits),
        )
        .route(
            "/facilities/{facility_id}/paper-records/visits/{visit_id}/moves",
            post(move_folder),
        )
        .route(
            "/facilities/{facility_id}/paper-records/visits/{visit_id}/moves/undo",
            post(undo_move),
        )
        .route(
            "/facilities/{facility_id}/paper-records/summary",
            get(summary),
        )
        .route(
            "/facilities/{facility_id}/paper-records/loans",
            get(loans).post(lend),
        )
        .route(
            "/facilities/{facility_id}/paper-records/loans/{loan_id}/return",
            post(take_back),
        )
        .route(
            "/facilities/{facility_id}/paper-records/retention",
            get(retention).put(save_retention),
        )
        .route(
            "/facilities/{facility_id}/paper-records/disposals",
            get(disposals).post(dispose),
        )
        .route(
            "/facilities/{facility_id}/paper-records/disposals/{disposal_id}/folders",
            get(disposed),
        )
        .route(
            "/facilities/{facility_id}/paper-records/completeness",
            get(completeness),
        )
}

/// Folders found by a word, or due for a step of retention
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/paper-records/folders", operation_id = "listRecordFolders", tag = "filing",
    params(("facility_id" = Uuid, Path), RecordFolderQuery),
    responses((status = 200, body = List<RecordFolder>), (status = 403, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn folders(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Query(q): Query<RecordFolderQuery>,
) -> ApiResult<Json<List<RecordFolder>>> {
    Ok(Json(List {
        items: uc::folders(&app, &a.principal, facility_id, &q).await?,
    }))
}

/// Says where the folder of a patient is kept
#[utoipa::path(put, path = "/api/v1/facilities/{facility_id}/paper-records/folders/{patient_id}", operation_id = "updateRecordFolder", tag = "filing",
    params(("facility_id" = Uuid, Path), ("patient_id" = Uuid, Path)), request_body = RecordFolderInput,
    responses((status = 200, body = RecordFolder), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn save_folder(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, patient_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<RecordFolderInput>,
) -> ApiResult<Json<RecordFolder>> {
    Ok(Json(
        uc::save_folder(&app, &meta, &a.principal, facility_id, patient_id, &req).await?,
    ))
}

/// Registers a folder for every patient who has none
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/paper-records/folders/register", operation_id = "registerRecordFolders", tag = "filing",
    params(("facility_id" = Uuid, Path)), request_body = RegisterFolders,
    responses((status = 200, body = FoldersChanged), (status = 403, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn register_folders(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Json(req): Json<RegisterFolders>,
) -> ApiResult<Json<FoldersChanged>> {
    Ok(Json(
        uc::register_folders(&app, &meta, &a.principal, facility_id, &req).await?,
    ))
}

/// Takes folders off the active shelves
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/paper-records/folders/retire", operation_id = "retireRecordFolders", tag = "filing",
    params(("facility_id" = Uuid, Path)), request_body = RetireFolders,
    responses((status = 200, body = FoldersChanged), (status = 403, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn retire_folders(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Json(req): Json<RetireFolders>,
) -> ApiResult<Json<FoldersChanged>> {
    Ok(Json(
        uc::retire_folders(&app, &meta, &a.principal, facility_id, &req).await?,
    ))
}

/// Visits of a day or period, and where the folder is
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/paper-records/visits", operation_id = "listVisitFolders", tag = "filing",
    params(("facility_id" = Uuid, Path), VisitFolderQuery),
    responses((status = 200, body = List<VisitFolder>), (status = 403, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn visits(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Query(q): Query<VisitFolderQuery>,
) -> ApiResult<Json<List<VisitFolder>>> {
    Ok(Json(List {
        items: uc::visits(&app, &a.principal, facility_id, &q).await?,
    }))
}

/// Records where the folder went for a visit
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/paper-records/visits/{visit_id}/moves", operation_id = "moveRecordFolder", tag = "filing",
    params(("facility_id" = Uuid, Path), ("visit_id" = Uuid, Path)), request_body = FolderMoveInput,
    responses((status = 200, body = VisitFolder), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn move_folder(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, visit_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<FolderMoveInput>,
) -> ApiResult<Json<VisitFolder>> {
    Ok(Json(
        uc::move_folder(&app, &meta, &a.principal, facility_id, visit_id, &req).await?,
    ))
}

/// Takes back the latest move of a visit
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/paper-records/visits/{visit_id}/moves/undo", operation_id = "undoRecordFolderMove", tag = "filing",
    params(("facility_id" = Uuid, Path), ("visit_id" = Uuid, Path)),
    responses((status = 200, body = VisitFolder), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody)))]
pub async fn undo_move(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, visit_id)): Path<(Uuid, Uuid)>,
) -> ApiResult<Json<VisitFolder>> {
    Ok(Json(
        uc::undo_move(&app, &meta, &a.principal, facility_id, visit_id).await?,
    ))
}

/// What happened to the folders of a period, by clinic
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/paper-records/summary", operation_id = "summarizeRecordFolders", tag = "filing",
    params(("facility_id" = Uuid, Path), FilingPeriod),
    responses((status = 200, body = List<FolderSummary>), (status = 403, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn summary(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Query(q): Query<FilingPeriod>,
) -> ApiResult<Json<List<FolderSummary>>> {
    Ok(Json(List {
        items: uc::summary(&app, &a.principal, facility_id, &q).await?,
    }))
}

/// Open loans, or those that began in a period
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/paper-records/loans", operation_id = "listFolderLoans", tag = "filing",
    params(("facility_id" = Uuid, Path), FilingPeriod),
    responses((status = 200, body = List<FolderLoan>), (status = 403, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn loans(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Query(q): Query<FilingPeriod>,
) -> ApiResult<Json<List<FolderLoan>>> {
    Ok(Json(List {
        items: uc::loans(&app, &a.principal, facility_id, &q).await?,
    }))
}

/// Lends a folder
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/paper-records/loans", operation_id = "createFolderLoan", tag = "filing",
    params(("facility_id" = Uuid, Path)), request_body = FolderLoanInput,
    responses((status = 201, body = FolderLoan), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn lend(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Json(req): Json<FolderLoanInput>,
) -> ApiResult<(StatusCode, Json<FolderLoan>)> {
    Ok((
        StatusCode::CREATED,
        Json(uc::lend(&app, &meta, &a.principal, facility_id, &req).await?),
    ))
}

/// Takes back a folder that was lent
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/paper-records/loans/{loan_id}/return", operation_id = "returnFolderLoan", tag = "filing",
    params(("facility_id" = Uuid, Path), ("loan_id" = Uuid, Path)), request_body = FolderLoanReturn,
    responses((status = 200, body = FolderLoan), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn take_back(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, loan_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<FolderLoanReturn>,
) -> ApiResult<Json<FolderLoan>> {
    Ok(Json(
        uc::take_back(&app, &meta, &a.principal, facility_id, loan_id, &req).await?,
    ))
}

/// How long folders are kept
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/paper-records/retention", operation_id = "getFolderRetention", tag = "filing",
    params(("facility_id" = Uuid, Path)),
    responses((status = 200, body = RetentionSetting), (status = 403, body = ErrorBody)))]
pub async fn retention(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
) -> ApiResult<Json<RetentionSetting>> {
    Ok(Json(uc::retention(&app, &a.principal, facility_id).await?))
}

/// Sets how long folders are kept
#[utoipa::path(put, path = "/api/v1/facilities/{facility_id}/paper-records/retention", operation_id = "updateFolderRetention", tag = "filing",
    params(("facility_id" = Uuid, Path)), request_body = RetentionSetting,
    responses((status = 200, body = RetentionSetting), (status = 403, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn save_retention(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Json(req): Json<RetentionSetting>,
) -> ApiResult<Json<RetentionSetting>> {
    Ok(Json(
        uc::save_retention(&app, &meta, &a.principal, facility_id, &req).await?,
    ))
}

/// Minutes of folders destroyed
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/paper-records/disposals", operation_id = "listFolderDisposals", tag = "filing",
    params(("facility_id" = Uuid, Path)),
    responses((status = 200, body = List<FolderDisposal>), (status = 403, body = ErrorBody)))]
pub async fn disposals(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
) -> ApiResult<Json<List<FolderDisposal>>> {
    Ok(Json(List {
        items: uc::disposals(&app, &a.principal, facility_id).await?,
    }))
}

/// Records that folders were destroyed
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/paper-records/disposals", operation_id = "createFolderDisposal", tag = "filing",
    params(("facility_id" = Uuid, Path)), request_body = FolderDisposalInput,
    responses((status = 201, body = FolderDisposal), (status = 403, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn dispose(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Json(req): Json<FolderDisposalInput>,
) -> ApiResult<(StatusCode, Json<FolderDisposal>)> {
    Ok((
        StatusCode::CREATED,
        Json(uc::dispose(&app, &meta, &a.principal, facility_id, &req).await?),
    ))
}

/// The folders destroyed under some minutes
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/paper-records/disposals/{disposal_id}/folders", operation_id = "listDisposedFolders", tag = "filing",
    params(("facility_id" = Uuid, Path), ("disposal_id" = Uuid, Path)),
    responses((status = 200, body = List<DisposedFolder>), (status = 403, body = ErrorBody)))]
pub async fn disposed(
    State(app): State<App>,
    a: Auth,
    Path((facility_id, disposal_id)): Path<(Uuid, Uuid)>,
) -> ApiResult<Json<List<DisposedFolder>>> {
    Ok(Json(List {
        items: uc::disposed(&app, &a.principal, facility_id, disposal_id).await?,
    }))
}

/// Which parts of the record each visit has
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/paper-records/completeness", operation_id = "listRecordCompleteness", tag = "filing",
    params(("facility_id" = Uuid, Path), RecordCompletenessQuery),
    responses((status = 200, body = List<RecordCompleteness>), (status = 403, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn completeness(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Query(q): Query<RecordCompletenessQuery>,
) -> ApiResult<Json<List<RecordCompleteness>>> {
    Ok(Json(List {
        items: uc::completeness(&app, &a.principal, facility_id, &q).await?,
    }))
}
