// SPDX-License-Identifier: AGPL-3.0-or-later
type Cell = string | number | null | undefined;

/** Rows as CSV; cells with a separator, a quote or a line break are quoted. */
export function toCsv(rows: Cell[][]): string {
	const cell = (value: Cell) => {
		const text = value === null || value === undefined ? '' : String(value);
		return /[",;\n]/.test(text) ? `"${text.replaceAll('"', '""')}"` : text;
	};
	return rows.map((row) => row.map(cell).join(',')).join('\n');
}

/** Saves CSV text as a file on the user's computer. */
export function downloadCsv(filename: string, text: string): void {
	downloadBlob(filename, new Blob([text], { type: 'text/csv;charset=utf-8' }));
}

/** Saves a file on the user's computer. */
export function downloadBlob(filename: string, blob: Blob): void {
	const url = URL.createObjectURL(blob);
	const a = document.createElement('a');
	a.href = url;
	a.download = filename;
	a.click();
	URL.revokeObjectURL(url);
}

/** The content of a file in Base64. */
export function readBase64(blob: Blob): Promise<string> {
	return new Promise((done, failed) => {
		const reader = new FileReader();
		// A data URL: the content follows the first comma.
		reader.onload = () => done(String(reader.result).split(',', 2)[1] ?? '');
		reader.onerror = () => failed(reader.error);
		reader.readAsDataURL(blob);
	});
}

/** Opens an outside page in a new tab that cannot reach back to Rosela. */
export function openExternal(url: string): void {
	window.open(url, '_blank', 'noopener,noreferrer');
}

const POLL_MS = 30_000;

/** Runs `load` now and then again and again; the returned function stops it. */
export function poll(load: () => unknown, every: number = POLL_MS): () => void {
	load();
	const timer = setInterval(load, every);
	return () => clearInterval(timer);
}
