// SPDX-License-Identifier: AGPL-3.0-or-later
type Invoke = (cmd: string, args?: Record<string, unknown>) => Promise<unknown>;

/**
 * Prints a ticket: in the kiosk shell on the thermal printer (ESC/POS markup
 * of crates/escpos), in a browser through the print dialog.
 */
export async function printLines(lines: string[]): Promise<void> {
	const shell = window as unknown as { __TAURI_INTERNALS__?: { invoke: Invoke } };
	const invoke = shell.__TAURI_INTERNALS__?.invoke;
	if (!invoke) {
		// The ticket must be on the screen before the browser prints it.
		setTimeout(() => window.print(), 300);
		return;
	}
	try {
		await invoke('print_ticket', { lines });
	} catch {
		// No printer answered: the ticket stays on the screen.
	}
}
