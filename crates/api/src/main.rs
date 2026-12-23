// SPDX-License-Identifier: AGPL-3.0-or-later
//! `rosela-api serve` runs the HTTP API, `rosela-api worker` the background
//! worker and `rosela-api migrate` applies database migrations.

use anyhow::Context;
use clap::{Parser, Subcommand};
use rosela_app::{App, Config};
use std::net::SocketAddr;
use tracing_subscriber::EnvFilter;

#[derive(Parser)]
#[command(name = "rosela-api", version, about = "Rosela-SIMRS server")]
struct Cli {
    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Subcommand)]
enum Command {
    /// Run the HTTP API (default).
    Serve,
    /// Run the background worker.
    Worker,
    /// Apply pending database migrations and exit.
    Migrate,
}

async fn shutdown_signal() {
    let ctrl_c = async {
        let _ = tokio::signal::ctrl_c().await;
    };
    #[cfg(unix)]
    let terminate = async {
        if let Ok(mut s) = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
        {
            s.recv().await;
        }
    };
    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();
    tokio::select! { _ = ctrl_c => {}, _ = terminate => {} }
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .json()
        .init();
    let cli = Cli::parse();
    let config = Config::load().context("loading configuration")?;

    match cli.command.unwrap_or(Command::Serve) {
        Command::Migrate => {
            let pool = rosela_db::connect(&config.database.url, 2).await?;
            rosela_db::migrate(&pool).await?;
            tracing::info!("migrations applied");
        }
        Command::Worker => {
            let app = App::from_config(config).await?;
            rosela_worker::run(app, shutdown_signal()).await?;
        }
        Command::Serve => {
            let bind: SocketAddr = config.server.bind.parse().context("server.bind")?;
            let app = App::from_config(config).await?;
            if rosela_app::usecase::setup::status(&app)
                .await
                .map(|s| s.needs_setup)
                .unwrap_or(false)
            {
                // Shown once per start while the installation has no admin.
                tracing::warn!(setup_token = %app.setup_token, "first-run setup is open: use this token in the setup wizard");
            }
            let listener = tokio::net::TcpListener::bind(bind).await?;
            tracing::info!(%bind, version = rosela_app::VERSION, "API listening");
            axum::serve(
                listener,
                rosela_api::router(app).into_make_service_with_connect_info::<SocketAddr>(),
            )
            .with_graceful_shutdown(shutdown_signal())
            .await?;
        }
    }
    Ok(())
}
