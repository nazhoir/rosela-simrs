// SPDX-License-Identifier: AGPL-3.0-or-later
//! User accounts and roles of a facility, and the user's own password.

use crate::error::{ApiResult, ErrorBody};
use crate::extract::{Auth, Meta};
use axum::extract::{Path, State};
use axum::routing::{get, post, put};
use axum::{Json, Router};
use http::StatusCode;
use rosela_app::App;
use rosela_app::dto::{
    FacilityUser, List, NewUser, PasswordChange, PasswordReset, Permission, Role, RoleInput,
    UserUpdate,
};
use rosela_app::usecase::users as uc;
use uuid::Uuid;

pub fn routes() -> Router<App> {
    Router::new()
        .route("/permissions", get(permissions))
        .route("/auth/password", post(change_password))
        .route("/facilities/{facility_id}/users", get(list).post(create))
        .route("/facilities/{facility_id}/users/{user_id}", put(update))
        .route(
            "/facilities/{facility_id}/users/{user_id}/activate",
            post(activate),
        )
        .route(
            "/facilities/{facility_id}/users/{user_id}/deactivate",
            post(deactivate),
        )
        .route(
            "/facilities/{facility_id}/users/{user_id}/reset-password",
            post(reset_password),
        )
        .route(
            "/facilities/{facility_id}/roles",
            get(list_roles).post(create_role),
        )
        .route(
            "/facilities/{facility_id}/roles/{role_id}",
            put(update_role).delete(delete_role),
        )
}

#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/users", operation_id = "listUsers", tag = "users",
    params(("facility_id" = Uuid, Path)), responses((status = 200, body = List<FacilityUser>), (status = 403, body = ErrorBody)))]
pub async fn list(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
) -> ApiResult<Json<List<FacilityUser>>> {
    Ok(Json(List {
        items: uc::list_users(&app, &a.principal, facility_id).await?,
    }))
}

/// Creates an account with a temporary password and roles in this facility
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/users", operation_id = "createUser", tag = "users",
    params(("facility_id" = Uuid, Path)), request_body = NewUser,
    responses((status = 201, body = FacilityUser), (status = 403, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn create(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Json(req): Json<NewUser>,
) -> ApiResult<(StatusCode, Json<FacilityUser>)> {
    Ok((
        StatusCode::CREATED,
        Json(uc::create_user(&app, &meta, &a.principal, facility_id, &req).await?),
    ))
}

/// Changes the display name and the roles in this facility
///
/// Returns 204 when no role is left, because the account is then no longer
/// part of this facility.
#[utoipa::path(put, path = "/api/v1/facilities/{facility_id}/users/{user_id}", operation_id = "updateUser", tag = "users",
    params(("facility_id" = Uuid, Path), ("user_id" = Uuid, Path)), request_body = UserUpdate,
    responses((status = 200, body = FacilityUser), (status = 204), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody)))]
pub async fn update(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, user_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<UserUpdate>,
) -> ApiResult<axum::response::Response> {
    use axum::response::IntoResponse;
    Ok(
        match uc::update_user(&app, &meta, &a.principal, facility_id, user_id, &req).await? {
            Some(user) => Json(user).into_response(),
            None => StatusCode::NO_CONTENT.into_response(),
        },
    )
}

/// Lets the account sign in again
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/users/{user_id}/activate", operation_id = "activateUser", tag = "users",
    params(("facility_id" = Uuid, Path), ("user_id" = Uuid, Path)),
    responses((status = 200, body = FacilityUser), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody)))]
pub async fn activate(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, user_id)): Path<(Uuid, Uuid)>,
) -> ApiResult<Json<FacilityUser>> {
    Ok(Json(
        uc::set_active(&app, &meta, &a.principal, facility_id, user_id, true).await?,
    ))
}

/// Blocks sign-in and ends every session of the account
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/users/{user_id}/deactivate", operation_id = "deactivateUser", tag = "users",
    params(("facility_id" = Uuid, Path), ("user_id" = Uuid, Path)),
    responses((status = 200, body = FacilityUser), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody)))]
pub async fn deactivate(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, user_id)): Path<(Uuid, Uuid)>,
) -> ApiResult<Json<FacilityUser>> {
    Ok(Json(
        uc::set_active(&app, &meta, &a.principal, facility_id, user_id, false).await?,
    ))
}

/// Sets a temporary password and ends every session of the account
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/users/{user_id}/reset-password", operation_id = "resetUserPassword", tag = "users",
    params(("facility_id" = Uuid, Path), ("user_id" = Uuid, Path)), request_body = PasswordReset,
    responses((status = 204), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn reset_password(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, user_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<PasswordReset>,
) -> ApiResult<StatusCode> {
    uc::reset_password(&app, &meta, &a.principal, facility_id, user_id, &req).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/roles", operation_id = "listRoles", tag = "users",
    params(("facility_id" = Uuid, Path)), responses((status = 200, body = List<Role>), (status = 403, body = ErrorBody)))]
pub async fn list_roles(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
) -> ApiResult<Json<List<Role>>> {
    Ok(Json(List {
        items: uc::list_roles(&app, &a.principal, facility_id).await?,
    }))
}

#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/roles", operation_id = "createRole", tag = "users",
    params(("facility_id" = Uuid, Path)), request_body = RoleInput,
    responses((status = 201, body = Role), (status = 403, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn create_role(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Json(req): Json<RoleInput>,
) -> ApiResult<(StatusCode, Json<Role>)> {
    Ok((
        StatusCode::CREATED,
        Json(uc::create_role(&app, &meta, &a.principal, facility_id, &req).await?),
    ))
}

#[utoipa::path(put, path = "/api/v1/facilities/{facility_id}/roles/{role_id}", operation_id = "updateRole", tag = "users",
    params(("facility_id" = Uuid, Path), ("role_id" = Uuid, Path)), request_body = RoleInput,
    responses((status = 200, body = Role), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody)))]
pub async fn update_role(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, role_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<RoleInput>,
) -> ApiResult<Json<Role>> {
    Ok(Json(
        uc::update_role(&app, &meta, &a.principal, facility_id, role_id, &req).await?,
    ))
}

#[utoipa::path(delete, path = "/api/v1/facilities/{facility_id}/roles/{role_id}", operation_id = "deleteRole", tag = "users",
    params(("facility_id" = Uuid, Path), ("role_id" = Uuid, Path)),
    responses((status = 204), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody)))]
pub async fn delete_role(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, role_id)): Path<(Uuid, Uuid)>,
) -> ApiResult<StatusCode> {
    uc::delete_role(&app, &meta, &a.principal, facility_id, role_id).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// The permission catalogue
#[utoipa::path(get, path = "/api/v1/permissions", operation_id = "listPermissions", tag = "users",
    responses((status = 200, body = List<Permission>)))]
pub async fn permissions(State(app): State<App>, _a: Auth) -> ApiResult<Json<List<Permission>>> {
    Ok(Json(List {
        items: uc::list_permissions(&app).await?,
    }))
}

/// Changes the signed-in user's password; other sessions end
#[utoipa::path(post, path = "/api/v1/auth/password", operation_id = "changePassword", tag = "auth", request_body = PasswordChange,
    responses((status = 204), (status = 401, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn change_password(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Json(req): Json<PasswordChange>,
) -> ApiResult<StatusCode> {
    uc::change_own_password(&app, &meta, &a.session, &req).await?;
    Ok(StatusCode::NO_CONTENT)
}
