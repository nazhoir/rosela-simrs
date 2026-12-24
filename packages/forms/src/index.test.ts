// SPDX-License-Identifier: AGPL-3.0-or-later
import { expect, test } from 'bun:test';
import {
	adminForm,
	drugForm,
	fieldErrors,
	passwordChangeForm,
	tariffForm,
	unitForm,
	patientForm,
	scheduleForm,
	stockQuantity,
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

test('patientForm needs a NIK or the reason there is none', () => {
	const base = { full_name: 'Pasien Contoh', birth_date: '1972-03-14', sex: 'female' };
	expect(patientForm.safeParse(base).success).toBe(false);
	expect(patientForm.safeParse({ ...base, nik: '3301 0101 0101 0001' }).data?.nik).toBe(
		'3301010101010001'
	);
	expect(patientForm.safeParse({ ...base, nik_absent_reason: 'newborn' }).success).toBe(true);
	const foreigner = patientForm.safeParse({ ...base, nik_absent_reason: 'foreign_national' });
	expect(foreigner.success).toBe(false);
	const empty = patientForm.parse({ ...base, nik: '', nik_absent_reason: 'newborn', religion: '' });
	expect(empty.religion).toBeUndefined();
	expect(empty.nik).toBeUndefined();
});

test('scheduleForm checks the hours', () => {
	const s = { unit_id: 'u', employee_id: 'e', weekday: '1', starts_at: '12:00', ends_at: '08:00' };
	expect(scheduleForm.safeParse(s).success).toBe(false);
	expect(scheduleForm.parse({ ...s, ends_at: '14:00', quota: '' }).quota).toBeUndefined();
});

test('drug forms drop empty optional text and keep the price exact', () => {
	const r = drugForm.parse({
		code: 'para500',
		name: 'Paracetamol',
		generic_name: ' ',
		form: 'tablet',
		strength: '500 mg',
		unit: 'tablet',
		price: '350.00',
		kfa_code: ''
	});
	expect(r.code).toBe('PARA500');
	expect(r.generic_name).toBeUndefined();
	expect(r.kfa_code).toBeUndefined();
	expect(r.price).toBe('350.00');
});

test('stock quantities are positive with at most two decimals', () => {
	expect(stockQuantity.safeParse('12.5').success).toBe(true);
	expect(stockQuantity.safeParse('-1').success).toBe(false);
	expect(stockQuantity.safeParse('1.234').success).toBe(false);
	expect(
		drugForm.parse({
			code: 'x1',
			name: 'A',
			form: 'tablet',
			unit: 'tablet',
			price: '1',
			min_stock: ''
		}).min_stock
	).toBeUndefined();
});
