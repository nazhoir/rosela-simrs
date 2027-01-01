// SPDX-License-Identifier: AGPL-3.0-or-later
//! Single-PC mode: everything a Rosela installation needs runs on one
//! computer, started by the desktop app, for a small practice that has no
//! server. It runs
//!
//! - PostgreSQL from the binaries that ship with the app, on a loopback
//!   port, with its data in the user's profile ([`postgres`]);
//! - the in-process key-value store instead of Redis ([`rosela_local_kv`]);
//! - the API and the worker in this process, on a loopback port.
//!
//! Nothing listens on the network: other computers cannot connect. Secrets
//! are generated on first start ([`secrets`]); migrations run at every
//! start, through the same checks as `roselactl upgrade`; backups are cold
//! copies of the data directory ([`backup`]).

pub mod backup;
pub mod postgres;
pub mod secrets;

use anyhow::Context;
use postgres::{DATABASE, OWNER, Postgres, RUNTIME};
use rosela_app::{App, Config};
use rosela_local_kv::LocalKv;
use secrets::Secrets;
use serde::{Deserialize, Serialize};
use std::net::{Ipv4Addr, SocketAddr};
use std::path::{Path, PathBuf};
use std::time::Duration;
use tokio::sync::watch;
use tokio::task::JoinHandle;

/// A backup is due when the newest one is older than this.
pub const BACKUP_INTERVAL: Duration = Duration::from_secs(20 * 3600);

/// Where the installation keeps its files, under one folder.
#[derive(Debug, Clone)]
pub struct Paths {
    root: PathBuf,
}

impl Paths {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn postgres_data(&self) -> PathBuf {
        self.root.join("postgres")
    }

    pub fn secrets(&self) -> PathBuf {
        self.root.join("secrets.json")
    }

    pub fn settings(&self) -> PathBuf {
        self.root.join("settings.json")
    }

    pub fn logs(&self) -> PathBuf {
        self.root.join("logs")
    }

    pub fn default_backups(&self) -> PathBuf {
        self.root.join("backups")
    }
}

/// Choices the user can change in the app.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Where backups go; the installation's own folder when unset. A USB
    /// disk or a folder synced to the cloud keeps them off this computer.
    pub backup_dir: Option<PathBuf>,
    /// How many backups to keep.
    pub keep_backups: usize,
    /// Back up once a day, when the app starts or closes.
    pub daily_backup: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            backup_dir: None,
            keep_backups: 14,
            daily_backup: true,
        }
    }
}

impl Settings {
    pub fn load(paths: &Paths) -> Self {
        std::fs::read(paths.settings())
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, paths: &Paths) -> anyhow::Result<()> {
        std::fs::create_dir_all(paths.root())?;
        std::fs::write(paths.settings(), serde_json::to_vec_pretty(self)?)
            .context("writing settings.json")
    }

    pub fn backup_dir(&self, paths: &Paths) -> PathBuf {
        self.backup_dir
            .clone()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or_else(|| paths.default_backups())
    }
}

pub struct Options {
    /// The installation's folder, for example the app's local data folder.
    pub data_dir: PathBuf,
    /// The folder with `initdb`, `pg_ctl` and `postgres`.
    pub postgres_bin: PathBuf,
    /// Origins of the app's web view, allowed to call the API.
    pub allowed_origins: Vec<String>,
    /// A listener for the API bound by the caller (so it knows the address
    /// before the server is up); a free loopback port otherwise.
    pub api_listener: Option<std::net::TcpListener>,
}

/// Binds a free port on 127.0.0.1 for the API.
pub fn bind_api(port: u16) -> std::io::Result<std::net::TcpListener> {
    std::net::TcpListener::bind(SocketAddr::from((Ipv4Addr::LOCALHOST, port)))
        .or_else(|_| std::net::TcpListener::bind(SocketAddr::from((Ipv4Addr::LOCALHOST, 0))))
}

/// The installation before it runs: its files and PostgreSQL.
#[derive(Debug, Clone)]
pub struct Installation {
    pub paths: Paths,
    pub postgres: Postgres,
}

impl Installation {
    pub fn new(data_dir: PathBuf, postgres_bin: PathBuf) -> Self {
        let paths = Paths::new(data_dir);
        let postgres = Postgres::new(
            postgres_bin,
            paths.postgres_data(),
            paths.logs().join("postgresql.log"),
        );
        Self { paths, postgres }
    }

    pub fn settings(&self) -> Settings {
        Settings::load(&self.paths)
    }

    pub fn backup_dir(&self) -> PathBuf {
        self.settings().backup_dir(&self.paths)
    }

    pub fn list_backups(&self) -> anyhow::Result<Vec<backup::BackupInfo>> {
        backup::list(&self.backup_dir())
    }

    /// Backs up now. PostgreSQL must be stopped.
    pub fn backup(&self) -> anyhow::Result<backup::BackupInfo> {
        let settings = self.settings();
        backup::create(
            &self.paths.postgres_data(),
            &self.paths.secrets(),
            &settings.backup_dir(&self.paths),
            settings.keep_backups,
        )
    }

