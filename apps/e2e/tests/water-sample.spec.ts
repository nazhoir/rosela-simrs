// SPDX-License-Identifier: AGPL-3.0-or-later
// An environmental sample from its limits to entered results. Runs after
// phase0, which sets the installation up.
import { expect, test } from '@playwright/test';

test('a water sample is accepted and tested', async ({ page }) => {
	await page.goto('/login');
	await page.getByLabel('Nama pengguna').fill('admin');
	await page.getByLabel('Kata sandi').fill('kuda-baterai-staples-benar');
	await page.getByRole('button', { name: 'Masuk', exact: true }).click();
	await expect(page.getByRole('heading', { name: /Selamat datang/ })).toBeVisible();

	await page.goto('/environment-lab');
	await page.getByRole('button', { name: 'Parameter uji' }).click();
	await page.getByRole('button', { name: 'Tambah parameter' }).click();
	const parameter = page.getByRole('dialog', { name: 'Tambah parameter' });
	await parameter.getByLabel('Nama parameter').fill('pH contoh');
	await parameter.getByLabel('Harga').fill('50000');
	await parameter.getByRole('button', { name: 'Simpan' }).click();
	await expect(parameter).toBeHidden();

	await page.getByRole('button', { name: 'Jenis sampel dan baku mutu' }).click();
	await page.getByRole('button', { name: 'Tambah jenis sampel' }).click();
	const kind = page.getByRole('dialog', { name: 'Tambah jenis sampel' });
	await kind.getByLabel('Jenis sampel').fill('Air contoh');
	await kind.getByLabel('Parameter').selectOption({ label: 'pH contoh' });
	await kind.getByRole('button', { name: 'Tambah batas' }).click();
	await kind.getByLabel('Minimal').fill('6,5');
	await kind.getByLabel('Maksimal').fill('8,5');
	await kind.getByRole('button', { name: 'Simpan' }).click();
	await expect(kind).toBeHidden();
	await expect(page.getByText('6,5 - 8,5')).toBeVisible();

	await page.getByRole('button', { name: 'Pelanggan', exact: true }).click();
	await page.getByRole('button', { name: 'Tambah pelanggan' }).click();
	const customer = page.getByRole('dialog', { name: 'Tambah pelanggan' });
	await customer.getByLabel('Nama pelanggan').fill('Depot Contoh');
	await customer.getByRole('button', { name: 'Simpan' }).click();
	await expect(customer).toBeHidden();

	await page.getByRole('button', { name: 'Sampel', exact: true }).click();
	await page.getByRole('button', { name: 'Terima sampel' }).click();
	const sample = page.getByRole('dialog', { name: 'Terima sampel' });
	await sample.getByLabel('Pelanggan').selectOption({ label: 'Depot Contoh' });
	await sample.getByLabel('Jenis sampel').selectOption({ label: 'Air contoh' });
	await sample.getByRole('button', { name: 'Simpan' }).click();
	await page.waitForURL(/environment-lab\/.+/);
	await page.getByRole('button', { name: 'Terima untuk diuji' }).click();
	const accept = page.getByRole('dialog', { name: 'Terima untuk diuji' });
	await expect(accept.getByText('1 parameter')).toBeVisible();
	await accept.getByRole('button', { name: 'Terima sampel' }).click();
	await expect(accept).toBeHidden();
	await page.getByLabel('Hasil pH contoh').fill('9');
	await page.getByRole('button', { name: 'Simpan hasil' }).click();
	await expect(page.getByText('Tidak memenuhi').first()).toBeVisible();
});
