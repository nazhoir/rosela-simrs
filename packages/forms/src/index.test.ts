// SPDX-License-Identifier: AGPL-3.0-or-later
import { expect, test } from 'bun:test';
import { adminForm, fieldErrors, tariffForm, unitForm } from './index';

test('unit codes are upper-cased and validated', () => {
	expect(unitForm.parse({ code: 'poli-umum', name: 'Poli Umum', kind: 'outpatient' }).code).toBe(
		'POLI-UMUM'
	);
	const bad = unitForm.safeParse({ code: '-x', name: '', kind: 'outpatient' });
	expect(bad.success).toBe(false);
	if (!bad.success)
		expect(fieldErrors(bad.error)).toEqual({
			code: 'common.code_invalid',
			name: 'common.required'
		});
});

test('tariff amounts stay decimal strings', () => {
	expect(tariffForm.safeParse({ code: 'K1', name: 'Konsul', amount: '75000.50' }).success).toBe(
		true
	);
	expect(tariffForm.safeParse({ code: 'K1', name: 'Konsul', amount: '1.234' }).success).toBe(false);
});

test('admin passwords must match', () => {
	const r = adminForm.safeParse({
		username: 'Admin',
		display_name: 'A',
		password: 'x'.repeat(12),
		password_confirm: 'y'.repeat(12)
	});
	expect(r.success).toBe(false);
	if (!r.success) expect(fieldErrors(r.error).password_confirm).toBe('form.password_mismatch');
});
