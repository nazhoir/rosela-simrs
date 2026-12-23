// SPDX-License-Identifier: AGPL-3.0-or-later
//! Kiosk shell: one full-screen window without decorations. Full-screen
//! mode alone is not a lock-down; use the operating system's kiosk mode as
//! well (Assigned Access on Windows, a kiosk session on Linux).

/// Prints a queue ticket. The printer driver arrives in phase 1.
#[tauri::command]
fn print_ticket(lines: Vec<String>) -> Result<(), String> {
    if lines.is_empty() {
        return Err("nothing to print".into());
    }
    Err("ticket printer is not configured on this device".into())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![print_ticket])
        .run(tauri::generate_context!())
        .expect("error while running Rosela-SIMRS kiosk");
}
