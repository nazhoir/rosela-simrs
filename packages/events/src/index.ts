// SPDX-License-Identifier: AGPL-3.0-or-later
// Live events of the API (server-sent events), read with fetch so a client
// can send its own Authorization header. Used by the web app and the kiosk.

export interface LiveEvent {
	name: string;
	data: unknown;
}

const FIRST_PAUSE_MS = 1000;
const LONGEST_PAUSE_MS = 30_000;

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

export interface EventStream {
	/** Sends the request; null ends the stream for good (signed out). */
	open: (signal: AbortSignal) => Promise<Response | null>;
	onOpen?: () => void;
	onEvent: (event: LiveEvent) => void;
	/** The connection ended; another attempt follows after a pause. */
	onClose?: () => void;
}

/**
 * Follows a stream and reconnects after a growing pause; the returned
 * function stops it. Events sent while it was closed are not repeated.
 */
export function followEvents(stream: EventStream): () => void {
	const abort = new AbortController();
	let stopped = false;
	void (async () => {
		let pause = FIRST_PAUSE_MS;
		while (!stopped) {
			try {
				const res = await stream.open(abort.signal);
				if (!res) return;
				if (!res.ok || !res.body) throw new Error(`event stream: ${res.status}`);
				stream.onOpen?.();
				pause = FIRST_PAUSE_MS;
				const reader = res.body.pipeThrough(new TextDecoderStream()).getReader();
				let buffer = '';
				for (;;) {
					const { value, done } = await reader.read();
					if (done) break;
					const { events, rest } = parseEvents(buffer + value);
					buffer = rest;
					for (const event of events) stream.onEvent(event);
				}
			} catch {
				if (stopped) return;
			}
			stream.onClose?.();
			await new Promise((r) => setTimeout(r, pause));
			pause = Math.min(pause * 2, LONGEST_PAUSE_MS);
		}
	})();
	return () => {
		stopped = true;
		abort.abort();
	};
}
