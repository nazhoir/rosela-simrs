// SPDX-License-Identifier: AGPL-3.0-or-later
//! Nutrition: diets, diet orders, the meal list, trays and intake,
//! malnutrition screening and nutrition care notes.

use crate::error::{ApiResult, ErrorBody};
use crate::extract::{Auth, Meta};
use axum::extract::{Path, Query, State};
use axum::routing::{get, post, put};
use axum::{Json, Router};
use http::StatusCode;
use rosela_app::App;
use rosela_app::dto::{
    CareNoteInput, Diet, DietInput, DietOrderInput, IntakeInput, List, MealListEntry,
    MealListQuery, MealTime, MealTimesInput, NutritionRecord, ScreeningInput, ServeInput,
};
use rosela_app::usecase::nutrition as uc;
use uuid::Uuid;

pub fn routes() -> Router<App> {
    Router::new()
        .route(
            "/facilities/{facility_id}/nutrition/meal-times",
            get(meal_times).put(set_meal_times),
        )
        .route(
            "/facilities/{facility_id}/nutrition/diets",
            get(list_diets).post(create_diet),
        )
        .route(
            "/facilities/{facility_id}/nutrition/diets/{diet_id}",
            put(update_diet),
        )
        .route(
            "/facilities/{facility_id}/nutrition/meal-list",
            get(meal_list),
        )
        .route(
            "/facilities/{facility_id}/visits/{visit_id}/nutrition",
            get(record),
        )
        .route(
            "/facilities/{facility_id}/visits/{visit_id}/nutrition/diet-orders",
            post(order),
        )
        .route(
            "/facilities/{facility_id}/visits/{visit_id}/nutrition/screenings",
            post(screen),
        )
        .route(
            "/facilities/{facility_id}/visits/{visit_id}/nutrition/care-notes",
            post(care_note),
        )
        .route(
            "/facilities/{facility_id}/visits/{visit_id}/nutrition/meals",
            post(serve),
        )
        .route(
            "/facilities/{facility_id}/visits/{visit_id}/nutrition/intake",
            post(intake),
        )
}

#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/nutrition/diets", operation_id = "listDiets", tag = "nutrition",
    params(("facility_id" = Uuid, Path)),
    responses((status = 200, body = List<Diet>), (status = 403, body = ErrorBody)))]
pub async fn list_diets(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
) -> ApiResult<Json<List<Diet>>> {
    Ok(Json(List {
        items: uc::diets(&app, &a.principal, facility_id).await?,
    }))
}

#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/nutrition/diets", operation_id = "createDiet", tag = "nutrition",
    params(("facility_id" = Uuid, Path)), request_body = DietInput,
    responses((status = 201, body = Diet), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn create_diet(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Json(req): Json<DietInput>,
) -> ApiResult<(StatusCode, Json<Diet>)> {
    Ok((
        StatusCode::CREATED,
        Json(uc::create_diet(&app, &meta, &a.principal, facility_id, &req).await?),
    ))
}

#[utoipa::path(put, path = "/api/v1/facilities/{facility_id}/nutrition/diets/{diet_id}", operation_id = "updateDiet", tag = "nutrition",
    params(("facility_id" = Uuid, Path), ("diet_id" = Uuid, Path)), request_body = DietInput,
    responses((status = 200, body = Diet), (status = 404, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn update_diet(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, id)): Path<(Uuid, Uuid)>,
    Json(req): Json<DietInput>,
) -> ApiResult<Json<Diet>> {
    Ok(Json(
        uc::update_diet(&app, &meta, &a.principal, facility_id, id, &req).await?,
    ))
}

/// The patients in a bed on a day with the diet in force for one meal
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/nutrition/meal-list", operation_id = "mealList", tag = "nutrition",
    params(("facility_id" = Uuid, Path), MealListQuery),
    responses((status = 200, body = List<MealListEntry>), (status = 403, body = ErrorBody)))]
pub async fn meal_list(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Query(q): Query<MealListQuery>,
) -> ApiResult<Json<List<MealListEntry>>> {
    Ok(Json(List {
        items: uc::meal_list(&app, &a.principal, facility_id, &q).await?,
    }))
}

#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/visits/{visit_id}/nutrition", operation_id = "getNutritionRecord", tag = "nutrition",
    params(("facility_id" = Uuid, Path), ("visit_id" = Uuid, Path)),
    responses((status = 200, body = NutritionRecord), (status = 404, body = ErrorBody)))]
