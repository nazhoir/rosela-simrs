// SPDX-License-Identifier: AGPL-3.0-or-later
//! `rosela-registry`: serves the registry on `REGISTRY_BIND` (default
//! `127.0.0.1:8090`, behind the project's TLS proxy) with the database at
//! `REGISTRY_DATABASE_URL`.

use anyhow::Context;
use rosela_registry::{MIGRATOR, Registry, Release, purge_silent, router};
use std::time::Duration;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()),
        )
        .init();
    let url = std::env::var("REGISTRY_DATABASE_URL").context("REGISTRY_DATABASE_URL is not set")?;
    let db = sqlx::postgres::PgPoolOptions::new()
        .max_connections(10)
        .connect(&url)
        .await
        .context("connecting to the registry database")?;
    MIGRATOR
        .run(&db)
        .await
        .context("migrating the registry database")?;
    let purge_db = db.clone();
    tokio::spawn(async move {
        let mut daily = tokio::time::interval(Duration::from_secs(24 * 3600));
        loop {
            daily.tick().await;
            match purge_silent(&purge_db).await {
                Ok(n) => tracing::info!(deleted = n, "silent installations deleted"),
                Err(e) => tracing::warn!(error = %e, "purge failed"),
            }
        }
    });
    let bind = std::env::var("REGISTRY_BIND").unwrap_or_else(|_| "127.0.0.1:8090".into());
    let listener = tokio::net::TcpListener::bind(&bind)
        .await
        .with_context(|| format!("binding {bind}"))?;
    tracing::info!(%bind, "registry listening");
    let app = router(Registry {
        db,
        release: Release::from_env(),
    });
    axum::serve(listener, app)
        .with_graceful_shutdown(async {
            let _ = tokio::signal::ctrl_c().await;
        })
        .await?;
    Ok(())
}
