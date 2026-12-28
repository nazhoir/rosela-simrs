// SPDX-License-Identifier: AGPL-3.0-or-later
use crate::dto::Icd10Code;
use crate::{App, AppError, AppResult};
use rosela_auth::authz::Principal;
use rosela_db::repo::terminology;
use rosela_domain::permission::codes;

/// The trimmed search text, for users who may read the code lists.
fn checked_query<'a>(p: &Principal, query: &'a str) -> AppResult<&'a str> {
    p.require_anywhere(codes::TERMINOLOGY_READ)?;
    let q = query.trim();
    if q.chars().count() < 2 {
        return Err(AppError::invalid("q", "terminology.query_too_short"));
    }
    Ok(q)
}

fn page_size(limit: Option<i64>) -> i64 {
    limit.unwrap_or(20).clamp(1, 100)
}

fn code_dto(r: terminology::Icd10Row) -> Icd10Code {
    Icd10Code {
        code: r.code,
        display: r.display,
    }
}

pub async fn search_icd10(
    app: &App,
    p: &Principal,
    query: &str,
    limit: Option<i64>,
) -> AppResult<Vec<Icd10Code>> {
    let q = checked_query(p, query)?;
    let mut conn = app.db.acquire().await.map_err(AppError::from)?;
    let rows = terminology::search_icd10(&mut conn, q, page_size(limit)).await?;
    Ok(rows.into_iter().map(code_dto).collect())
}

/// Imports ICD-10 rows and makes `version` the active version.
pub async fn import_icd10(app: &App, version: &str, rows: &[(String, String)]) -> AppResult<u64> {
    let mut tx = app.db.begin().await.map_err(AppError::from)?;
    let mut total = 0;
    for chunk in rows.chunks(5_000) {
        total += terminology::upsert_icd10(&mut tx, version, chunk).await?;
    }
    terminology::set_active_version(&mut tx, "icd10", version).await?;
    tx.commit().await?;
    Ok(total)
}

pub async fn search_icd9cm(
    app: &App,
    p: &Principal,
    query: &str,
    limit: Option<i64>,
) -> AppResult<Vec<Icd10Code>> {
    let q = checked_query(p, query)?;
    let mut conn = app.db.acquire().await.map_err(AppError::from)?;
    let rows = terminology::search_icd9cm(&mut conn, q, page_size(limit)).await?;
    Ok(rows.into_iter().map(code_dto).collect())
}

/// Imports ICD-9-CM rows and makes `version` the active version.
pub async fn import_icd9cm(app: &App, version: &str, rows: &[(String, String)]) -> AppResult<u64> {
    let mut tx = app.db.begin().await.map_err(AppError::from)?;
    let mut total = 0;
    for chunk in rows.chunks(5_000) {
        total += terminology::upsert_icd9cm(&mut tx, version, chunk).await?;
    }
    terminology::set_active_version(&mut tx, "icd9cm", version).await?;
    tx.commit().await?;
    Ok(total)
}
