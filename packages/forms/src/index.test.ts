// SPDX-License-Identifier: AGPL-3.0-or-later
import { expect, test } from 'bun:test';
import {
	adminForm,
	fieldErrors,
	passwordChangeForm,
	tariffForm,
	unitForm,
	userForm
} from './index';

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

test('a new user needs a role and a long enough temporary password', () => {
	const bad = userForm.safeParse({
		username: 'Sari.P',
		display_name: 'Sari',
		temporary_password: 'pendek',
		role_ids: []
	});
	expect(bad.success).toBe(false);
	if (!bad.success)
		expect(fieldErrors(bad.error)).toEqual({
			temporary_password: 'auth.password_too_short',
			role_ids: 'iam.roles_required'
		});
});

test('a new password must be repeated and differ from the current one', () => {
	const same = passwordChangeForm.safeParse({
		current_password: 'kopi-hangat-pagi-1',
		new_password: 'kopi-hangat-pagi-1',
		new_password_confirm: 'kopi-hangat-pagi-1'
	});
	expect(same.success).toBe(false);
	if (!same.success)
		expect(fieldErrors(same.error)).toEqual({ new_password: 'auth.password_unchanged' });
	const typo = passwordChangeForm.safeParse({
		current_password: 'lama',
		new_password: 'teh-manis-hangat-9',
		new_password_confirm: 'teh-manis-hangat-8'
	});
	if (!typo.success)
		expect(fieldErrors(typo.error)).toEqual({ new_password_confirm: 'password.mismatch' });
	else throw new Error('a typo must fail');
});
