// SPDX-License-Identifier: AGPL-3.0-or-later
import { expect, test } from 'bun:test';
import { next, remaining } from './supplies.js';

test('a document leads to the next one only when it may', () => {
	const at = (kind: 'request' | 'proposal' | 'order', status: 'submitted' | 'approved' | 'open') =>
		next({ kind, status, domain: 'general' });
	expect(at('request', 'submitted')).toBeNull();
	expect(at('request', 'approved')).toBe('issue');
	expect(at('proposal', 'approved')).toBe('order');
	expect(at('order', 'open')).toBe('receipt');
	expect(next({ kind: 'order', status: 'open', domain: 'pharmacy' })).toBeNull();
});

test('what is left counts from what was granted', () => {
	const line = { quantity: '10.00', approved: '6.00', fulfilled: '2.00' };
	expect(remaining(line as Parameters<typeof remaining>[0])).toBe(4);
	expect(remaining({ ...line, fulfilled: '7.00' } as Parameters<typeof remaining>[0])).toBe(0);
});
