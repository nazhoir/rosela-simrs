// SPDX-License-Identifier: AGPL-3.0-or-later
// An item is added, given to the facility and counted. Runs after phase0,
// which sets the installation up.
import { expect, test } from '@playwright/test';

test('goods come in and are counted', async ({ page }) => {
	await page.goto('/login');
	await page.getByLabel('Nama pengguna').fill('admin');
	await page.getByLabel('Kata sandi').fill('kuda-baterai-staples-benar');
	await page.getByRole('button', { name: 'Masuk', exact: true }).click();
	await expect(page.getByRole('heading', { name: /Selamat datang/ })).toBeVisible();

	await page.goto('/supplies');
	await page.getByRole('button', { name: 'Tambah barang' }).click();
	const dialog = page.getByRole('dialog', { name: 'Tambah barang' });
	await dialog.getByLabel('Kode').fill('ATK-001');
	await dialog.getByLabel('Nama barang').fill('Kertas HVS A4');
	await dialog.getByLabel('Satuan').fill('rim');
	await dialog.getByRole('button', { name: 'Simpan' }).click();
	await expect(page.getByRole('row', { name: /Kertas HVS A4/ })).toContainText('0 rim');

	await page.goto('/supplies/new?domain=general&kind=grant');
	await page.getByLabel('Barang 1').selectOption({ label: 'Kertas HVS A4 (ATK-001)' });
	await page.getByLabel('Jumlah 1').fill('12');
	await page.getByLabel('Harga satuan 1').fill('50000');
	await page.getByRole('button', { name: 'Simpan' }).click();
	await expect(page.getByText(/HB-\d{4}-000001/)).toBeVisible();

	await page.goto('/supplies');
	await expect(page.getByRole('row', { name: /Kertas HVS A4/ })).toContainText('12 rim');
});
