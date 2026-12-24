// SPDX-License-Identifier: AGPL-3.0-or-later
// Requests made as the paired device (`Authorization: Device <token>`).
import { errorText } from '@rosela/i18n';
import { TOKEN_KEY, base } from './device.svelte.js';
import { parseEvents } from './sse.js';

export type Result<T> = { data: T; error: null } | { data: null; error: string; status: number };

export function deviceHeaders(): Record<string, string> {
	const token = localStorage.getItem(TOKEN_KEY);
	return token ? { Authorization: `Device ${token}` } : {};
}

/** A JSON request as the device; errors come back as Indonesian text. */
export async function call<T>(path: string, body?: unknown): Promise<Result<T>> {
	try {
		const res = await fetch(`${base}${path}`, {
			method: body === undefined ? 'GET' : 'POST',
			headers: {
				...deviceHeaders(),
				...(body === undefined ? {} : { 'content-type': 'application/json' })
			},
			body: body === undefined ? undefined : JSON.stringify(body)
		});
		const json: unknown = res.status === 204 ? null : await res.json();
		if (res.ok) return { data: json as T, error: null };
		return { data: null, error: errorText(json), status: res.status };
	} catch (e) {
		return { data: null, error: errorText(e), status: 0 };
	}
}

/**
 * Follows a device event stream and reconnects after a pause. `onStatus`
 * tells whether the stream is open, so the screen can say it is offline
 * while still showing the last numbers.
 */
export function follow(
	path: string,
	onEvent: (name: string, data: unknown) => void,
	onStatus: (online: boolean) => void
): () => void {
	const abort = new AbortController();
	let stopped = false;
	void (async () => {
		let pause = 1000;
		while (!stopped) {
			try {
				const res = await fetch(`${base}${path}`, {
					headers: { Accept: 'text/event-stream', ...deviceHeaders() },
					signal: abort.signal
				});
				if (res.status === 401) {
					localStorage.removeItem(TOKEN_KEY);
					location.reload();
					return;
				}
				if (!res.ok || !res.body) throw new Error(String(res.status));
				onStatus(true);
				pause = 1000;
				const reader = res.body.pipeThrough(new TextDecoderStream()).getReader();
				let buffer = '';
				for (;;) {
					const { value, done } = await reader.read();
					if (done) break;
					const { events, rest } = parseEvents(buffer + value);
					buffer = rest;
					for (const e of events) onEvent(e.name, e.data);
				}
			} catch {
				if (stopped) return;
			}
			onStatus(false);
			await new Promise((r) => setTimeout(r, pause));
			pause = Math.min(pause * 2, 30_000);
		}
	})();
	return () => {
		stopped = true;
		abort.abort();
	};
}
