// SPDX-License-Identifier: AGPL-3.0-or-later
//! PostgreSQL access for Rosela-SIMRS.
//!
//! All queries use SQLx macros, which are checked against the schema at
//! compile time. CI compiles in offline mode from the `.sqlx/` folder;
//! after changing a query run `just sqlx-prepare`.
//!
//! Only `rosela-app` may call these repositories; HTTP handlers never do.

pub mod repo;

use sqlx::postgres::{PgPool, PgPoolOptions};
use std::time::Duration;

pub use sqlx::{self, PgConnection, Postgres, Transaction};

/// Migrations in `/migrations`, embedded into the binary.
pub static MIGRATOR: sqlx::migrate::Migrator = sqlx::migrate!("../../migrations");

pub async fn connect(url: &str, max_connections: u32) -> Result<PgPool, sqlx::Error> {
    PgPoolOptions::new()
        .max_connections(max_connections)
        .acquire_timeout(Duration::from_secs(5))
        .connect(url)
        .await
}

pub async fn migrate(pool: &PgPool) -> Result<(), sqlx::migrate::MigrateError> {
    MIGRATOR.run(pool).await
}

/// True when the error is a unique constraint violation (duplicate code).
pub fn is_unique_violation(err: &sqlx::Error) -> bool {
    err.as_database_error()
        .and_then(|e| e.code())
        .is_some_and(|c| c == "23505")
}
