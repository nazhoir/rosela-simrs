// SPDX-License-Identifier: AGPL-3.0-or-later
//! Desktop shell for registration counters and clinics. It loads the
//! static build of `apps/web` and adds what a browser cannot offer:
//!
//! - a receipt and ticket printer (ESC/POS, network or device) set up per
//!   counter, through `device` in `apps/web/src/lib/device.ts`. Barcode
//!   scanners need nothing here: they type like a keyboard;
//! - two ways to run, chosen on first start and kept on this computer
//!   (`mode.json`): connect to the hospital's server, or the single-PC
//!   mode, where the app runs the server and its database itself
//!   (`local.rs`), for a small practice with one computer;
//! - updates of the app itself (`update.rs`).
//!
//! The web app learns the mode and the API address from
//! `window.__ROSELA_DESKTOP__`, set before its scripts run.

mod local;
mod update;

use rosela_escpos::{Printer, print, test_page};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use tauri::{AppHandle, Manager, RunEvent, WebviewUrl, WebviewWindowBuilder};

fn config_file(app: &AppHandle, name: &str) -> Result<PathBuf, String> {
    let dir = app
        .path()
        .app_config_dir()
        .map_err(|e| format!("config directory: {e}"))?;
    std::fs::create_dir_all(&dir).map_err(|e| format!("config directory: {e}"))?;
    Ok(dir.join(name))
}

fn load(app: &AppHandle) -> Result<Option<Printer>, String> {
    let path = config_file(app, "printer.json")?;
    match std::fs::read(&path) {
        Ok(bytes) => serde_json::from_slice(&bytes)
            .map(Some)
            .map_err(|e| format!("printer settings: {e}")),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(format!("printer settings: {e}")),
    }
}

/// The printer of this counter, if one was set up.
#[tauri::command]
fn get_printer(app: AppHandle) -> Result<Option<Printer>, String> {
    load(&app)
}

/// Saves the printer of this counter on this computer.
#[tauri::command]
fn save_printer(app: AppHandle, printer: Printer) -> Result<(), String> {
    let bytes = serde_json::to_vec_pretty(&printer).map_err(|e| e.to_string())?;
    std::fs::write(config_file(&app, "printer.json")?, bytes)
        .map_err(|e| format!("printer settings: {e}"))
}

/// Prints lines of the receipt markup (see `rosela-escpos`).
#[tauri::command]
async fn print_receipt(app: AppHandle, lines: Vec<String>) -> Result<(), String> {
    let printer = load(&app)?.ok_or("receipt printer is not configured on this device")?;
    tauri::async_runtime::spawn_blocking(move || print(&printer, &lines))
        .await
        .map_err(|e| e.to_string())?
}

/// Prints a test page with the given settings, before saving them.
#[tauri::command]
async fn print_test(printer: Printer) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || print(&printer, &test_page()))
        .await
        .map_err(|e| e.to_string())?
}

/// How this computer runs Rosela.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "mode", rename_all = "snake_case")]
enum Mode {
    /// The app runs the server and its database on this computer.
    Local,
    /// The app connects to the hospital's server.
    Remote { server_url: String },
}

fn read_mode(app: &AppHandle) -> Option<Mode> {
    let path = config_file(app, "mode.json").ok()?;
    let bytes = std::fs::read(path).ok()?;
    serde_json::from_slice(&bytes).ok()
}

/// A server address the web view may call: HTTPS, without a path.
fn normalize_server_url(input: &str) -> Result<String, String> {
    let url = input.trim().trim_end_matches('/');
    let rest = url
        .strip_prefix("https://")
        .ok_or("the server address must start with https://")?;
    if rest.is_empty() || rest.contains(['/', '?', '#', ' ', '@']) {
        return Err("the server address must be https:// and a host name, without a path".into());
    }
    Ok(url.to_string())
}

/// Stops the single-PC server, if this app runs one.
async fn stop_local(app: &AppHandle) -> Result<(), String> {
    if let Some(local) = app.try_state::<local::Local>()
        && let Some(server) = local.take_server().await
    {
        server.stop().await.map_err(|e| format!("{e:#}"))?;
    }
    Ok(())
}

/// Saves the mode chosen on the first start (or changed later) and starts
/// the app again in it. Data of the single-PC mode is kept.
#[tauri::command]
async fn set_mode(app: AppHandle, mode: String, server_url: Option<String>) -> Result<(), String> {
    let mode = match mode.as_str() {
        "local" => Mode::Local,
        "remote" => Mode::Remote {
            server_url: normalize_server_url(server_url.as_deref().unwrap_or_default())?,
        },
        _ => return Err("unknown mode".into()),
    };
    let bytes = serde_json::to_vec_pretty(&mode).map_err(|e| e.to_string())?;
    std::fs::write(config_file(&app, "mode.json")?, bytes)
        .map_err(|e| format!("mode settings: {e}"))?;
    stop_local(&app).await?;
    app.restart()
}

/// Starts the app again, for example after the server failed to start.
#[tauri::command]
async fn restart_app(app: AppHandle) {
    if let Err(err) = stop_local(&app).await {
        tracing::warn!(error = %err, "stopping before the restart failed");
    }
    app.restart()
}

