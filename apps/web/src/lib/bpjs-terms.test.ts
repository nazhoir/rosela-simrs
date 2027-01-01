// SPDX-License-Identifier: AGPL-3.0-or-later
import { expect, test } from 'bun:test';
import { termsOf } from './bpjs-terms.js';

test('codes and names are found under either naming', () => {
	expect(termsOf({ columns: ['nama', 'kode'], rows: [['Penyakit Dalam', 'INT']] })).toEqual([
		{ code: 'INT', name: 'Penyakit Dalam' }
	]);
	expect(
		termsOf({
			columns: ['kdSadar', 'nmSadar'],
			rows: [
				['01', 'Compos mentis'],
				['', 'x']
			]
		})
	).toEqual([{ code: '01', name: 'Compos mentis' }]);
	expect(termsOf({ columns: [], rows: [] })).toEqual([]);
});
