// SPDX-License-Identifier: AGPL-3.0-or-later
use crate::error::{ApiResult, ErrorBody};
use crate::extract::Auth;
use axum::extract::{Query, State};
use axum::routing::get;
use axum::{Json, Router};
use rosela_app::App;
use rosela_app::dto::{Icd10Code, List};
use rosela_app::usecase::terminology;
use serde::Deserialize;
use utoipa::IntoParams;

pub fn routes() -> Router<App> {
    Router::new()
        .route("/terminology/icd10", get(search_icd10))
        .route("/terminology/icd9cm", get(search_icd9cm))
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct SearchQuery {
    /// Code prefix (`J06`) or words from the description; at least 2 characters.
    pub q: String,
    pub limit: Option<i64>,
}

#[utoipa::path(get, path = "/api/v1/terminology/icd10", operation_id = "searchIcd10", tag = "terminology", params(SearchQuery),
    responses((status = 200, body = List<Icd10Code>), (status = 422, body = ErrorBody)))]
pub async fn search_icd10(
    State(app): State<App>,
    a: Auth,
    Query(q): Query<SearchQuery>,
) -> ApiResult<Json<List<Icd10Code>>> {
    Ok(Json(List {
        items: terminology::search_icd10(&app, &a.principal, &q.q, q.limit).await?,
    }))
}

/// Searches ICD-9-CM procedure codes
#[utoipa::path(get, path = "/api/v1/terminology/icd9cm", operation_id = "searchIcd9cm", tag = "terminology", params(SearchQuery),
    responses((status = 200, body = List<Icd10Code>), (status = 422, body = ErrorBody)))]
pub async fn search_icd9cm(
    State(app): State<App>,
    a: Auth,
    Query(q): Query<SearchQuery>,
) -> ApiResult<Json<List<Icd10Code>>> {
    Ok(Json(List {
        items: terminology::search_icd9cm(&app, &a.principal, &q.q, q.limit).await?,
    }))
}
