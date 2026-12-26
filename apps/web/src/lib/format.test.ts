// SPDX-License-Identifier: AGPL-3.0-or-later
/// <reference types="bun" />
import { expect, test } from 'bun:test';
import { formatDate, formatDay, formatTime, readNumber, sexShort } from './format';

test('dates and times in Indonesian', () => {
	expect(formatDate('1972-03-14')).toBe('14 Mar 1972');
	expect(formatTime('2026-12-24T01:12:00Z')).toBe('08.12');
	expect(formatTime(null)).toBe('-');
	expect(sexShort('female')).toBe('P');
});

test('the day of a timestamp is the day in WIB', () => {
	expect(formatDay('2026-12-25T17:30:00Z')).toBe('26 Des 2026');
	expect(formatDay(null)).toBe('-');
});

test('typed numbers', () => {
	expect(readNumber(' 36,8 ')).toBe(36.8);
	expect(readNumber('')).toBeUndefined();
	expect(readNumber(null)).toBeUndefined();
	expect(readNumber('12x')).toBeNaN();
});
