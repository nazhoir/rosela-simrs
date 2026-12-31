// SPDX-License-Identifier: AGPL-3.0-or-later
import { expect, test } from 'bun:test';
import { rupiahInput, rupiahValue } from './money.js';

test('rupiah is typed with points for thousands and a comma for sen', () => {
	expect(rupiahInput('1.250.000,50')).toBe('1250000.50');
	expect(rupiahInput(' 75000 ')).toBe('75000');
	expect(rupiahInput('')).toBe('');
	expect(rupiahValue('1.250.000')).toBe(1250000);
	expect(rupiahValue('abc')).toBe(0);
});
