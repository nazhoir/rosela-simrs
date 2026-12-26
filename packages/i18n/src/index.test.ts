// SPDX-License-Identifier: AGPL-3.0-or-later
import { expect, test } from 'bun:test';
import { errorText, formatRupiah, t } from './index';

test('t fills placeholders and falls back to the code', () => {
	expect(t('auth.invalid_credentials')).toBe('Nama pengguna atau kata sandi salah.');
	expect(t('unknown.code')).toBe('unknown.code');
});

test('errorText maps API error bodies', () => {
	expect(errorText({ error: { code: 'auth.forbidden', message: '', params: {} } })).toContain(
		'izin'
	);
	expect(errorText({ error: { code: 'something.new', message: '', params: {} } })).toContain(
		'server'
	);
	expect(errorText(new TypeError('fetch failed'))).toContain('jaringan');
});

test('errorText names the field of a general message', () => {
	const error = { error: { code: 'common.required', message: '', params: { field: 'code' } } };
	expect(errorText(error)).toBe('Kode: Kolom ini wajib diisi.');
	expect(errorText(error, { bare: true })).toBe('Kolom ini wajib diisi.');
	error.error.params.field = 'unknown';
	expect(errorText(error)).toBe('Kolom ini wajib diisi.');
});

test('formatRupiah', () => {
	expect(formatRupiah('150000.00').replace(/\s/g, ' ')).toBe('Rp 150.000');
});
