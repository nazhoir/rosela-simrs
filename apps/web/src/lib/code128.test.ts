// SPDX-License-Identifier: AGPL-3.0-or-later
import { describe, expect, test } from 'bun:test';
import { QUIET, code128, symbols } from './code128';

/** Reads the bars back as a scanner does: by the widths alone. */
function read(text: string): string {
	const { bars, width } = code128(text);
	return bars
		.map((b, i) => `${b.w}${(bars[i + 1]?.x ?? width - QUIET) - b.x - b.w || ''}`)
		.join('');
}

describe('code128', () => {
	test('counts the check symbol', () => {
		// 104 + P·1 + J·2 + J·3 + 1·4 ... = 879, and 879 mod 103 is 55.
		expect(symbols('PJJ123C')).toEqual([104, 48, 42, 42, 17, 18, 19, 35, 55]);
	});
	test('every symbol is 11 wide and like no other', () => {
		const seen = new Set<string>();
		for (let c = 32; c < 127; c++) {
			const symbol = read(String.fromCharCode(c)).slice(6, 12);
			const sum = [...symbol].reduce((s, d) => s + Number(d), 0);
			const bars = Number(symbol[0]) + Number(symbol[2]) + Number(symbol[4]);
			expect(sum).toBe(11);
			expect(bars % 2).toBe(0);
			seen.add(symbol);
		}
		expect(seen.size).toBe(95);
	});
	test('starts, stops and leaves space beside it', () => {
		const { bars, width } = code128('ABC234XYZ789');
		expect(read('ABC234XYZ789')).toStartWith('211214');
		expect(read('ABC234XYZ789')).toEndWith('2331112');
		expect(bars[0]!.x).toBe(QUIET);
		// Start, 12 letters and check at 11 each, the stop at 13.
		expect(width).toBe(14 * 11 + 13 + 2 * QUIET);
	});
	test('refuses what the code set lacks', () => {
		expect(() => code128('')).toThrow();
		expect(() => code128('é')).toThrow();
	});
});
