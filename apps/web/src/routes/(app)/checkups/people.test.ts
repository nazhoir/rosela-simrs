// SPDX-License-Identifier: AGPL-3.0-or-later
import { expect, test } from 'bun:test';
import { readPeople } from './people.js';

test('a list is read from a spreadsheet or typed by hand', () => {
	expect(readPeople('Satu\t0812\tP-1\r\nDua, , P-2\n\n; 0813\nTiga')).toEqual([
		{ full_name: 'Satu', phone: '0812', employee_no: 'P-1' },
		{ full_name: 'Dua', phone: undefined, employee_no: 'P-2' },
		{ full_name: 'Tiga', phone: undefined, employee_no: undefined }
	]);
});
