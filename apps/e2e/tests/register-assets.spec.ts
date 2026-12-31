// SPDX-License-Identifier: AGPL-3.0-or-later
// A piece is registered, reported broken and repaired. Runs after phase0,
// which sets the installation up.
import { expect, test } from '@playwright/test';

test('a piece is registered and repaired', async ({ page }) => {
	await page.goto('/login');
	await page.getByLabel('Nama pengguna').fill('admin');
	await page.getByLabel('Kata sandi').fill('kuda-baterai-staples-benar');
	await page.getByRole('button', { name: 'Masuk', exact: true }).click();
	await expect(page.getByRole('heading', { name: /Selamat datang/ })).toBeVisible();

	await page.goto('/assets');
	await page.getByRole('button', { name: 'Daftar aset' }).click();
	await page.getByRole('button', { name: 'Daftarkan aset' }).click();
	const dialog = page.getByRole('dialog', { name: 'Daftarkan aset' });
	await dialog.getByLabel('Nomor inventaris').fill('INV-001');
	await dialog.getByLabel('Nama', { exact: true }).fill('Tensimeter digital');
	await dialog.getByRole('button', { name: 'Simpan' }).click();
	await expect(page.getByRole('heading', { name: 'Tensimeter digital' })).toBeVisible();

	await page.getByRole('button', { name: 'Minta pekerjaan' }).click();
	const ask = page.getByRole('dialog', { name: 'Minta pekerjaan' });
	await ask.getByLabel('Keterangan').fill('Manset bocor');
	await ask.getByRole('button', { name: 'Kirim' }).click();
	await page.getByRole('button', { name: 'Selesaikan' }).click();
	const finish = page.getByRole('dialog', { name: /Perbaikan/ });
	await finish.getByLabel('Hasil').fill('Manset diganti');
	await finish.getByRole('button', { name: 'Simpan' }).click();
	await expect(page.getByText('Manset diganti')).toBeVisible();
});
