// SPDX-License-Identifier: AGPL-3.0-or-later
// Goods are bought in, priced and sold in the shop. Runs after phase0, which
// sets the installation up.
import { expect, test } from '@playwright/test';

test('goods are sold in the shop', async ({ page }) => {
	await page.goto('/login');
	await page.getByLabel('Nama pengguna').fill('admin');
	await page.getByLabel('Kata sandi').fill('kuda-baterai-staples-benar');
	await page.getByRole('button', { name: 'Masuk', exact: true }).click();
	await expect(page.getByRole('heading', { name: /Selamat datang/ })).toBeVisible();

	await page.goto('/supplies');
	await page.getByLabel('Logistik', { exact: true }).selectOption({ label: 'Toko' });
	await page.getByRole('button', { name: 'Tambah barang' }).click();
	const adding = page.getByRole('dialog', { name: 'Tambah barang' });
	await adding.getByLabel('Kode').fill('RT-001');
	await adding.getByLabel('Nama barang').fill('Roti tawar');
	await adding.getByLabel('Satuan').fill('buah');
	await adding.getByRole('button', { name: 'Simpan' }).click();
	await expect(page.getByRole('row', { name: /Roti tawar/ })).toContainText('0 buah');

	await page.goto('/supplies/new?domain=shop&kind=grant');
	await page.getByLabel('Barang 1').selectOption({ label: 'Roti tawar (RT-001)' });
	await page.getByLabel('Jumlah 1').fill('10');
	await page.getByLabel('Harga satuan 1').fill('10000');
	await page.getByRole('button', { name: 'Simpan' }).click();
	await expect(page.getByText(/HB-\d{4}-\d{6}/)).toBeVisible();

	await page.goto('/shop');
	await page.getByRole('button', { name: 'Barang dan harga' }).click();
	await page.getByLabel('Margin otomatis (%)').fill('20');
	await page.getByRole('button', { name: 'Simpan margin' }).click();
	await expect(page.getByRole('row', { name: /Roti tawar/ })).toContainText('12.000');

	await page.getByRole('button', { name: 'Penjualan baru' }).click();
	const sale = page.getByRole('dialog', { name: 'Penjualan toko' });
	await sale.getByLabel('Tambah barang').fill('RT-001');
	await sale.getByLabel('Tambah barang').press('Enter');
	await sale.getByLabel('Jumlah Roti tawar').fill('3');
	await sale.getByRole('button', { name: 'Simpan penjualan' }).click();
	await expect(page.getByRole('heading', { name: /Penjualan TK-\d{4}-000001/ })).toBeVisible();
	await expect(page.getByRole('row', { name: /Roti tawar/ })).toContainText('36.000');
});
