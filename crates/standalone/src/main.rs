// SPDX-License-Identifier: AGPL-3.0-or-later
//! `rosela-standalone` runs the single-PC mode without the desktop app, for
//! development and tests, and makes or restores its backups:
//!
//! ```text
//! rosela-standalone run --data-dir DIR --postgres-bin DIR [--port 8080]
//! rosela-standalone backup --data-dir DIR --postgres-bin DIR
//! rosela-standalone backups --data-dir DIR
//! rosela-standalone restore --data-dir DIR --postgres-bin DIR FILE
//! ```

use clap::{Parser, Subcommand};
use rosela_standalone::{Installation, Options, Server, bind_api};
use std::path::PathBuf;
use tracing_subscriber::EnvFilter;

#[derive(Parser)]
#[command(
    name = "rosela-standalone",
    version,
    about = "Rosela-SIMRS single-PC mode"
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(clap::Args)]
struct Dirs {
    /// The installation's folder.
    #[arg(long, env = "ROSELA_STANDALONE_DATA_DIR")]
    data_dir: PathBuf,
    /// The folder with initdb, pg_ctl and postgres.
    #[arg(long, env = "ROSELA_STANDALONE_POSTGRES_BIN")]
    postgres_bin: PathBuf,
}

#[derive(Subcommand)]
enum Command {
    /// Run PostgreSQL, the API and the worker until Ctrl+C.
    Run {
        #[command(flatten)]
        dirs: Dirs,
        /// API port on 127.0.0.1 (0 for any free port).
        #[arg(long, default_value_t = 8080)]
        port: u16,
        /// Browser origin allowed to call the API, for example the web
        /// app's development server. May be given more than once.
        #[arg(long = "allow-origin")]
        allowed_origins: Vec<String>,
    },
    /// Back up now (the server must not be running).
    Backup {
        #[command(flatten)]
        dirs: Dirs,
    },
    /// List backups, newest first.
    Backups {
        #[arg(long, env = "ROSELA_STANDALONE_DATA_DIR")]
        data_dir: PathBuf,
    },
    /// Replace the data with a backup (the server must not be running).
    Restore {
        #[command(flatten)]
        dirs: Dirs,
        file: PathBuf,
    },
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .init();
    match Cli::parse().command {
        Command::Run {
            dirs,
            port,
            allowed_origins,
        } => {
            let server = Server::start(Options {
                data_dir: dirs.data_dir,
                postgres_bin: dirs.postgres_bin,
                allowed_origins,
                api_listener: Some(bind_api(port)?),
            })
            .await?;
            println!("API: {}", server.api_url());
            if server.needs_setup().await {
                println!("Setup token: {}", server.setup_token());
            }
            tokio::signal::ctrl_c().await?;
            server.stop().await?;
        }
        Command::Backup { dirs } => {
            let inst = Installation::new(dirs.data_dir, dirs.postgres_bin);
            anyhow::ensure!(
                !inst.postgres.running(),
                "the server is running; stop it first"
            );
            let info = inst.backup()?;
            println!("{}", info.path.display());
        }
        Command::Backups { data_dir } => {
            let inst = Installation::new(data_dir, PathBuf::new());
            for b in inst.list_backups()? {
                println!("{}\t{} bytes", b.path.display(), b.size_bytes);
            }
        }
        Command::Restore { dirs, file } => {
            let inst = Installation::new(dirs.data_dir, dirs.postgres_bin);
            anyhow::ensure!(
                !inst.postgres.running(),
                "the server is running; stop it first"
            );
            inst.restore(&file)?;
            println!("restored {}", file.display());
        }
    }
    Ok(())
}
