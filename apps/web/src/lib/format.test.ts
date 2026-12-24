// SPDX-License-Identifier: AGPL-3.0-or-later
/// <reference types="bun" />
import { expect, test } from 'bun:test';
import { formatDate, formatTime, sexShort } from './format';

test('dates and times in Indonesian', () => {
	expect(formatDate('1972-03-14')).toBe('14 Mar 1972');
	expect(formatTime('2026-12-24T01:12:00Z')).toBe('08.12');
	expect(formatTime(null)).toBe('-');
	expect(sexShort('female')).toBe('P');
});
