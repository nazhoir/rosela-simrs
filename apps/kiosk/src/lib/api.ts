// SPDX-License-Identifier: AGPL-3.0-or-later
// Requests made as the paired device (`Authorization: Device <token>`).
import { followEvents } from '@rosela/events';
import { errorText } from '@rosela/i18n';
import { TOKEN_KEY, base } from './device.svelte.js';

export type Result<T> = { data: T; error: null } | { data: null; error: string; status: number };

function deviceHeaders(): Record<string, string> {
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
	return followEvents({
		open: async (signal) => {
			const res = await fetch(`${base}${path}`, {
				headers: { Accept: 'text/event-stream', ...deviceHeaders() },
				signal
			});
			if (res.status !== 401) return res;
			localStorage.removeItem(TOKEN_KEY);
			location.reload();
			return null;
		},
		onOpen: () => onStatus(true),
		onEvent: (e) => onEvent(e.name, e.data),
		onClose: () => onStatus(false)
	});
}
