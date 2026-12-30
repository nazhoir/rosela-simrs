// SPDX-License-Identifier: AGPL-3.0-or-later
/// <reference types="bun" />
import { afterEach, expect, test } from 'bun:test';
import { printLines } from './print';

const globals = globalThis as { window?: unknown };
afterEach(() => {
	delete globals.window;
});

test('the kiosk shell prints the lines on the thermal printer', async () => {
	const calls: unknown[][] = [];
	globals.window = {
		__TAURI_INTERNALS__: { invoke: async (...args: unknown[]) => calls.push(args) }
	};
	await printLines(['# A-001']);
	expect(calls).toEqual([['print_ticket', { lines: ['# A-001'] }]]);
});

test('a printer that does not answer is not an error', async () => {
	globals.window = {
		__TAURI_INTERNALS__: { invoke: () => Promise.reject(new Error('no printer')) }
	};
	await printLines(['# A-001']);
});

test('a browser opens its print dialog', async () => {
	const printed = new Promise<void>((done) => {
		globals.window = { print: done };
	});
	await printLines(['# A-001']);
	await printed;
});
