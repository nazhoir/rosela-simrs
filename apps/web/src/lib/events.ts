// SPDX-License-Identifier: AGPL-3.0-or-later
// The signed-in user's live events (`GET /api/v1/events`, server-sent
// events), read with fetch so the desktop shell can send its bearer token.
// The stream reconnects after a pause; events sent while it was closed are
// not repeated, so `onReconnect` reloads what the page shows.
import { api, apiBase, authHeaders } from './api.js';

export interface LiveEvent {
	name: string;
	data: unknown;
}

export interface LiveEventHandlers {
	onEvent: (event: LiveEvent) => void;
	onReconnect?: () => void;
}

/** Splits a server-sent event stream into events (comments are skipped). */
export function parseEvents(chunk: string): { events: LiveEvent[]; rest: string } {
	const events: LiveEvent[] = [];
	const blocks = chunk.replace(/\r\n/g, '\n').split('\n\n');
	const rest = blocks.pop() ?? '';
	for (const block of blocks) {
		let name = 'message';
		const data: string[] = [];
		for (const line of block.split('\n')) {
			if (line.startsWith('event:')) name = line.slice(6).trim();
			else if (line.startsWith('data:')) data.push(line.slice(5).trimStart());
		}
		if (data.length === 0) continue;
		let parsed: unknown = data.join('\n');
		try {
			parsed = JSON.parse(parsed as string);
		} catch {
			// Plain text data stays a string.
		}
		events.push({ name, data: parsed });
	}
	return { events, rest };
}

/**
 * Starts a stream (the user's own events, or another stream such as a
 * facility's queue); the returned function stops it.
 */
export function connectEvents(
	handlers: LiveEventHandlers,
	path: string = '/api/v1/events'
): () => void {
	const abort = new AbortController();
	let stopped = false;
	void (async () => {
		let first = true;
		let pause = 1000;
		while (!stopped) {
			try {
				// A cheap call first, so the desktop shell refreshes its token.
				const me = await api.GET('/api/v1/auth/me');
				if (me.response.status === 401) return;
				const res = await fetch(`${apiBase}${path}`, {
					headers: { Accept: 'text/event-stream', ...authHeaders() },
					credentials: 'include',
					signal: abort.signal
				});
				if (res.status === 401) return;
				if (!res.ok || !res.body) throw new Error(`event stream: ${res.status}`);
				if (!first) handlers.onReconnect?.();
				first = false;
				pause = 1000;
				const reader = res.body.pipeThrough(new TextDecoderStream()).getReader();
				let buffer = '';
				for (;;) {
					const { value, done } = await reader.read();
					if (done) break;
					const { events, rest } = parseEvents(buffer + value);
					buffer = rest;
					for (const event of events) handlers.onEvent(event);
				}
			} catch {
				if (stopped) return;
			}
			await new Promise((r) => setTimeout(r, pause));
			pause = Math.min(pause * 2, 30_000);
		}
	})();
	return () => {
		stopped = true;
		abort.abort();
	};
}
