// SPDX-License-Identifier: AGPL-3.0-or-later
/// <reference types="bun" />
import { expect, test } from 'bun:test';
import { parseEvents } from './sse';

test('parseEvents splits a stream and keeps the unfinished rest', () => {
	const { events, rest } = parseEvents(
		'event: queue.called\ndata: {"queue_code":"PD-001"}\n\n: keep-alive\n\nevent: queue.cha'
	);
	expect(events).toEqual([{ name: 'queue.called', data: { queue_code: 'PD-001' } }]);
	expect(rest).toBe('event: queue.cha');
});
