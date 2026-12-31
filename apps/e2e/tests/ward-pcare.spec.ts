// SPDX-License-Identifier: AGPL-3.0-or-later
// PCare is set, a polyclinic gets its code, and the page of group
// activities opens. Runs after phase0, which sets the installation up.
import { expect, test } from '@playwright/test';

test.beforeEach(async ({ page }) => {
	await page.goto('/login');
	await page.getByLabel('Nama pengguna').fill('admin');
	await page.getByLabel('Kata sandi').fill('kuda-baterai-staples-benar');
	await page.getByRole('button', { name: 'Masuk', exact: true }).click();
	await expect(page.getByRole('heading', { name: /Selamat datang/ })).toBeVisible();
});

test('PCare is set and a polyclinic has a code', async ({ page }) => {
	await page.goto('/bpjs');
	const row = page.getByRole('row', { name: /^PCare/ });
	await row.getByRole('button', { name: 'Ubah' }).click();
	const dialog = page.getByRole('dialog', { name: 'PCare' });
	await dialog.getByLabel('Alamat layanan').fill('https://pcare.example/rest');
	await dialog.getByLabel('User key').fill('kunci-contoh');
	await dialog.getByLabel('Username PCare').fill('klinik-contoh');
	await dialog.getByLabel('Password PCare').fill('contoh');
	await dialog.getByRole('button', { name: 'Simpan' }).click();
	await expect(dialog).toBeHidden();

	const codes = page.locator('[data-slot="card"]', { hasText: 'Padanan kode PCare' });
	const poli = codes.getByRole('row', { name: /Belum ada/ }).first();
	await poli.getByRole('button', { name: 'Ubah' }).click();
	const code = page.getByRole('dialog', { name: /^Kode / });
	await code.getByLabel('Kode', { exact: true }).fill('001');
	await code.getByLabel('Nama di BPJS (opsional)').fill('Umum');
	await code.getByRole('button', { name: 'Simpan' }).click();
	await expect(code).toBeHidden();
	await expect(codes.getByRole('row', { name: /001 Umum/ })).toBeVisible();
});

test('group activities open', async ({ page }) => {
	await page.goto('/prolanis');
	await expect(page.getByRole('heading', { name: 'Kegiatan Prolanis' })).toBeVisible();
	await page.getByRole('button', { name: 'Catat kegiatan' }).click();
	const dialog = page.getByRole('dialog', { name: 'Catat kegiatan kelompok' });
	await expect(dialog.getByLabel('Materi')).toBeVisible();
	await expect(dialog.getByRole('button', { name: 'Simpan' })).toBeDisabled();
});
