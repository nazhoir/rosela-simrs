// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * Device access with one interface for every client. Inside the Tauri
 * desktop shell it calls Rust commands (the counter's ESC/POS printer); in
 * a browser it falls back to the print dialog.
 */
type Invoke = (cmd: string, args?: Record<string, unknown>) => Promise<unknown>;

function tauriInvoke(): Invoke | null {
	if (typeof window === 'undefined') return null;
	const internals = (window as unknown as { __TAURI_INTERNALS__?: { invoke: Invoke } })
		.__TAURI_INTERNALS__;
	return internals?.invoke ?? null;
}

/** Where the counter's printer is, as the desktop shell stores it. */
export type PrinterTarget =
	{ kind: 'network'; host: string; port: number } | { kind: 'device'; path: string };

export type Printer = {
	target: PrinterTarget;
	paper: 'mm58' | 'mm80';
	cut: boolean;
};

export const device = {
	isDesktop: () => tauriInvoke() !== null,

	/**
	 * Prints receipt markup (see `crates/escpos`) on the counter's printer.
	 * In a browser it opens the print dialog instead.
	 */
	async printReceipt(lines: string[]): Promise<void> {
		const invoke = tauriInvoke();
		if (invoke) {
			await invoke('print_receipt', { lines });
			return;
		}
		window.print();
	},

	async getPrinter(): Promise<Printer | null> {
		const invoke = tauriInvoke();
		return invoke ? ((await invoke('get_printer')) as Printer | null) : null;
	},

	async savePrinter(printer: Printer): Promise<void> {
		const invoke = tauriInvoke();
		if (!invoke) throw new Error('Pengaturan printer hanya ada di aplikasi desktop.');
		await invoke('save_printer', { printer });
	},

	async printTest(printer: Printer): Promise<void> {
		const invoke = tauriInvoke();
		if (!invoke) throw new Error('Uji printer hanya ada di aplikasi desktop.');
		await invoke('print_test', { printer });
	}
};
