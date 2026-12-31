// SPDX-License-Identifier: AGPL-3.0-or-later
// A letter in the archive, and a vehicle in and out of the car park. Runs
// after phase0, which sets the installation up.
import { expect, test } from '@playwright/test';

test.beforeEach(async ({ page }) => {
	await page.goto('/login');
	await page.getByLabel('Nama pengguna').fill('admin');
	await page.getByLabel('Kata sandi').fill('kuda-baterai-staples-benar');
	await page.getByRole('button', { name: 'Masuk', exact: true }).click();
	await expect(page.getByRole('heading', { name: /Selamat datang/ })).toBeVisible();
});

test('a letter is registered', async ({ page }) => {
	await page.goto('/letters');
	await page.getByRole('button', { name: 'Catat surat' }).click();
	const dialog = page.getByRole('dialog', { name: 'Catat surat masuk' });
	await dialog.getByLabel('Nomor surat').fill('005/CTH');
	await dialog.getByLabel('Pengirim').fill('Dinas Contoh');
	await dialog.getByLabel('Perihal').fill('Undangan rapat contoh');
	await dialog.getByRole('button', { name: 'Simpan' }).click();
	await expect(dialog).toBeHidden();
	await expect(page.getByRole('row', { name: /Undangan rapat contoh/ })).toBeVisible();
});

test('a vehicle comes in and leaves', async ({ page }) => {
	await page.goto('/parking');
	await page.getByRole('button', { name: 'Tarif dan kartu' }).click();
	await page.getByRole('button', { name: 'Tambah tarif' }).click();
	const rate = page.getByRole('dialog', { name: 'Tambah tarif' });
	await rate.getByLabel('Nama tarif').fill('Mobil');
	await rate.getByLabel('Harga').fill('3000');
	await rate.getByRole('button', { name: 'Simpan' }).click();
	await expect(rate).toBeHidden();

	await page.getByRole('button', { name: 'Masuk dan keluar' }).click();
	await page.getByLabel('Nomor kendaraan', { exact: true }).fill('AB 1 CD');
	await expect(page.getByLabel('Tarif')).toHaveValue(/.+/);
	await page.getByRole('button', { name: 'Catat masuk' }).click();
	await expect(page.getByText(/AB1CD masuk dengan nomor/)).toBeVisible();
	await page.getByRole('row', { name: /AB1CD/ }).getByRole('button', { name: 'Keluar' }).click();
	const leave = page.getByRole('dialog', { name: 'AB1CD keluar' });
	await leave.getByRole('button', { name: 'Sudah dibayar, keluar' }).click();
	await expect(leave).toBeHidden();
	await expect(page.getByText(/AB1CD keluar, Rp/)).toBeVisible();
});
