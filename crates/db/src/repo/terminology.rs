// SPDX-License-Identifier: AGPL-3.0-or-later
//! Clinical code systems.

use sqlx::PgConnection;

#[derive(Debug, Clone)]
pub struct Icd10Row {
    pub code: String,
    pub display: String,
}

pub async fn upsert_icd10(
    c: &mut PgConnection,
    version: &str,
    rows: &[(String, String)],
) -> sqlx::Result<u64> {
    let codes: Vec<String> = rows.iter().map(|r| r.0.clone()).collect();
    let displays: Vec<String> = rows.iter().map(|r| r.1.clone()).collect();
    let res = sqlx::query!(
        "INSERT INTO terminology.icd10 (version, code, display)
         SELECT $1, * FROM UNNEST($2::text[], $3::text[])
         ON CONFLICT (version, code) DO UPDATE SET display = EXCLUDED.display",
        version,
        &codes,
        &displays
    )
    .execute(c)
    .await?;
    Ok(res.rows_affected())
}

pub async fn set_active_version(
    c: &mut PgConnection,
    system: &str,
    version: &str,
) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO terminology.active_version (system, version) VALUES ($1, $2)
         ON CONFLICT (system) DO UPDATE SET version = EXCLUDED.version",
        system,
        version
    )
    .execute(c)
    .await?;
    Ok(())
}

/// Searches the active ICD-10 version by code prefix or display text.
pub async fn search_icd10(
    c: &mut PgConnection,
    query: &str,
    limit: i64,
) -> sqlx::Result<Vec<Icd10Row>> {
    sqlx::query_as!(
        Icd10Row,
        "SELECT i.code, i.display
         FROM terminology.icd10 i
         JOIN terminology.active_version v ON v.system = 'icd10' AND v.version = i.version
         WHERE i.code LIKE upper($1) || '%' OR i.display ILIKE '%' || $1 || '%'
         ORDER BY (i.code LIKE upper($1) || '%') DESC, i.code
         LIMIT $2",
        query,
        limit
    )
    .fetch_all(c)
    .await
}

pub async fn upsert_icd9cm(
    c: &mut PgConnection,
    version: &str,
    rows: &[(String, String)],
) -> sqlx::Result<u64> {
    let codes: Vec<String> = rows.iter().map(|r| r.0.clone()).collect();
    let displays: Vec<String> = rows.iter().map(|r| r.1.clone()).collect();
    let res = sqlx::query!(
        "INSERT INTO terminology.icd9cm (version, code, display)
         SELECT $1, * FROM UNNEST($2::text[], $3::text[])
         ON CONFLICT (version, code) DO UPDATE SET display = EXCLUDED.display",
        version,
        &codes,
        &displays
    )
    .execute(c)
    .await?;
    Ok(res.rows_affected())
}

/// Searches the active ICD-9-CM version by code prefix or display text.
pub async fn search_icd9cm(
    c: &mut PgConnection,
    query: &str,
    limit: i64,
) -> sqlx::Result<Vec<Icd10Row>> {
    sqlx::query_as!(
        Icd10Row,
        "SELECT i.code, i.display
         FROM terminology.icd9cm i
         JOIN terminology.active_version v ON v.system = 'icd9cm' AND v.version = i.version
         WHERE i.code LIKE $1 || '%' OR i.display ILIKE '%' || $1 || '%'
         ORDER BY (i.code LIKE $1 || '%') DESC, i.code
         LIMIT $2",
        query,
        limit
    )
    .fetch_all(c)
    .await
}

/// A code of the active version: (version, display).
pub struct CodeLookup {
    pub version: String,
    pub display: String,
}

pub async fn find_icd10(c: &mut PgConnection, code: &str) -> sqlx::Result<Option<CodeLookup>> {
    sqlx::query_as!(
        CodeLookup,
        "SELECT i.version, i.display FROM terminology.icd10 i
         JOIN terminology.active_version v ON v.system = 'icd10' AND v.version = i.version
         WHERE i.code = $1",
        code
    )
    .fetch_optional(c)
    .await
}

pub async fn find_icd9cm(c: &mut PgConnection, code: &str) -> sqlx::Result<Option<CodeLookup>> {
    sqlx::query_as!(
        CodeLookup,
        "SELECT i.version, i.display FROM terminology.icd9cm i
         JOIN terminology.active_version v ON v.system = 'icd9cm' AND v.version = i.version
         WHERE i.code = $1",
        code
    )
    .fetch_optional(c)
    .await
}
