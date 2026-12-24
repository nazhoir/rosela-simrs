// SPDX-License-Identifier: AGPL-3.0-or-later
//! The Rosela-SIMRS project's registry. Installations send it, only after a
//! facility admin opted in: a daily update check, the facility's public
//! facts, and monthly statistics in coarse ranges. It is run by the project,
//! never installed at a hospital.
//!
//! It stores no IP address (nothing here reads the peer address, and the
//! request log has none), keeps days instead of times, and deletes
//! installations that have been silent for 12 months.

use axum::extract::{DefaultBodyLimit, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use rosela_telemetry::{
    BasicStatsPayload, FacilityRegistrationPayload, SCHEMA_VERSION, UpdateAnswer,
    UpdateCheckPayload,
};
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use uuid::Uuid;

pub static MIGRATOR: sqlx::migrate::Migrator = sqlx::migrate!("./migrations");

/// How long an installation may stay silent before it is deleted.
pub const RETENTION_MONTHS: i32 = 12;

/// What the update check answers. Set by whoever publishes a release.
#[derive(Debug, Clone)]
pub struct Release {
    pub latest_version: String,
    pub release_url: Option<String>,
    pub security: bool,
}

impl Release {
    /// From `REGISTRY_LATEST_VERSION`, `REGISTRY_RELEASE_URL` and
    /// `REGISTRY_SECURITY_RELEASE`; the version of this build by default.
    pub fn from_env() -> Self {
        Self {
            latest_version: std::env::var("REGISTRY_LATEST_VERSION")
                .unwrap_or_else(|_| env!("CARGO_PKG_VERSION").to_owned()),
            release_url: std::env::var("REGISTRY_RELEASE_URL")
                .ok()
                .filter(|u| !u.is_empty()),
            security: std::env::var("REGISTRY_SECURITY_RELEASE")
                .is_ok_and(|v| matches!(v.as_str(), "1" | "true" | "yes")),
        }
    }
}

#[derive(Clone)]
pub struct Registry {
    pub db: PgPool,
    pub release: Release,
}

/// Errors as `{"error": "<code>"}`, without detail for the sender.
pub struct Error(StatusCode, &'static str);

impl IntoResponse for Error {
    fn into_response(self) -> Response {
        (self.0, Json(serde_json::json!({ "error": self.1 }))).into_response()
    }
}

impl From<sqlx::Error> for Error {
    fn from(e: sqlx::Error) -> Self {
        tracing::error!(error = %e, "database error");
        Error(StatusCode::INTERNAL_SERVER_ERROR, "internal")
    }
}

type Result<T> = std::result::Result<T, Error>;

fn check_version(v: u32) -> Result<()> {
    if v == SCHEMA_VERSION {
        Ok(())
    } else {
        Err(Error(StatusCode::UNPROCESSABLE_ENTITY, "schema_version"))
    }
}

fn short(field: &'static str, value: &str, max: usize) -> Result<()> {
    if value.trim().is_empty() || value.chars().count() > max {
        Err(Error(StatusCode::UNPROCESSABLE_ENTITY, field))
    } else {
        Ok(())
    }
}

fn optional(field: &'static str, value: Option<&str>, max: usize) -> Result<()> {
    match value {
        Some(v) if v.chars().count() > max => Err(Error(StatusCode::UNPROCESSABLE_ENTITY, field)),
        _ => Ok(()),
    }
}

async fn seen(db: &PgPool, installation: Uuid, version: &str, os: Option<&str>) -> Result<()> {
    sqlx::query(
        "INSERT INTO registry.installation (installation_id, rosela_version, os)
         VALUES ($1, $2, $3)
         ON CONFLICT (installation_id) DO UPDATE SET rosela_version = $2,
                os = coalesce($3, registry.installation.os), last_seen = current_date",
    )
    .bind(installation)
    .bind(version)
    .bind(os)
    .execute(db)
    .await?;
    Ok(())
}

async fn touch(db: &PgPool, installation: Uuid) -> Result<()> {
    sqlx::query(
        "INSERT INTO registry.installation (installation_id, rosela_version)
         VALUES ($1, 'unknown')
         ON CONFLICT (installation_id) DO UPDATE SET last_seen = current_date",
    )
    .bind(installation)
    .execute(db)
    .await?;
    Ok(())
}

async fn update_check(
    State(r): State<Registry>,
    Json(p): Json<UpdateCheckPayload>,
) -> Result<Json<UpdateAnswer>> {
    check_version(p.schema_version)?;
    short("rosela_version", &p.rosela_version, 40)?;
    short("os", &p.os, 40)?;
    seen(&r.db, p.installation_id, &p.rosela_version, Some(&p.os)).await?;
    Ok(Json(UpdateAnswer {
        latest_version: r.release.latest_version.clone(),
        release_url: r.release.release_url.clone(),
        security: r.release.security,
    }))
}

async fn register(
    State(r): State<Registry>,
    Json(p): Json<FacilityRegistrationPayload>,
) -> Result<StatusCode> {
    check_version(p.schema_version)?;
    short("facility_name", &p.facility_name, 200)?;
    short("facility_kind", &p.facility_kind, 40)?;
    optional("regency", p.regency.as_deref(), 100)?;
    optional("province", p.province.as_deref(), 100)?;
    optional("contact_email", p.contact_email.as_deref(), 200)?;
    touch(&r.db, p.installation_id).await?;
    sqlx::query(
        "INSERT INTO registry.facility (installation_id, facility_ref, name, kind, regency,
                province, contact_email, public_listing)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
         ON CONFLICT (installation_id, facility_ref) DO UPDATE SET name = $3, kind = $4,
                regency = $5, province = $6, contact_email = $7, public_listing = $8,
                updated_on = current_date",
    )
    .bind(p.installation_id)
    .bind(p.facility_ref)
    .bind(p.facility_name.trim())
    .bind(&p.facility_kind)
    .bind(&p.regency)
    .bind(&p.province)
    .bind(&p.contact_email)
    .bind(p.public_listing)
    .execute(&r.db)
    .await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Withdrawal {
    pub schema_version: u32,
    pub installation_id: Uuid,
    pub facility_ref: Uuid,
}

/// A facility turned registration off: it and its statistics are deleted.
async fn withdraw(State(r): State<Registry>, Json(p): Json<Withdrawal>) -> Result<StatusCode> {
    check_version(p.schema_version)?;
    let mut tx = r.db.begin().await?;
    for table in ["registry.facility", "registry.monthly_stats"] {
        sqlx::query(&format!(
            "DELETE FROM {table} WHERE installation_id = $1 AND facility_ref = $2"
        ))
        .bind(p.installation_id)
        .bind(p.facility_ref)
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

const RANGES: [&str; 9] = [
    "0",
    "1-9",
    "10-49",
    "50-99",
    "100-499",
    "500-999",
    "1000-4999",
    "5000-9999",
    "10000+",
];

async fn stats(State(r): State<Registry>, Json(p): Json<BasicStatsPayload>) -> Result<StatusCode> {
    check_version(p.schema_version)?;
    short("rosela_version", &p.rosela_version, 40)?;
    for (field, v) in [
        ("active_users_range", &p.active_users_range),
        ("monthly_visits_range", &p.monthly_visits_range),
        ("bed_count_range", &p.bed_count_range),
    ] {
        if !RANGES.contains(&v.as_str()) {
            return Err(Error(StatusCode::UNPROCESSABLE_ENTITY, field));
        }
    }
    if p.enabled_modules.len() > 50 || p.enabled_modules.iter().any(|m| m.len() > 40) {
        return Err(Error(StatusCode::UNPROCESSABLE_ENTITY, "enabled_modules"));
    }
    seen(&r.db, p.installation_id, &p.rosela_version, None).await?;
    sqlx::query(
        "INSERT INTO registry.monthly_stats (installation_id, facility_ref, month, rosela_version,
                enabled_modules, active_users_range, monthly_visits_range, bed_count_range)
         VALUES ($1, $2, to_char(current_date, 'YYYY-MM'), $3, $4, $5, $6, $7)
         ON CONFLICT (installation_id, facility_ref, month) DO UPDATE SET rosela_version = $3,
                enabled_modules = $4, active_users_range = $5, monthly_visits_range = $6,
                bed_count_range = $7",
    )
    .bind(p.installation_id)
    .bind(p.facility_ref)
    .bind(&p.rosela_version)
    .bind(&p.enabled_modules)
    .bind(&p.active_users_range)
    .bind(&p.monthly_visits_range)
    .bind(&p.bed_count_range)
    .execute(&r.db)
    .await?;
    Ok(StatusCode::NO_CONTENT)
}

/// A facility that allowed it, as the project's website lists it.
#[derive(Debug, Serialize, Deserialize, sqlx::FromRow)]
pub struct PublicFacility {
    pub name: String,
    pub kind: String,
    pub regency: Option<String>,
    pub province: Option<String>,
}

async fn public_facilities(State(r): State<Registry>) -> Result<Json<Vec<PublicFacility>>> {
    let rows = sqlx::query_as::<_, PublicFacility>(
        "SELECT name, kind, regency, province FROM registry.facility
         WHERE public_listing ORDER BY province NULLS LAST, regency NULLS LAST, name",
    )
    .fetch_all(&r.db)
    .await?;
    Ok(Json(rows))
}

/// Groups smaller than this are folded into "other" in the public summary,
/// so that no single facility or installation can be picked out.
pub const MIN_GROUP: i64 = 3;

/// How the project sees Rosela in use, for the dashboard: counts only.
#[derive(Debug, Serialize, Deserialize)]
pub struct Summary {
    /// Installations heard from in the last 30 days, and in all.
    pub installations_active: i64,
    pub installations: i64,
    pub facilities: i64,
    pub versions: Vec<Group>,
    pub facility_kinds: Vec<Group>,
    pub provinces: Vec<Group>,
    /// The latest month with statistics, `YYYY-MM`.
    pub stats_month: Option<String>,
    /// Facilities that sent statistics that month.
    pub reporting_facilities: i64,
    pub modules: Vec<Group>,
    pub monthly_visits: Vec<Group>,
}

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq)]
pub struct Group {
    pub key: String,
    pub count: i64,
}

/// Folds groups under [`MIN_GROUP`] into one "other" group, which is left
/// out too while it is under the limit itself.
fn fold(rows: Vec<(String, i64)>) -> Vec<Group> {
    let mut out = Vec::new();
    let mut other = 0;
    for (key, count) in rows {
        if count >= MIN_GROUP {
            out.push(Group { key, count });
        } else {
            other += count;
        }
    }
    out.sort_by(|a, b| b.count.cmp(&a.count).then(a.key.cmp(&b.key)));
    if other >= MIN_GROUP {
        out.push(Group {
            key: "other".into(),
            count: other,
        });
    }
    out
}

async fn groups(db: &PgPool, sql: &str, bind: Option<&str>) -> Result<Vec<Group>> {
    let mut q = sqlx::query_as::<_, (String, i64)>(sql);
    if let Some(b) = bind {
        q = q.bind(b);
    }
    Ok(fold(q.fetch_all(db).await?))
}

async fn summary(State(r): State<Registry>) -> Result<Json<Summary>> {
    let db = &r.db;
    let (installations, active): (i64, i64) = sqlx::query_as(
        "SELECT count(*), count(*) FILTER (WHERE last_seen >= current_date - 30)
         FROM registry.installation",
    )
    .fetch_one(db)
    .await?;
    let facilities: i64 = sqlx::query_scalar("SELECT count(*) FROM registry.facility")
        .fetch_one(db)
        .await?;
    let month: Option<String> = sqlx::query_scalar("SELECT max(month) FROM registry.monthly_stats")
        .fetch_one(db)
        .await?;
    let m = month.as_deref();
    let reporting: i64 =
        sqlx::query_scalar("SELECT count(*) FROM registry.monthly_stats WHERE month = $1")
            .bind(m)
            .fetch_one(db)
            .await?;
    Ok(Json(Summary {
        installations_active: active,
        installations,
        facilities,
        versions: groups(
            db,
            "SELECT rosela_version, count(*) FROM registry.installation
             WHERE last_seen >= current_date - 30 GROUP BY 1",
            None,
        )
        .await?,
        facility_kinds: groups(
            db,
            "SELECT kind, count(*) FROM registry.facility GROUP BY 1",
            None,
        )
        .await?,
        provinces: groups(
            db,
            "SELECT coalesce(province, 'unknown'), count(*) FROM registry.facility GROUP BY 1",
            None,
        )
        .await?,
        stats_month: month.clone(),
        reporting_facilities: reporting,
        modules: groups(
            db,
            "SELECT module, count(*) FROM registry.monthly_stats, unnest(enabled_modules) AS module
             WHERE month = $1 GROUP BY 1",
            m,
        )
        .await?,
        monthly_visits: groups(
            db,
            "SELECT monthly_visits_range, count(*) FROM registry.monthly_stats
             WHERE month = $1 GROUP BY 1",
            m,
        )
        .await?,
    }))
}

/// The dashboard page; it reads `/v1/summary`.
async fn dashboard() -> impl IntoResponse {
    (
        [
            (axum::http::header::CONTENT_TYPE, "text/html; charset=utf-8"),
            (
                axum::http::header::CONTENT_SECURITY_POLICY,
                "default-src 'none'; script-src 'self'; style-src 'self'; connect-src 'self'; img-src 'self'",
            ),
        ],
        include_str!("../dashboard/index.html"),
    )
}

async fn dashboard_js() -> impl IntoResponse {
    (
        [(
            axum::http::header::CONTENT_TYPE,
            "text/javascript; charset=utf-8",
        )],
        include_str!("../dashboard/dashboard.js"),
    )
}

async fn dashboard_css() -> impl IntoResponse {
    (
        [(axum::http::header::CONTENT_TYPE, "text/css; charset=utf-8")],
        include_str!("../dashboard/dashboard.css"),
    )
}

pub fn router(r: Registry) -> Router {
    Router::new()
        .route("/health", get(|| async { "ok" }))
        .route("/v1/update-check", post(update_check))
        .route("/v1/facilities", post(register))
        .route("/v1/facilities/withdraw", post(withdraw))
        .route("/v1/stats", post(stats))
        .route("/v1/public-facilities", get(public_facilities))
        .route("/v1/summary", get(summary))
        .route("/", get(dashboard))
        .route("/dashboard.js", get(dashboard_js))
        .route("/dashboard.css", get(dashboard_css))
        .layer(DefaultBodyLimit::max(16 * 1024))
        .with_state(r)
}

/// Deletes installations silent for [`RETENTION_MONTHS`] with all they sent.
pub async fn purge_silent(db: &PgPool) -> sqlx::Result<u64> {
    let done = sqlx::query(
        "DELETE FROM registry.installation
         WHERE last_seen < current_date - make_interval(months => $1)",
    )
    .bind(RETENTION_MONTHS)
    .execute(db)
    .await?;
    Ok(done.rows_affected())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn small_groups_are_folded() {
        let g = fold(vec![
            ("a".into(), 5),
            ("b".into(), 1),
            ("c".into(), 2),
            ("d".into(), 3),
        ]);
        assert_eq!(
            g,
            vec![
                Group {
                    key: "a".into(),
                    count: 5
                },
                Group {
                    key: "d".into(),
                    count: 3
                },
                Group {
                    key: "other".into(),
                    count: 3
                },
            ]
        );
        assert!(fold(vec![("x".into(), 1)]).is_empty());
    }
}
