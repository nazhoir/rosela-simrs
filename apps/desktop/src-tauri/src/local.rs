// SPDX-License-Identifier: AGPL-3.0-or-later
//! The single-PC mode inside the desktop app: it starts PostgreSQL, the
//! API and the worker on this computer (see `rosela-standalone`) and
//! offers the web app commands for their status, backups and restores.

use rosela_standalone::backup::BackupInfo;
use rosela_standalone::{Installation, Options, Server, Settings};
use serde::Serialize;
use std::path::PathBuf;
use tauri::{AppHandle, Manager, State};
use tokio::sync::Mutex;

/// Origins of the app's own web view: tauri://localhost on macOS and
/// Linux, http://tauri.localhost on Windows.
pub const WEBVIEW_ORIGINS: [&str; 2] = ["tauri://localhost", "http://tauri.localhost"];

/// API port tried first, so the address stays the same between starts.
const PREFERRED_PORT: u16 = 47_800;

pub enum Phase {
    Starting,
    Ready(Box<Server>),
    Failed(String),
    /// Stopped for a restore or a change of mode; the app restarts next.
    Stopped,
}

pub struct Local {
    pub phase: Mutex<Phase>,
    pub data_dir: PathBuf,
    pub postgres_bin: PathBuf,
    pub api_url: String,
}

impl Local {
    fn installation(&self) -> Installation {
        Installation::new(self.data_dir.clone(), self.postgres_bin.clone())
    }

    /// Takes the running server out, to stop it.
    pub async fn take_server(&self) -> Option<Server> {
        let mut phase = self.phase.lock().await;
        match std::mem::replace(&mut *phase, Phase::Stopped) {
            Phase::Ready(server) => Some(*server),
            other => {
                *phase = other;
                None
            }
        }
    }

    /// Stops the server, when it runs, and backs the data up, for an update
    /// of the app. The app has to start again afterwards.
    pub async fn stop_and_back_up(&self) -> Result<BackupInfo, String> {
        if let Some(server) = self.take_server().await {
            server.stop().await.map_err(|e| format!("{e:#}"))?;
        }
        let inst = self.installation();
        tauri::async_runtime::spawn_blocking(move || inst.backup())
            .await
            .map_err(|e| e.to_string())?
            .map_err(|e| format!("{e:#}"))
    }
}

/// The installation's folder: the app's local data folder (not the roaming
/// profile on Windows), under `server/`.
pub fn data_dir(app: &AppHandle) -> Result<PathBuf, String> {
    app.path()
        .app_local_data_dir()
        .map(|d| d.join("server"))
        .map_err(|e| format!("data folder: {e}"))
}

/// The bundled PostgreSQL binaries (resources/postgres in the bundle).
pub fn postgres_bin(app: &AppHandle) -> Result<PathBuf, String> {
    if let Ok(dir) = std::env::var("ROSELA_POSTGRES_BIN") {
        // For development: a PostgreSQL 17 installed elsewhere.
        return Ok(PathBuf::from(dir));
    }
    app.path()
        .resource_dir()
        .map(|d| d.join("postgres").join("bin"))
        .map_err(|e| format!("resource folder: {e}"))
}

/// Binds the API port and starts the server in the background. Returns
/// the state to manage, with the API address the web view will use.
pub fn launch(app: &AppHandle) -> Result<Local, String> {
    let data_dir = data_dir(app)?;
    let postgres_bin = postgres_bin(app)?;
    let listener =
        rosela_standalone::bind_api(PREFERRED_PORT).map_err(|e| format!("API port: {e}"))?;
    let addr = listener.local_addr().map_err(|e| e.to_string())?;
    let local = Local {
        phase: Mutex::new(Phase::Starting),
        data_dir: data_dir.clone(),
        postgres_bin: postgres_bin.clone(),
        api_url: format!("http://{addr}"),
    };
    let handle = app.clone();
    tauri::async_runtime::spawn(async move {
        let started = Server::start(Options {
            data_dir,
            postgres_bin,
            allowed_origins: WEBVIEW_ORIGINS.iter().map(|o| o.to_string()).collect(),
            api_listener: Some(listener),
        })
        .await;
        let local = handle.state::<Local>();
        let mut phase = local.phase.lock().await;
        *phase = match started {
            Ok(server) => {
                crate::update::settle(&handle, true);
                Phase::Ready(Box::new(server))
            }
            Err(err) => {
                tracing::error!(error = ?err, "single-PC server did not start");
                Phase::Failed(format!("{err:#}"))
            }
        };
    });
    Ok(local)
}

