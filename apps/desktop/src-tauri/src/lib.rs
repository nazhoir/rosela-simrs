// SPDX-License-Identifier: AGPL-3.0-or-later
//! Desktop shell for registration counters and clinics. It loads the
//! static build of `apps/web` and adds what a browser cannot offer: a
//! receipt and ticket printer (ESC/POS, network or device) set up per
//! counter. The web code calls these commands through `device` in
//! `apps/web/src/lib/device.ts`. Barcode scanners need nothing here: they
//! type like a keyboard and the web app reads them.

use rosela_escpos::{Printer, print, test_page};
use std::path::PathBuf;
use tauri::{AppHandle, Manager};

fn settings_path(app: &AppHandle) -> Result<PathBuf, String> {
    let dir = app
        .path()
        .app_config_dir()
        .map_err(|e| format!("config directory: {e}"))?;
    std::fs::create_dir_all(&dir).map_err(|e| format!("config directory: {e}"))?;
    Ok(dir.join("printer.json"))
}

fn load(app: &AppHandle) -> Result<Option<Printer>, String> {
    let path = settings_path(app)?;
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
    std::fs::write(settings_path(&app)?, bytes).map_err(|e| format!("printer settings: {e}"))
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

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            get_printer,
            save_printer,
            print_receipt,
            print_test
        ])
        .run(tauri::generate_context!())
        .expect("error while running Rosela-SIMRS desktop");
}
