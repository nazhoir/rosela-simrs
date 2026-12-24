// SPDX-License-Identifier: AGPL-3.0-or-later
//! Kiosk shell: one full-screen window without decorations. Full-screen
//! mode alone is not a lock-down; use the operating system's kiosk mode as
//! well (Assigned Access on Windows, a kiosk session on Linux).
//!
//! The ticket printer is set up in `printer.json` in the app's
//! configuration directory (see `docs/devices.md`); a kiosk has no
//! keyboard for a settings screen.

use rosela_escpos::{Printer, print};
use tauri::{AppHandle, Manager};

fn load(app: &AppHandle) -> Result<Printer, String> {
    let dir = app
        .path()
        .app_config_dir()
        .map_err(|e| format!("config directory: {e}"))?;
    let bytes = std::fs::read(dir.join("printer.json"))
        .map_err(|_| "ticket printer is not configured on this device".to_owned())?;
    serde_json::from_slice(&bytes).map_err(|e| format!("printer settings: {e}"))
}

/// Prints a queue ticket in the receipt markup (see `rosela-escpos`).
#[tauri::command]
async fn print_ticket(app: AppHandle, lines: Vec<String>) -> Result<(), String> {
    let printer = load(&app)?;
    tauri::async_runtime::spawn_blocking(move || print(&printer, &lines))
        .await
        .map_err(|e| e.to_string())?
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![print_ticket])
        .run(tauri::generate_context!())
        .expect("error while running Rosela-SIMRS kiosk");
}
