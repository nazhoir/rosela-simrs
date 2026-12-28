// SPDX-License-Identifier: AGPL-3.0-or-later
/// <reference types="bun" />
import { expect, test } from 'bun:test';
import { countByStatus, flagTone, worklist } from './orders';

const orders = [
	{ id: 1, status: 'ordered', priority: 'routine' },
	{ id: 2, status: 'validated', priority: 'routine' },
	{ id: 3, status: 'ordered', priority: 'urgent' }
] as const;

test('urgent orders come first and the filter keeps one status', () => {
	expect(worklist([...orders], 'all').map((o) => o.id)).toEqual([3, 1, 2]);
	expect(worklist([...orders], 'ordered').map((o) => o.id)).toEqual([3, 1]);
});

test('every filter has its count', () => {
	const filters = [
		['all', 'Semua'],
		['ordered', 'Diminta'],
		['collected', 'Diambil']
	] as const;
	expect(countByStatus<string>(filters, [...orders])).toEqual({ all: 3, ordered: 2, collected: 0 });
});

test('critical results stand out from other abnormal ones', () => {
	expect(['normal', 'high', 'critical_low'].map(flagTone)).toEqual([
		'neutral',
		'primary',
		'danger'
	]);
});
