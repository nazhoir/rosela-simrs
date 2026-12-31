// SPDX-License-Identifier: AGPL-3.0-or-later
// Apotek Online is set and the list of claims opens. Runs after phase0,
// which sets the installation up.
import { expect, test } from '@playwright/test';

test.beforeEach(async ({ page }) => {
	await page.goto('/login');
	await page.getByLabel('Nama pengguna').fill('admin');
	await page.getByLabel('Kata sandi').fill('kuda-baterai-staples-benar');
	await page.getByRole('button', { name: 'Masuk', exact: true }).click();
	await expect(page.getByRole('heading', { name: /Selamat datang/ })).toBeVisible();
});

test('Apotek Online is set', async ({ page }) => {
	await page.goto('/bpjs');
	const row = page.getByRole('row', { name: /^Apotek Online/ });
	await row.getByRole('button', { name: 'Ubah' }).click();
	const dialog = page.getByRole('dialog', { name: 'Apotek Online' });
	await dialog.getByLabel('Alamat layanan').fill('https://apotek.example/rest');
	await dialog.getByLabel('User key').fill('kunci-contoh');
	await dialog.getByRole('button', { name: 'Simpan' }).click();
	await expect(dialog).toBeHidden();
	await expect(page.getByRole('heading', { name: 'Padanan obat Apotek Online' })).toBeVisible();
});

test('the claims open', async ({ page }) => {
	await page.goto('/drug-claims');
	await expect(page.getByRole('heading', { name: 'Klaim obat BPJS' })).toBeVisible();
	await page.getByRole('button', { name: 'Menunggu iterasi' }).click();
	await expect(page.getByText('Belum ada klaim di rentang ini.')).toBeVisible();
});
