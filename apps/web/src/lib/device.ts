// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * Device access with one interface for every client. Inside the Tauri
 * desktop or kiosk shell it calls Rust commands (receipt printer, serial
 * port); in a browser it falls back to the print dialog.
 */
type Invoke = (cmd: string, args?: Record<string, unknown>) => Promise<unknown>;

function tauriInvoke(): Invoke | null {
	const internals = (window as unknown as { __TAURI_INTERNALS__?: { invoke: Invoke } })
		.__TAURI_INTERNALS__;
	return internals?.invoke ?? null;
}

export const device = {
	isDesktop: () => tauriInvoke() !== null,

	/** Prints a receipt. `lines` are plain text lines for ESC/POS printers. */
	async printReceipt(lines: string[]): Promise<void> {
		const invoke = tauriInvoke();
		if (invoke) {
			await invoke('print_receipt', { lines });
			return;
		}
		window.print();
	}
};
