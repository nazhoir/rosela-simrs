// SPDX-License-Identifier: AGPL-3.0-or-later
//! PostgreSQL access for Rosela-SIMRS.
//!
//! All queries use SQLx macros, which are checked against the schema at
//! compile time. CI compiles in offline mode from the `.sqlx/` folder;
//! after changing a query run `just sqlx-prepare`.
//!
//! Only `rosela-app` may call these repositories; HTTP handlers never do.

pub mod repo;

use sqlx::postgres::{PgConnectOptions, PgPool, PgPoolOptions};
use std::time::Duration;

pub use sqlx::{self, PgConnection, Postgres, Transaction};

/// Migrations in `/migrations`, embedded into the binary.
pub static MIGRATOR: sqlx::migrate::Migrator = sqlx::migrate!("../../migrations");

/// Connects with a pool of up to `max_connections`.
///
/// Many queries have optional filters (`$2 IS NULL OR day = $2`). Planned for
/// the given values they use an index; the generic plan PostgreSQL may switch
/// to after five runs reads the whole table. So each run is planned anew,
/// which costs a fraction of a millisecond.
pub async fn connect(url: &str, max_connections: u32) -> Result<PgPool, sqlx::Error> {
    let options = url
        .parse::<PgConnectOptions>()?
        .options([("plan_cache_mode", "force_custom_plan")]);
    PgPoolOptions::new()
        .max_connections(max_connections)
        .acquire_timeout(Duration::from_secs(5))
        .connect_with(options)
        .await
}

pub async fn migrate(pool: &PgPool) -> Result<(), sqlx::migrate::MigrateError> {
    MIGRATOR.run(pool).await
}

/// Lets this transaction see the rows of one facility (row level security).
/// Must run inside a transaction: the setting ends with it.
pub async fn scope_to_facility(c: &mut PgConnection, facility_id: uuid::Uuid) -> sqlx::Result<()> {
    sqlx::query!(
        "SELECT set_config('rosela.facility_id', $1, true)",
        facility_id.to_string()
    )
    .fetch_one(c)
    .await?;
    Ok(())
}

/// Lets this transaction see the rows of every facility. Only for work that
/// spans facilities and has already checked who may do it: the first-run
/// setup, registry counts and audit chain verification.
pub async fn scope_to_system(c: &mut PgConnection) -> sqlx::Result<()> {
    sqlx::query!("SELECT set_config('rosela.scope', 'system', true)")
        .fetch_one(c)
        .await?;
    Ok(())
}

/// Name of the group role that the runtime login role must belong to.
pub const RUNTIME_GROUP: &str = "rosela_runtime";

/// Creates or updates the login role that the API and worker use, as a
/// member of `rosela_runtime`. Run by `migrate` as the schema owner.
pub async fn ensure_runtime_login(
    pool: &PgPool,
    role: &str,
    password: &str,
) -> Result<(), RoleError> {
    if !valid_role_name(role) {
        return Err(RoleError::InvalidRoleName);
    }
    if password.len() < 16 {
        return Err(RoleError::WeakPassword);
    }
    let mut tx = pool.begin().await?;
    // A schema owner that is not a superuser (a server without Docker) may
    // only name the attributes it holds itself, so leave out the others and
    // refuse a runtime role that has one of them.
    let (owner_super, owner_bypass, owner_createdb): (bool, bool, bool) = sqlx::query_as(
        "SELECT rolsuper, rolbypassrls, rolcreatedb FROM pg_roles WHERE rolname = current_user",
    )
    .fetch_one(&mut *tx)
    .await?;
    let existing: Option<(bool, bool, bool)> = sqlx::query_as(
        "SELECT rolsuper, rolbypassrls, rolcreatedb FROM pg_roles WHERE rolname = $1",
    )
    .bind(role)
    .fetch_optional(&mut *tx)
    .await?;
    let mut attributes = vec!["LOGIN", "NOCREATEROLE"];
    if owner_super {
        attributes.push("NOSUPERUSER");
    }
    if owner_bypass || owner_super {
        attributes.push("NOBYPASSRLS");
    }
    if owner_createdb || owner_super {
        attributes.push("NOCREATEDB");
    }
    if let Some((is_super, bypass, createdb)) = existing
        && ((is_super && !owner_super)
            || (bypass && !owner_bypass && !owner_super)
            || (createdb && !owner_createdb && !owner_super))
    {
        return Err(RoleError::TooPowerful);
    }
    let attributes = attributes.join(" ");
    // format() quotes the name and the password, so neither can inject SQL.
    let statements = if existing.is_some() {
        vec![
            format!("SELECT format('ALTER ROLE %I {attributes} PASSWORD %L', $1::text, $2::text)"),
            "SELECT format('GRANT rosela_runtime TO %I', $1::text, $2::text)".to_owned(),
        ]
    } else {
        vec![format!(
            "SELECT format('CREATE ROLE %I {attributes} PASSWORD %L IN ROLE rosela_runtime', $1::text, $2::text)"
        )]
    };
    for template in statements {
        let sql: String = sqlx::query_scalar(&template)
            .bind(role)
            .bind(password)
            .fetch_one(&mut *tx)
            .await?;
        sqlx::query(&sql).execute(&mut *tx).await?;
    }
    tx.commit().await?;
    Ok(())
}

fn valid_role_name(role: &str) -> bool {
    let mut chars = role.chars();
    matches!(chars.next(), Some('a'..='z' | '_'))
        && role.len() <= 63
        && chars.all(|c| matches!(c, 'a'..='z' | '0'..='9' | '_'))
        && !role.starts_with("pg_")
        && role != RUNTIME_GROUP
}

/// Errors of `ensure_runtime_login`.
#[derive(Debug, thiserror::Error)]
pub enum RoleError {
    #[error("runtime role name must be lower-case letters, digits and _, not starting with pg_")]
    InvalidRoleName,
    #[error("runtime role password must be at least 16 characters")]
    WeakPassword,
    #[error(
        "the runtime role is a superuser, can bypass row-level security or can create databases; remove that as a PostgreSQL superuser"
    )]
    TooPowerful,
    #[error(transparent)]
    Database(#[from] sqlx::Error),
}

/// True when the error is a unique constraint violation (duplicate code).
pub fn is_unique_violation(err: &sqlx::Error) -> bool {
    err.as_database_error()
        .and_then(|e| e.code())
        .is_some_and(|c| c == "23505")
}
