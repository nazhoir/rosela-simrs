// SPDX-License-Identifier: AGPL-3.0-or-later
//! Building work in the facility.

use crate::error::{ApiResult, ErrorBody};
use crate::extract::{Auth, Meta};
use axum::extract::{Path, State};
use axum::routing::{get, put};
use axum::{Json, Router};
use http::StatusCode;
use rosela_app::App;
use rosela_app::dto::{List, Project, ProjectInput};
use rosela_app::usecase::project as uc;
use uuid::Uuid;

pub fn routes() -> Router<App> {
    Router::new()
        .route(
            "/facilities/{facility_id}/quality/projects",
            get(projects).post(create_project),
        )
        .route(
            "/facilities/{facility_id}/quality/projects/{project_id}",
            put(update_project),
        )
}

/// Building work, with where each project stands
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/quality/projects", operation_id = "listProjects", tag = "quality",
    params(("facility_id" = Uuid, Path)),
    responses((status = 200, body = List<Project>), (status = 403, body = ErrorBody)))]
pub async fn projects(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
) -> ApiResult<Json<List<Project>>> {
    Ok(Json(List {
        items: uc::projects(&app, &a.principal, facility_id).await?,
    }))
}

/// Adds a project
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/quality/projects", operation_id = "createProject", tag = "quality",
    params(("facility_id" = Uuid, Path)), request_body = ProjectInput,
    responses((status = 201, body = Project), (status = 403, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn create_project(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Json(req): Json<ProjectInput>,
) -> ApiResult<(StatusCode, Json<Project>)> {
    Ok((
        StatusCode::CREATED,
        Json(uc::create_project(&app, &meta, &a.principal, facility_id, &req).await?),
    ))
}

/// Changes a project
#[utoipa::path(put, path = "/api/v1/facilities/{facility_id}/quality/projects/{project_id}", operation_id = "updateProject", tag = "quality",
    params(("facility_id" = Uuid, Path), ("project_id" = Uuid, Path)), request_body = ProjectInput,
    responses((status = 200, body = Project), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn update_project(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, project_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<ProjectInput>,
) -> ApiResult<Json<Project>> {
    Ok(Json(
        uc::update_project(&app, &meta, &a.principal, facility_id, project_id, &req).await?,
    ))
}