    /// Backs up when daily backups are on and the last is old enough.
    /// PostgreSQL must be stopped. Failures are logged, not returned: a
    /// failed backup must not keep the practice from working.
    pub fn backup_if_due(&self) -> Option<backup::BackupInfo> {
        let settings = self.settings();
        if !settings.daily_backup || !self.postgres.initialized() {
            return None;
        }
        let due = backup::newest_age(&settings.backup_dir(&self.paths))
            .is_none_or(|age| age >= BACKUP_INTERVAL);
        if !due {
            return None;
        }
        match self.backup() {
            Ok(info) => Some(info),
            Err(err) => {
                tracing::error!(error = ?err, "daily backup failed");
                None
            }
        }
    }

    /// Replaces the data with a backup. PostgreSQL must be stopped; start
    /// again afterwards (the secrets change with the data).
    pub fn restore(&self, archive: &Path) -> anyhow::Result<()> {
        self.postgres.stop()?;
        backup::restore(archive, &self.paths.postgres_data(), &self.paths.secrets())
    }
}

/// A running single-PC server.
pub struct Server {
    installation: Installation,
    secrets: Secrets,
    api_addr: SocketAddr,
    pg_port: u16,
    app: App,
    shutdown: watch::Sender<bool>,
    api_task: JoinHandle<()>,
    worker_task: JoinHandle<()>,
    _kv: LocalKv,
}

async fn wait_for(mut rx: watch::Receiver<bool>) {
    let _ = rx.wait_for(|stop| *stop).await;
}

impl Server {
    /// Creates the installation on first start, backs up when due, starts
    /// PostgreSQL, the store, migrations, the API and the worker.
    pub async fn start(options: Options) -> anyhow::Result<Self> {
        let installation = Installation::new(options.data_dir, options.postgres_bin);
        let paths = installation.paths.clone();
        std::fs::create_dir_all(paths.root())
            .with_context(|| format!("creating {}", paths.root().display()))?;
        std::fs::create_dir_all(paths.logs())?;
        let secrets = Secrets::load_or_create(&paths.secrets())?;
        let first_start = !installation.postgres.initialized();
        if first_start {
            let pg = installation.postgres.clone();
            let password = secrets.owner_password.clone();
            tokio::task::spawn_blocking(move || pg.init(&password)).await??;
        } else {
            // Stopping first in case a server was left running by a crash.
            let inst = installation.clone();
            tokio::task::spawn_blocking(move || {
                inst.postgres.stop()?;
                inst.backup_if_due();
                anyhow::Ok(())
            })
            .await??;
        }
        let pg_port = postgres::free_port()?;
        let pg = installation.postgres.clone();
        tokio::task::spawn_blocking(move || pg.start(pg_port)).await??;

        Self::start_services(
            installation,
            secrets,
            pg_port,
            options.allowed_origins,
            options.api_listener,
        )
        .await
    }

    async fn start_services(
        installation: Installation,
        secrets: Secrets,
        pg_port: u16,
        allowed_origins: Vec<String>,
        api_listener: Option<std::net::TcpListener>,
    ) -> anyhow::Result<Self> {
        let stop_pg = |installation: &Installation| {
            if let Err(e) = installation.postgres.stop() {
                tracing::warn!(error = ?e, "could not stop PostgreSQL after a failed start");
            }
        };
        let result = async {
            ensure_database(&secrets, pg_port).await?;
            let kv = LocalKv::start(
                SocketAddr::from((Ipv4Addr::LOCALHOST, 0)),
                Some(rosela_auth::token::random_token(24)),
            )
            .await
            .context("starting the key-value store")?;
            let listener = match api_listener {
                Some(l) => l,
                None => bind_api(0)?,
            };
            listener.set_nonblocking(true)?;
            let api_addr = listener.local_addr()?;
            let config = config(&secrets, pg_port, &kv.url(), api_addr, allowed_origins);
            let report = rosela_app::maintenance::upgrade(&config, false)
                .await
                .context("migrating the database")?;
            if !report.pending.is_empty() {
                tracing::info!(migrations = report.pending.len(), "database migrated");
            }
            let app = App::from_config(config.clone()).await?;
            let mut worker_config = config;
            worker_config.database.max_connections = 4;
            let worker_app = App::from_config(worker_config).await?;
            let (shutdown, rx) = watch::channel(false);
            let listener = tokio::net::TcpListener::from_std(listener)?;
            let router = rosela_api::router(app.clone());
            let api_rx = rx.clone();
            let api_task = tokio::spawn(async move {
                let serve = axum::serve(
                    listener,
                    router.into_make_service_with_connect_info::<SocketAddr>(),
                )
                .with_graceful_shutdown(wait_for(api_rx));
                if let Err(err) = serve.await {
                    tracing::error!(error = ?err, "API stopped");
                }
            });
            let worker_task = tokio::spawn(async move {
                if let Err(err) = rosela_worker::run(worker_app, wait_for(rx)).await {
                    tracing::error!(error = ?err, "worker stopped");
                }
            });
            tracing::info!(%api_addr, version = rosela_app::VERSION, "single-PC server ready");
            anyhow::Ok((kv, api_addr, app, shutdown, api_task, worker_task))
        }
        .await;
        match result {
            Ok((kv, api_addr, app, shutdown, api_task, worker_task)) => Ok(Self {
                installation,
                secrets,
                api_addr,
                pg_port,
                app,
                shutdown,
                api_task,
                worker_task,
                _kv: kv,
            }),
            Err(err) => {
                let inst = installation;
                tokio::task::spawn_blocking(move || stop_pg(&inst))
                    .await
                    .ok();
                Err(err)
            }
        }
    }

