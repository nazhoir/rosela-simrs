// SPDX-License-Identifier: AGPL-3.0-or-later
// A company books a check-up. Runs after phase0, which sets the installation
// up and makes a polyclinic.
import { expect, test } from '@playwright/test';

test('a company books a check-up', async ({ page }) => {
	await page.goto('/login');
	await page.getByLabel('Nama pengguna').fill('admin');
	await page.getByLabel('Kata sandi').fill('kuda-baterai-staples-benar');
	await page.getByRole('button', { name: 'Masuk', exact: true }).click();
	await expect(page.getByRole('heading', { name: /Selamat datang/ })).toBeVisible();

	await page.goto('/receivables');
	await page.getByRole('button', { name: 'Penjamin', exact: true }).click();
	await page.getByRole('button', { name: 'Tambah penjamin' }).click();
	const company = page.getByRole('dialog', { name: 'Tambah penjamin' });
	await company.getByLabel('Kode').fill('PT-MCU');
	await company.getByLabel('Nama', { exact: true }).fill('PT Contoh Sehat');
	await company.getByRole('button', { name: 'Simpan' }).click();
	await expect(company).toBeHidden();

	await page.goto('/checkups');
	await page.getByRole('button', { name: 'Pesan MCU' }).click();
	const dialog = page.getByRole('dialog', { name: 'Pesan MCU' });
	await dialog.getByLabel('Perusahaan').selectOption({ label: 'PT Contoh Sehat' });
	await dialog.getByLabel('Poli').selectOption({ index: 1 });
	await dialog.getByLabel('Daftar peserta').fill('Pegawai Satu, 081200000001, P-1\nPegawai Dua');
	await dialog.getByRole('button', { name: 'Simpan pemesanan' }).click();
	await expect(page.getByRole('row', { name: /Pegawai Satu/ })).toContainText('P-1');
	await expect(page.getByRole('row', { name: /PT Contoh Sehat/ })).toContainText('2');
});
