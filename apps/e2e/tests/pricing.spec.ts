// SPDX-License-Identifier: AGPL-3.0-or-later
// The rules that make the price of a drug and the ways to compound. Runs
// after phase0, which sets the installation up.
import { expect, test } from '@playwright/test';

test('price rules, fees and compounding methods are kept', async ({ page }) => {
	await page.goto('/login');
	await page.getByLabel('Nama pengguna').fill('admin');
	await page.getByLabel('Kata sandi').fill('kuda-baterai-staples-benar');
	await page.getByRole('button', { name: 'Masuk', exact: true }).click();
	await expect(page.getByRole('heading', { name: /Selamat datang/ })).toBeVisible();

	await page.goto('/drugs');
	const button = page.getByRole('button', { name: 'Aturan harga dan biaya' });
	const dialog = page.getByRole('dialog', { name: 'Aturan harga dan biaya' });
	await button.click();
	await expect(dialog.getByText('Semua obat dijual seharga daftar.')).toBeVisible();
	await dialog.getByLabel('Tuslah per resep item (Rp)').fill('300');
	await dialog.getByRole('button', { name: 'Tambah aturan' }).click();
	await dialog.getByLabel('Layanan aturan 1').selectOption({ label: 'Rawat inap' });
	await dialog.getByLabel('Tambahan persen aturan 1').fill('20');
	await dialog.getByRole('button', { name: 'Tambah metode' }).click();
	await dialog.getByLabel('Nama metode 1').fill('Puyer');
	await dialog.getByLabel('Satuan metode 1').fill('bungkus');
	await dialog.getByLabel('Biaya metode 1 (Rp)').fill('5000');
	await dialog.getByRole('button', { name: 'Simpan aturan' }).click();
	await expect(dialog).toBeHidden();

	await button.click();
	await expect(dialog.getByLabel('Tambahan persen aturan 1')).toHaveValue('20');
	await expect(dialog.getByLabel('Tuslah per resep item (Rp)')).toHaveValue('300');
	await expect(dialog.getByLabel('Nama metode 1')).toHaveValue('Puyer');
	await page.keyboard.press('Escape');

	await page.getByRole('button', { name: 'Tambah obat' }).click();
	const drug = page.getByRole('dialog', { name: 'Tambah obat' });
	await drug.getByLabel('Kode', { exact: true }).fill('JKN-01');
	await drug.getByLabel('Nama dagang').fill('Obat program');
	await drug.getByLabel('Harga (Rp)').fill('100');
	await drug.getByLabel('BPJS Kesehatan (JKN)').click();
	await drug.getByRole('button', { name: 'Tambah', exact: true }).click();
	await expect(page.getByRole('row', { name: /JKN-01/ })).toContainText('BPJS Kesehatan (JKN)');
});
