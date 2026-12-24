// SPDX-License-Identifier: AGPL-3.0-or-later
import { describe, expect, test } from 'bun:test';
import { cpptLine, parseNumber, vitalsLine } from './format';

describe('mobile formatting', () => {
	test('vitals leave out what is missing', () => {
		expect(vitalsLine({ systolic: 130, diastolic: 85, temperature: '36.8' })).toBe(
			'TD 130/85 · S 36,8 °C'
		);
		expect(vitalsLine(null)).toBe('');
	});

	test('the CPPT line puts an open draft first', () => {
		expect(cpptLine({ notes_signed: 2, my_draft: true })).toContain('Draf');
		expect(cpptLine({ notes_signed: 0, my_draft: false })).toBe('Belum ada CPPT');
	});

	test('numbers take a comma', () => {
		expect(parseNumber('36,8')).toBe(36.8);
		expect(parseNumber(' ')).toBeNull();
		expect(parseNumber('abc')).toBe('invalid');
	});
});
