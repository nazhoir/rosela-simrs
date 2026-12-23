// SPDX-License-Identifier: AGPL-3.0-or-later
//! Desktop shell. It loads the static build of `apps/web` and adds device
//! commands that a browser cannot offer. The web code calls them through
//! `device.printReceipt()` in `apps/web/src/lib/device.ts`.

/// Prints receipt lines on an ESC/POS printer.
///
/// Phase 0 only defines the command and its permission. The printer driver
/// (USB, serial or network, configured per counter) arrives with the
/// registration module in phase 1.
#[tauri::command]
fn print_receipt(lines: Vec<String>) -> Result<(), String> {
    if lines.is_empty() {
        return Err("nothing to print".into());
    }
    Err("receipt printer is not configured on this device".into())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![print_receipt])
        .run(tauri::generate_context!())
        .expect("error while running Rosela-SIMRS desktop");
}
