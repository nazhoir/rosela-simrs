// SPDX-License-Identifier: AGPL-3.0-or-later
/// <reference types="bun" />
import { expect, test } from 'bun:test';
import { callText } from './announce';

test('calls read letters and digits one by one', () => {
	expect(callText('PD-015', 'Poli Penyakit Dalam')).toBe(
		'Nomor antrean P D nol satu lima, silakan ke Poli Penyakit Dalam'
	);
});
