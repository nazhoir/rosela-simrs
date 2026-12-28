// SPDX-License-Identifier: AGPL-3.0-or-later
/// <reference types="bun" />
import { expect, test } from 'bun:test';
import { toCsv } from './browser';

test('CSV cells are quoted only when they need it', () => {
	expect(
		toCsv([
			['bangsal', 'BOR'],
			['Melati, lantai 2', 81.5],
			['"VIP"', null]
		])
	).toBe('bangsal,BOR\n"Melati, lantai 2",81.5\n"""VIP""",');
});
