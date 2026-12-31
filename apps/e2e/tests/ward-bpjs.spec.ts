// SPDX-License-Identifier: AGPL-3.0-or-later
// The questions to BPJS and the settings of i-Care, without a connection.
// Runs after phase0, which sets the installation up.
import { expect, test } from '@playwright/test';

test.beforeEach(async ({ page }) => {
	await page.goto('/login');
	await page.getByLabel('Nama pengguna').fill('admin');
	await page.getByLabel('Kata sandi').fill('kuda-baterai-staples-benar');
	await page.getByRole('button', { name: 'Masuk', exact: true }).click();
	await expect(page.getByRole('heading', { name: /Selamat datang/ })).toBeVisible();
});

test('a question says when BPJS is not connected', async ({ page }) => {
	await page.goto('/bpjs-lookup');
	await expect(page.getByRole('heading', { name: 'Cari di BPJS' })).toBeVisible();
	await page.getByRole('button', { name: 'Rujuk balik' }).click();
	await expect(page.getByLabel('Yang dicari')).toBeVisible();
	await page.getByRole('button', { name: 'Referensi', exact: true }).click();
	await page.getByLabel('Kata kunci').fill('hipertensi');
	await page.getByRole('button', { name: 'Cari', exact: true }).click();
	await expect(page.getByRole('alert')).toBeVisible();
});

test('i-Care is set', async ({ page }) => {
	await page.goto('/bpjs');
	const row = page.getByRole('row', { name: /i-Care/ });
	await row.getByRole('button', { name: 'Ubah' }).click();
	const dialog = page.getByRole('dialog', { name: /i-Care/ });
	await dialog.getByLabel('Alamat layanan').fill('https://icare.example/wsihs');
	await dialog.getByLabel('User key').fill('kunci-contoh');
	await dialog.getByRole('button', { name: 'Simpan' }).click();
	await expect(dialog).toBeHidden();
	await expect(row.getByText('Aktif')).toBeVisible();
});
