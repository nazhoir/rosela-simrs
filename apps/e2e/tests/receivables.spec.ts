// SPDX-License-Identifier: AGPL-3.0-or-later
// A company is added, owes for a service and pays. Runs after phase0,
// which sets the installation up.
import { expect, test } from '@playwright/test';

test('a company owes for a service and pays it', async ({ page }) => {
	await page.goto('/login');
	await page.getByLabel('Nama pengguna').fill('admin');
	await page.getByLabel('Kata sandi').fill('kuda-baterai-staples-benar');
	await page.getByRole('button', { name: 'Masuk', exact: true }).click();
	await expect(page.getByRole('heading', { name: /Selamat datang/ })).toBeVisible();

	await page.goto('/receivables');
	await page.getByRole('button', { name: 'Penjamin', exact: true }).click();
	await page.getByRole('button', { name: 'Tambah penjamin' }).click();
	const company = page.getByRole('dialog', { name: 'Tambah penjamin' });
	await company.getByLabel('Kode').fill('MAJU');
	await company.getByLabel('Nama', { exact: true }).fill('PT Maju Contoh');
	await company.getByRole('button', { name: 'Simpan' }).click();
	await expect(page.getByRole('row', { name: /PT Maju Contoh/ })).toBeVisible();

	await page.getByRole('button', { name: 'Piutang', exact: true }).click();
	await page.getByRole('button', { name: 'Catat piutang lain' }).click();
	const owed = page.getByRole('dialog', { name: 'Catat piutang lain' });
	await owed.getByLabel('Yang berutang').selectOption({ label: 'PT Maju Contoh' });
	await owed.getByLabel('Nominal (Rp)').fill('1.500.000');
	await owed.getByLabel('Keterangan').fill('Pemeriksaan kesehatan karyawan');
	await owed.getByRole('button', { name: 'Simpan' }).click();
	const row = page.getByRole('row', { name: /PT Maju Contoh/ });
	await expect(row).toContainText('1.500.000');

	await row.getByRole('button', { name: /^PT-/ }).click();
	const detail = page.getByRole('dialog', { name: /^Piutang PT-/ });
	await detail.getByLabel('Uang diterima (Rp)').fill('1.500.000');
	await detail.getByLabel('Referensi transfer').fill('TRX-1');
	await detail.getByRole('button', { name: 'Catat pembayaran' }).click();
	await expect(detail.getByText('Lunas')).toBeVisible();
});