/// Stops the server and PostgreSQL (and backs up when due). Blocks.
pub fn shutdown(app: &AppHandle) {
    let Some(local) = app.try_state::<Local>() else {
        return;
    };
    tauri::async_runtime::block_on(async {
        if let Some(server) = local.take_server().await
            && let Err(err) = server.stop().await
        {
            tracing::error!(error = ?err, "single-PC server did not stop cleanly");
        }
    });
}

#[derive(Serialize)]
pub struct Status {
    /// starting, ready, failed or stopped.
    state: &'static str,
    error: Option<String>,
    needs_setup: bool,
    /// Only while the first-run wizard is open.
    setup_token: Option<String>,
    data_dir: String,
    backup_dir: String,
}

fn local(app: &AppHandle) -> Result<State<'_, Local>, String> {
    app.try_state::<Local>()
        .ok_or_else(|| "this app is not in single-PC mode".to_string())
}

#[tauri::command]
pub async fn local_status(app: AppHandle) -> Result<Status, String> {
    let local = local(&app)?;
    let backup_dir = local.installation().backup_dir().display().to_string();
    let data_dir = local.data_dir.display().to_string();
    let phase = local.phase.lock().await;
    let (state_name, error, needs_setup, setup_token) = match &*phase {
        Phase::Starting => ("starting", None, false, None),
        Phase::Failed(e) => ("failed", Some(e.clone()), false, None),
        Phase::Stopped => ("stopped", None, false, None),
        Phase::Ready(server) => {
            let needs = server.needs_setup().await;
            (
                "ready",
                None,
                needs,
                needs.then(|| server.setup_token().to_string()),
            )
        }
    };
    Ok(Status {
        state: state_name,
        error,
        needs_setup,
        setup_token,
        data_dir,
        backup_dir,
    })
}

#[tauri::command]
pub fn local_backups(app: AppHandle) -> Result<Vec<BackupInfo>, String> {
    local(&app)?
        .installation()
        .list_backups()
        .map_err(|e| format!("{e:#}"))
}

#[tauri::command]
pub async fn local_backup_now(app: AppHandle) -> Result<BackupInfo, String> {
    let local = local(&app)?;
    let phase = local.phase.lock().await;
    let Phase::Ready(server) = &*phase else {
        return Err("the server is not running".into());
    };
    server.backup_now().await.map_err(|e| format!("{e:#}"))
}

/// Restores a backup from the backup folder, by its file name, then
/// restarts the app.
#[tauri::command]
pub async fn local_restore(app: AppHandle, file_name: String) -> Result<(), String> {
    restore_backup(&app, &file_name).await?;
    app.restart()
}

/// Stops the server and puts a backup back. The server stays stopped.
pub async fn restore_backup(app: &AppHandle, file_name: &str) -> Result<(), String> {
    let local = local(app)?;
    let inst = local.installation();
    let backup = inst
        .list_backups()
        .map_err(|e| format!("{e:#}"))?
        .into_iter()
        .find(|b| b.file_name == file_name)
        .ok_or("backup not found")?;
    if let Some(server) = local.take_server().await {
        server.stop().await.map_err(|e| format!("{e:#}"))?;
    }
    tauri::async_runtime::spawn_blocking(move || inst.restore(&backup.path))
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| format!("{e:#}"))
}

#[tauri::command]
pub fn local_settings(app: AppHandle) -> Result<Settings, String> {
    Ok(local(&app)?.installation().settings())
}

#[tauri::command]
pub fn local_save_settings(app: AppHandle, settings: Settings) -> Result<(), String> {
    let local = local(&app)?;
    if !(1..=365).contains(&settings.keep_backups) {
        return Err("keep_backups must be between 1 and 365".into());
    }
    if let Some(dir) = settings
        .backup_dir
        .as_ref()
        .filter(|d| !d.as_os_str().is_empty())
    {
        std::fs::create_dir_all(dir).map_err(|e| format!("backup folder: {e}"))?;
    }
    settings
        .save(&local.installation().paths)
        .map_err(|e| format!("{e:#}"))
}

/// Lets the user pick the backup folder. None when the dialog is closed.
#[tauri::command]
pub async fn local_pick_backup_dir(app: AppHandle) -> Result<Option<String>, String> {
    use tauri_plugin_dialog::DialogExt;
    let (tx, rx) = tokio::sync::oneshot::channel();
    app.dialog().file().pick_folder(move |folder| {
        let _ = tx.send(folder.and_then(|f| f.into_path().ok()));
    });
    Ok(rx.await.ok().flatten().map(|p| p.display().to_string()))
}
