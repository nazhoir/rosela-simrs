// SPDX-License-Identifier: AGPL-3.0-or-later
import { describe, expect, test } from 'bun:test';
import { colors, cssVarName } from './index';

describe('tokens', () => {
	test('light and dark palettes have the same keys', () => {
		expect(Object.keys(colors.dark).sort()).toEqual(Object.keys(colors.light).sort());
	});

	test('colour values are hex', () => {
		for (const palette of Object.values(colors)) {
			for (const value of Object.values(palette)) expect(value).toMatch(/^#[0-9A-F]{6}$/);
		}
	});

	test('css variable names', () => {
		expect(cssVarName('cardForeground')).toBe('--card-foreground');
	});
});