pub async fn record(
    State(app): State<App>,
    a: Auth,
    Path((facility_id, visit_id)): Path<(Uuid, Uuid)>,
) -> ApiResult<Json<NutritionRecord>> {
    Ok(Json(
        uc::record(&app, &a.principal, facility_id, visit_id).await?,
    ))
}

#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/visits/{visit_id}/nutrition/diet-orders", operation_id = "orderDiet", tag = "nutrition",
    params(("facility_id" = Uuid, Path), ("visit_id" = Uuid, Path)), request_body = DietOrderInput,
    responses((status = 200, body = NutritionRecord), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn order(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, visit_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<DietOrderInput>,
) -> ApiResult<Json<NutritionRecord>> {
    Ok(Json(
        uc::order(&app, &meta, &a.principal, facility_id, visit_id, &req).await?,
    ))
}

/// Screens the patient with the Malnutrition Screening Tool (MST)
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/visits/{visit_id}/nutrition/screenings", operation_id = "screenNutrition", tag = "nutrition",
    params(("facility_id" = Uuid, Path), ("visit_id" = Uuid, Path)), request_body = ScreeningInput,
    responses((status = 200, body = NutritionRecord), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn screen(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, visit_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<ScreeningInput>,
) -> ApiResult<Json<NutritionRecord>> {
    Ok(Json(
        uc::screen(&app, &meta, &a.principal, facility_id, visit_id, &req).await?,
    ))
}

#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/visits/{visit_id}/nutrition/care-notes", operation_id = "writeNutritionCareNote", tag = "nutrition",
    params(("facility_id" = Uuid, Path), ("visit_id" = Uuid, Path)), request_body = CareNoteInput,
    responses((status = 200, body = NutritionRecord), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn care_note(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, visit_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<CareNoteInput>,
) -> ApiResult<Json<NutritionRecord>> {
    Ok(Json(
        uc::write_care_note(&app, &meta, &a.principal, facility_id, visit_id, &req).await?,
    ))
}

/// Records the tray of a meal as served, refused or not served
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/visits/{visit_id}/nutrition/meals", operation_id = "serveMeal", tag = "nutrition",
    params(("facility_id" = Uuid, Path), ("visit_id" = Uuid, Path)), request_body = ServeInput,
    responses((status = 200, body = NutritionRecord), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn serve(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, visit_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<ServeInput>,
) -> ApiResult<Json<NutritionRecord>> {
    Ok(Json(
        uc::serve(&app, &meta, &a.principal, facility_id, visit_id, &req).await?,
    ))
}

/// Records how much of a served tray was eaten
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/visits/{visit_id}/nutrition/intake", operation_id = "recordMealIntake", tag = "nutrition",
    params(("facility_id" = Uuid, Path), ("visit_id" = Uuid, Path)), request_body = IntakeInput,
    responses((status = 200, body = NutritionRecord), (status = 409, body = ErrorBody)))]
pub async fn intake(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, visit_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<IntakeInput>,
) -> ApiResult<Json<NutritionRecord>> {
    Ok(Json(
        uc::intake(&app, &meta, &a.principal, facility_id, visit_id, &req).await?,
    ))
}

/// When the kitchen serves each meal
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/nutrition/meal-times", operation_id = "listMealTimes", tag = "nutrition",
    params(("facility_id" = Uuid, Path)),
    responses((status = 200, body = List<MealTime>), (status = 403, body = ErrorBody)))]
pub async fn meal_times(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
) -> ApiResult<Json<List<MealTime>>> {
    Ok(Json(List {
        items: uc::meal_times(&app, &a.principal, facility_id).await?,
    }))
}

/// Sets when the kitchen serves
#[utoipa::path(put, path = "/api/v1/facilities/{facility_id}/nutrition/meal-times", operation_id = "setMealTimes", tag = "nutrition",
    params(("facility_id" = Uuid, Path)), request_body = MealTimesInput,
    responses((status = 200, body = List<MealTime>), (status = 403, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn set_meal_times(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Json(input): Json<MealTimesInput>,
) -> ApiResult<Json<List<MealTime>>> {
    Ok(Json(List {
        items: uc::set_meal_times(&app, &meta, &a.principal, facility_id, &input).await?,
    }))
}
