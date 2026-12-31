// SPDX-License-Identifier: AGPL-3.0-or-later
// A budget is asked for and approved, and an expense is recorded. Runs after
// phase0, which sets the installation up.
import { expect, test } from '@playwright/test';

test('a budget is approved', async ({ page }) => {
	await page.goto('/login');
	await page.getByLabel('Nama pengguna').fill('admin');
	await page.getByLabel('Kata sandi').fill('kuda-baterai-staples-benar');
	await page.getByRole('button', { name: 'Masuk', exact: true }).click();
	await expect(page.getByRole('heading', { name: /Selamat datang/ })).toBeVisible();

	await page.goto('/cashbook');
	await page.getByRole('button', { name: 'Pengajuan biaya', exact: true }).click();
	await page.getByRole('button', { name: 'Ajukan biaya' }).click();
	const ask = page.getByRole('dialog', { name: 'Ajukan biaya' });
	await ask.getByLabel('Keperluan').fill('Perbaikan pompa air');
	await ask.getByLabel('Rincian 1', { exact: true }).fill('Pompa');
	await ask.getByLabel('Harga satuan 1').fill('750.000');
	await ask.getByRole('button', { name: 'Ajukan', exact: true }).click();
	const row = page.getByRole('row', { name: /Perbaikan pompa air/ });
	await expect(row).toContainText('Menunggu persetujuan');

	await row.getByRole('button', { name: /^PG-/ }).click();
	const request = page.getByRole('dialog', { name: /^Pengajuan biaya PG-/ });
	await request.getByLabel('Disetujui sebesar (Rp, opsional)').fill('700.000');
	await request.getByRole('button', { name: 'Setujui' }).click();
	await expect(request.getByRole('button', { name: 'Cairkan' })).toBeVisible();

	await page.goto('/payables');
	await expect(page.getByRole('heading', { name: 'Utang dan pemasok' })).toBeVisible();
});
