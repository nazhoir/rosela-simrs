// SPDX-License-Identifier: AGPL-3.0-or-later
import { messages } from '@rosela/i18n';
import { expect, test } from 'bun:test';
import { measureText, numberText, presets, valueText } from './pivot.js';

const dimension = (code: string, labels?: string) => ({
	code,
	labels,
	values: [],
	personal: false
});

test('values read as names and dates', () => {
	expect(valueText(dimension('payer', 'payer'), 'bpjs')).toBe('BPJS Kesehatan (JKN)');
	expect(valueText(dimension('month'), '2026-03')).toBe('Mar 2026');
	expect(valueText(dimension('hour'), '09')).toBe('09.00');
	expect(valueText(dimension('unit'), null)).toBe('Tidak dicatat');
});

test('numbers read with their unit', () => {
	expect(measureText({ code: 'wait_median', unit: 'minutes' })).toBe(
		'Waktu tunggu, median (menit)'
	);
	expect(numberText(1234567.8, 'money')).toBe('1.234.568');
	expect(numberText(12.34, 'minutes')).toBe('12,3');
	expect(numberText(null, 'count')).toBe('');
});

test('everything a ready-made report uses has a name', () => {
	for (const p of presets) {
		const used = [
			`pivot.dataset.${p.dataset}`,
			...[...(p.rows ?? []), ...(p.column ? [p.column] : [])].map((d) => `pivot.dimension.${d}`),
			...p.measures.map((m) => `pivot.measure.${m}`)
		];
		for (const key of used) expect(messages).toHaveProperty([key]);
	}
});
