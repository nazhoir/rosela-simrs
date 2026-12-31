// SPDX-License-Identifier: AGPL-3.0-or-later
// A building project, its infection control assessment and a round. Runs
// after phase0, which sets the installation up.
import { expect, test } from '@playwright/test';

test('building work gets a class and is followed', async ({ page }) => {
	await page.goto('/login');
	await page.getByLabel('Nama pengguna').fill('admin');
	await page.getByLabel('Kata sandi').fill('kuda-baterai-staples-benar');
	await page.getByRole('button', { name: 'Masuk', exact: true }).click();
	await expect(page.getByRole('heading', { name: /Selamat datang/ })).toBeVisible();

	await page.goto('/quality/projects');
	await page.getByRole('button', { name: 'Tambah proyek' }).click();
	const dialog = page.getByRole('dialog', { name: 'Tambah proyek' });
	await dialog.getByLabel('Nama proyek').fill('Renovasi contoh');
	await dialog.getByLabel('Lokasi').fill('Lantai 2');
	await dialog.getByLabel('Kontraktor (opsional)').fill('PT Contoh Bangun');
	await dialog.getByLabel('Status').selectOption('running');
	await dialog.getByRole('button', { name: 'Simpan' }).click();
	await expect(dialog).toBeHidden();
	await expect(page.getByText('Berikutnya').first()).toBeVisible();

	// The forms that belong to it know which project they are for.
	await page.getByRole('link', { name: 'ICRA', exact: true }).click();
	await page.waitForURL(/quality\/new\/icra\?project=/);
	await expect(page.getByLabel('Proyek')).toHaveValue(/.+/);

	await page.goto('/quality/projects');
	await page.getByRole('button', { name: 'Kontraktor' }).click();
	await expect(page.getByRole('row', { name: /PT Contoh Bangun/ })).toBeVisible();
});