#[derive(Serialize)]
struct Boot<'a> {
    mode: Option<&'a str>,
    /// Where the web app sends API requests; null until a mode is chosen.
    api_url: Option<String>,
    /// The address this build was made for, offered when choosing a mode.
    default_server_url: Option<&'a str>,
    version: &'a str,
}

fn init_logging(app: &AppHandle) {
    let Ok(dir) = local::data_dir(app).map(|d| d.join("logs")) else {
        return;
    };
    if std::fs::create_dir_all(&dir).is_err() {
        return;
    }
    let path = dir.join("desktop.log");
    // Keep one older file instead of growing without end.
    if std::fs::metadata(&path).is_ok_and(|m| m.len() > 10 * 1024 * 1024) {
        let _ = std::fs::rename(&path, dir.join("desktop.old.log"));
    }
    let Ok(file) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
    else {
        return;
    };
    let filter = tracing_subscriber::EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info"));
    let _ = tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_ansi(false)
        .with_writer(std::sync::Mutex::new(file))
        .try_init();
}

/// Ends the app properly (stopping the database) when the system asks it
/// to quit, for example at log-out, instead of leaving PostgreSQL running.
fn exit_on_signal(app: AppHandle) {
    #[cfg(unix)]
    tauri::async_runtime::spawn(async move {
        use tokio::signal::unix::{SignalKind, signal};
        let (Ok(mut term), Ok(mut int)) = (
            signal(SignalKind::terminate()),
            signal(SignalKind::interrupt()),
        ) else {
            return;
        };
        tokio::select! {
            _ = term.recv() => {}
            _ = int.recv() => {}
        }
        tracing::info!("asked to quit by the system");
        app.exit(0);
    });
    #[cfg(not(unix))]
    let _ = app;
}

fn setup(app: &mut tauri::App) -> Result<(), Box<dyn std::error::Error>> {
    let handle = app.handle().clone();
    init_logging(&handle);
    let mode = read_mode(&handle);
    app.manage(update::Progress::default());
    // A single-PC update is only done once its server runs.
    update::settle(&handle, mode != Some(Mode::Local));
    exit_on_signal(handle.clone());
    let api_url = match &mode {
        Some(Mode::Local) => {
            let local = local::launch(&handle)?;
            let url = local.api_url.clone();
            app.manage(local);
            Some(url)
        }
        Some(Mode::Remote { server_url }) => Some(server_url.clone()),
        None => None,
    };
    // The release's version: the workflow stamps it into tauri.conf.json.
    let version = handle.package_info().version.to_string();
    let boot = Boot {
        mode: mode.as_ref().map(|m| match m {
            Mode::Local => "local",
            Mode::Remote { .. } => "remote",
        }),
        api_url,
        default_server_url: option_env!("VITE_ROSELA_API_URL"),
        version: &version,
    };
    let script = format!(
        "window.__ROSELA_DESKTOP__ = Object.freeze({});",
        serde_json::to_string(&boot)?
    );
    WebviewWindowBuilder::new(app, "main", WebviewUrl::App("index.html".into()))
        .title("Rosela-SIMRS")
        .inner_size(1280.0, 800.0)
        .min_inner_size(1024.0, 640.0)
        .initialization_script(&script)
        .build()?;
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let app = tauri::Builder::default()
        // A second copy would fight over the database: show the first one.
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.unminimize();
                let _ = window.set_focus();
            }
        }))
        .plugin(tauri_plugin_dialog::init())
        .plugin(
            tauri_plugin_updater::Builder::new()
                .pubkey(rosela_release::PUBLIC_KEY.unwrap_or_default())
                .build(),
        )
        .setup(setup)
        .invoke_handler(tauri::generate_handler![
            get_printer,
            save_printer,
            print_receipt,
            print_test,
            set_mode,
            restart_app,
            local::local_status,
            local::local_backups,
            local::local_backup_now,
            local::local_restore,
            local::local_settings,
            local::local_save_settings,
            local::local_pick_backup_dir,
            update::app_update_status,
            update::app_update_check,
            update::app_update_install,
            update::app_update_go_back
        ])
        .build(tauri::generate_context!())
        .expect("error while building Rosela-SIMRS desktop");
    app.run(|handle, event| {
        if let RunEvent::Exit = event {
            local::shutdown(handle);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn server_url_must_be_https_without_a_path() {
        assert_eq!(
            normalize_server_url(" https://simrs.rs.example/ ").as_deref(),
            Ok("https://simrs.rs.example")
        );
        assert!(normalize_server_url("http://simrs.rs.example").is_err());
        assert!(normalize_server_url("https://simrs.rs.example/api").is_err());
        assert!(normalize_server_url("https://").is_err());
    }

    #[test]
    fn mode_file_round_trips() {
        let remote = Mode::Remote {
            server_url: "https://simrs.rs.example".into(),
        };
        let json = serde_json::to_string(&remote).unwrap_or_default();
        assert_eq!(
            json,
            r#"{"mode":"remote","server_url":"https://simrs.rs.example"}"#
        );
        assert_eq!(
            serde_json::from_str::<Mode>(r#"{"mode":"local"}"#).ok(),
            Some(Mode::Local)
        );
    }
}
