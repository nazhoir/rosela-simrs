// SPDX-License-Identifier: AGPL-3.0-or-later
//! Installation maintenance run by `rosela-api migrate` and `roselactl`.

use crate::Config;
use anyhow::Context;

/// Applies pending migrations as the schema owner, then creates or updates
/// the runtime login role when one is configured.
pub async fn migrate(config: &Config) -> anyhow::Result<()> {
    let url = config
        .database
        .migration_url
        .as_deref()
        .filter(|u| !u.trim().is_empty())
        .unwrap_or(&config.database.url);
    let pool = rosela_db::connect(url, 2)
        .await
        .context("connecting to PostgreSQL as the schema owner")?;
    rosela_db::migrate(&pool)
        .await
        .context("applying migrations")?;
    let role = config
        .database
        .runtime_role
        .as_deref()
        .filter(|r| !r.is_empty());
    let password = config
        .database
        .runtime_password
        .as_deref()
        .filter(|p| !p.is_empty());
    match (role, password) {
        (Some(role), Some(password)) => {
            rosela_db::ensure_runtime_login(&pool, role, password)
                .await
                .with_context(|| format!("preparing runtime role {role}"))?;
            tracing::info!(%role, "runtime role ready");
        }
        (Some(_), None) | (None, Some(_)) => {
            anyhow::bail!(
                "set both database.runtime_role and database.runtime_password, or neither"
            )
        }
        (None, None) => {}
    }
    Ok(())
}
