// SPDX-License-Identifier: AGPL-3.0-or-later
// A ready-made report is picked, regrouped and filtered. Runs after phase0,
// which sets the installation up.
import { expect, test } from '@playwright/test';

test('a ready-made report is picked and changed', async ({ page }) => {
	await page.goto('/login');
	await page.getByLabel('Nama pengguna').fill('admin');
	await page.getByLabel('Kata sandi').fill('kuda-baterai-staples-benar');
	await page.getByRole('button', { name: 'Masuk', exact: true }).click();
	await expect(page.getByRole('heading', { name: /Selamat datang/ })).toBeVisible();

	await page.goto('/reports/pivot');
	await page.getByRole('button', { name: 'Laporan siap pakai' }).click();
	const dialog = page.getByRole('dialog', { name: 'Laporan siap pakai' });
	await dialog.getByLabel('Cari laporan').fill('per agama');
	await dialog.getByRole('button', { name: 'Kunjungan per agama' }).click();
	await expect(page.getByRole('columnheader', { name: 'Agama' })).toBeVisible();
	await expect(page.getByRole('columnheader', { name: 'Jumlah pasien' })).toBeVisible();

	// Another number, and only one payer.
	await page.getByLabel('Waktu tunggu, median (menit)').check();
	await expect(page.getByRole('columnheader', { name: /Waktu tunggu, median/ })).toBeVisible();
	await page.getByLabel('Tambah saringan').selectOption('payer');
	const filter = page.getByRole('dialog', { name: /Saring penjamin/ });
	await filter.getByLabel('Umum').check();
	await filter.getByRole('button', { name: 'Pakai' }).click();
	await expect(page.getByRole('button', { name: /Penjamin: Umum/ })).toBeVisible();
});
