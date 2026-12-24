// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * Barcode scanners type like a keyboard, much faster than a person, and
 * end with Enter. This tells such a burst apart from typing so that a scan
 * works even when no field has focus. A scan into a field is left to the
 * field.
 */
export type ScanReader = {
	/** Feeds one key; returns the scanned text when a scan ended. */
	key(key: string, at: number): string | null;
};

export function scanReader(maxGapMs = 40, minLength = 6): ScanReader {
	let buffer = '';
	let last = 0;
	return {
		key(key, at) {
			if (at - last > maxGapMs) buffer = '';
			last = at;
			if (key === 'Enter') {
				const text = buffer;
				buffer = '';
				return text.length >= minLength ? text : null;
			}
			if (key.length === 1) buffer += key;
			return null;
		}
	};
}

/** Listens on the window for scans while no field has focus. */
export function listenForScans(onScan: (text: string) => void): () => void {
	const reader = scanReader();
	const handler = (e: KeyboardEvent) => {
		const t = e.target as HTMLElement | null;
		if (t && (t.tagName === 'INPUT' || t.tagName === 'TEXTAREA' || t.isContentEditable)) return;
		const text = reader.key(e.key, e.timeStamp);
		if (text) {
			e.preventDefault();
			onScan(text);
		}
	};
	window.addEventListener('keydown', handler);
	return () => window.removeEventListener('keydown', handler);
}
