// SPDX-License-Identifier: AGPL-3.0-or-later
/// <reference types="bun" />
import { expect, test } from 'bun:test';
import { followEvents, parseEvents, type LiveEvent } from './index';

test('server-sent events are split into named events with JSON data', () => {
	const { events, rest } = parseEvents(
		': keep-alive\n\nevent: notification\ndata: {}\n\nevent: session.ended\ndata: {"session_ids":["a"]}\n\nevent: notif'
	);
	expect(events).toEqual([
		{ name: 'notification', data: {} },
		{ name: 'session.ended', data: { session_ids: ['a'] } }
	]);
	expect(rest).toBe('event: notif');
});

test('parseEvents splits a stream and keeps the unfinished rest', () => {
	const { events, rest } = parseEvents(
		'event: queue.called\ndata: {"queue_code":"PD-001"}\n\n: keep-alive\n\nevent: queue.cha'
	);
	expect(events).toEqual([{ name: 'queue.called', data: { queue_code: 'PD-001' } }]);
	expect(rest).toBe('event: queue.cha');
});

test('a stream reconnects after it closes and ends when open returns null', async () => {
	const answers = [new Response('event: a\ndata: 1\n\n'), null];
	const seen: LiveEvent[] = [];
	const log: string[] = [];
	await new Promise<void>((done) => {
		followEvents({
			open: async () => {
				const next = answers.shift() ?? null;
				if (!next) done();
				return next;
			},
			onOpen: () => log.push('open'),
			onClose: () => log.push('close'),
			onEvent: (e) => seen.push(e)
		});
	});
	expect(seen).toEqual([{ name: 'a', data: 1 }]);
	expect(log).toEqual(['open', 'close']);
});
