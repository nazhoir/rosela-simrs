// SPDX-License-Identifier: AGPL-3.0-or-later
// Paper medical record folders: registered once, found, and shelved. Runs
// after phase0, which sets the installation up.
import { expect, test } from '@playwright/test';

test('old folders are registered and the pages open', async ({ page }) => {
	await page.goto('/login');
	await page.getByLabel('Nama pengguna').fill('admin');
	await page.getByLabel('Kata sandi').fill('kuda-baterai-staples-benar');
	await page.getByRole('button', { name: 'Masuk', exact: true }).click();
	await expect(page.getByRole('heading', { name: /Selamat datang/ })).toBeVisible();

	await page.goto('/paper-records');
	await expect(page.getByLabel('Tanggal kunjungan')).toBeVisible();
	await page.getByRole('button', { name: 'Retensi' }).click();
	await expect(page.getByText('25 tahun', { exact: true })).toBeVisible();
	await page.getByRole('button', { name: 'Daftarkan berkas lama' }).click();
	const dialog = page.getByRole('dialog', { name: 'Daftarkan berkas lama' });
	await dialog.getByRole('button', { name: 'Simpan' }).click();
	await expect(dialog).toBeHidden();
	await expect(page.getByText(/berkas didaftarkan/)).toBeVisible();

	await page.getByRole('button', { name: 'Ubah masa simpan' }).click();
	const rule = page.getByRole('dialog', { name: 'Ubah masa simpan' });
	await rule.getByLabel('Boleh dimusnahkan setelah (tahun)').fill('30');
	await rule.getByRole('button', { name: 'Simpan' }).click();
	await expect(rule).toBeHidden();
	await expect(page.getByText('30 tahun', { exact: true })).toBeVisible();

	for (const [view, text] of [
		['Peminjaman', 'Tidak ada berkas yang dipinjam.'],
		['Rekap mutasi', 'Waktu penyiapan dihitung'],
		['Kelengkapan', 'Lengkap berarti ada CPPT']
	]) {
		await page.getByRole('button', { name: view!, exact: true }).click();
		await expect(page.getByText(text!)).toBeVisible();
	}
});