    pub fn api_addr(&self) -> SocketAddr {
        self.api_addr
    }

    pub fn api_url(&self) -> String {
        format!("http://{}", self.api_addr)
    }

    pub fn installation(&self) -> &Installation {
        &self.installation
    }

    /// The first-run wizard's token.
    pub fn setup_token(&self) -> &str {
        &self.secrets.setup_token
    }

    /// True until the first-run wizard has created the administrator.
    pub async fn needs_setup(&self) -> bool {
        rosela_app::usecase::setup::status(&self.app)
            .await
            .map(|s| s.needs_setup)
            .unwrap_or(false)
    }

    /// Backs up now: PostgreSQL stops for a few seconds and starts again on
    /// the same port. Requests in between fail and can be repeated.
    pub async fn backup_now(&self) -> anyhow::Result<backup::BackupInfo> {
        let inst = self.installation.clone();
        let port = self.pg_port;
        tokio::task::spawn_blocking(move || {
            inst.postgres.stop()?;
            let result = inst.backup();
            let started = inst.postgres.start(port);
            let info = result?;
            started?;
            Ok(info)
        })
        .await?
    }

    /// Stops the API, the worker and PostgreSQL, then backs up when due.
    pub async fn stop(self) -> anyhow::Result<Installation> {
        let _ = self.shutdown.send(true);
        let _ = tokio::time::timeout(Duration::from_secs(10), self.api_task).await;
        let _ = tokio::time::timeout(Duration::from_secs(10), self.worker_task).await;
        drop(self.app);
        let installation = self.installation;
        tokio::task::spawn_blocking(move || {
            installation.postgres.stop()?;
            installation.backup_if_due();
            anyhow::Ok(installation)
        })
        .await?
    }
}

fn database_url(user: &str, password: &str, port: u16, db: &str) -> String {
    // Generated passwords are URL-safe base64, so they need no escaping.
    format!("postgres://{user}:{password}@127.0.0.1:{port}/{db}")
}

/// Creates the application database on first start.
async fn ensure_database(secrets: &Secrets, port: u16) -> anyhow::Result<()> {
    let url = database_url(OWNER, &secrets.owner_password, port, "postgres");
    let pool = rosela_db::connect(&url, 1)
        .await
        .context("connecting to PostgreSQL")?;
    let exists: bool = rosela_db::sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM pg_database WHERE datname = $1)",
    )
    .bind(DATABASE)
    .fetch_one(&pool)
    .await?;
    if !exists {
        rosela_db::sqlx::query(&format!(
            "CREATE DATABASE {DATABASE} TEMPLATE template0 ENCODING 'UTF8'"
        ))
        .execute(&pool)
        .await
        .context("creating the database")?;
        tracing::info!("database created");
    }
    pool.close().await;
    Ok(())
}

/// The server configuration of the single-PC mode.
pub fn config(
    secrets: &Secrets,
    pg_port: u16,
    kv_url: &str,
    api_addr: SocketAddr,
    allowed_origins: Vec<String>,
) -> Config {
    let mut config = Config::default();
    config.server.bind = api_addr.to_string();
    config.server.trust_proxy_headers = false;
    config.server.allowed_origins = allowed_origins;
    config.database.url = database_url(RUNTIME, &secrets.runtime_password, pg_port, DATABASE);
    config.database.migration_url = Some(database_url(
        OWNER,
        &secrets.owner_password,
        pg_port,
        DATABASE,
    ));
    config.database.runtime_role = Some(RUNTIME.into());
    config.database.runtime_password = Some(secrets.runtime_password.clone());
    config.database.max_connections = 10;
    config.redis.url = kv_url.to_string();
    config.redis.key_prefix = "rosela:".into();
    config.security.data_key = secrets.data_key.clone();
    config.security.setup_token = Some(secrets.setup_token.clone());
    // Plain HTTP on loopback; the app signs in with bearer tokens.
    config.security.cookie_secure = false;
    // The desktop app updates itself, and the server with it.
    config.update.socket = None;
    config
}
