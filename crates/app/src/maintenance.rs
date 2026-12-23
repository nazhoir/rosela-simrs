// SPDX-License-Identifier: AGPL-3.0-or-later
//! Installation maintenance run by `rosela-api migrate` and `roselactl`.

use crate::Config;
use anyhow::Context;

fn owner_url(config: &Config) -> &str {
    config
        .database
        .migration_url
        .as_deref()
        .filter(|u| !u.trim().is_empty())
        .unwrap_or(&config.database.url)
}

/// Applies pending migrations as the schema owner, then creates or updates
/// the runtime login role when one is configured.
pub async fn migrate(config: &Config) -> anyhow::Result<()> {
    let pool = rosela_db::connect(owner_url(config), 2)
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

/// What `roselactl upgrade` found and did.
#[derive(Debug)]
pub struct UpgradeReport {
    pub version: &'static str,
    /// Migrations that were pending, by version and description.
    pub pending: Vec<(i64, String)>,
    /// Audit events checked before migrating.
    pub audit_events: u64,
    pub applied: bool,
}

/// Checks the installation, then migrates: refuses a database that a newer
/// release migrated, refuses when the audit log chain is broken, applies
/// pending migrations and records the upgrade in the audit log. With
/// `dry_run` only the checks run.
pub async fn upgrade(config: &Config, dry_run: bool) -> anyhow::Result<UpgradeReport> {
    let pool = rosela_db::connect(owner_url(config), 2)
        .await
        .context("connecting to PostgreSQL as the schema owner")?;
    let mut conn = pool.acquire().await?;
    let has_table: bool =
        rosela_db::sqlx::query_scalar("SELECT to_regclass('public._sqlx_migrations') IS NOT NULL")
            .fetch_one(&mut *conn)
            .await?;
    let applied: Vec<i64> = if has_table {
        rosela_db::sqlx::query_scalar(
            "SELECT version FROM _sqlx_migrations WHERE success ORDER BY version",
        )
        .fetch_all(&mut *conn)
        .await?
    } else {
        Vec::new()
    };
    let known: Vec<(i64, String)> = rosela_db::MIGRATOR
        .iter()
        .filter(|m| m.migration_type.is_up_migration())
        .map(|m| (m.version, m.description.to_string()))
        .collect();
    if let Some(v) = applied.iter().find(|v| !known.iter().any(|(k, _)| k == *v)) {
        anyhow::bail!(
            "the database has migration {v}, which this release does not know: it was upgraded by a newer Rosela-SIMRS; run that release or restore a backup"
        );
    }
    let pending: Vec<(i64, String)> = known
        .into_iter()
        .filter(|(k, _)| !applied.contains(k))
        .collect();
    let audit_events = if applied.is_empty() {
        0
    } else {
        match crate::usecase::audit_log::check_chain(&mut conn).await? {
            rosela_audit::ChainCheck::Intact { events } => events,
            rosela_audit::ChainCheck::Broken { at_seq } => anyhow::bail!(
                "the audit log chain is broken from event {at_seq}; investigate before upgrading (roselactl audit-verify)"
            ),
        }
    };
    drop(conn);
    let mut report = UpgradeReport {
        version: env!("CARGO_PKG_VERSION"),
        pending,
        audit_events,
        applied: false,
    };
    if dry_run {
        return Ok(report);
    }
    migrate(config).await?;
    let mut tx = pool.begin().await?;
    rosela_db::scope_to_system(&mut tx).await?;
    let mut r = rosela_audit::AuditRecord::now("system.upgrade", "installation");
    r.details = serde_json::json!({
        "version": report.version,
        "migrations": report.pending.iter().map(|(v, _)| v).collect::<Vec<_>>(),
    });
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    tx.commit().await?;
    report.applied = true;
    Ok(report)
}
