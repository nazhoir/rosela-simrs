// SPDX-License-Identifier: AGPL-3.0-or-later
/** Splits a server-sent event stream into events. */
export function parseEvents(chunk: string): {
	events: { name: string; data: unknown }[];
	rest: string;
} {
	const events: { name: string; data: unknown }[] = [];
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
		try {
			events.push({ name, data: JSON.parse(data.join('\n')) });
		} catch {
			events.push({ name, data: data.join('\n') });
		}
	}
	return { events, rest };
}
