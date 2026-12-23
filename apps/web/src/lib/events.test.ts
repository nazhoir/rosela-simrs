// SPDX-License-Identifier: AGPL-3.0-or-later
/// <reference types="bun" />
import { expect, test } from 'bun:test';
import { parseEvents } from './events';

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
