// SPDX-License-Identifier: AGPL-3.0-or-later
// Medical records for BPJS. Sending one needs a visit with an SEP, which
// this installation has none of. Runs after phase0, which sets it up.
import { expect, test } from '@playwright/test';

test('records for BPJS and SNOMED CT terms open', async ({ page }) => {
	await page.goto('/login');
	await page.getByLabel('Nama pengguna').fill('admin');
	await page.getByLabel('Kata sandi').fill('kuda-baterai-staples-benar');
	await page.getByRole('button', { name: 'Masuk', exact: true }).click();
	await expect(page.getByRole('heading', { name: /Selamat datang/ })).toBeVisible();

	await page.goto('/claims');
	await page.getByRole('button', { name: 'Rekam medis ke BPJS' }).click();
	await expect(page.getByText('Tidak ada rekam medis yang menunggu di periode ini.')).toBeVisible();

	await page.getByRole('button', { name: 'Istilah SNOMED CT' }).click();
	await expect(page.getByText(/Kode yang dipakai setahun terakhir/)).toBeVisible();
	await page.getByLabel('Kode', { exact: true }).selectOption('procedure');
	await expect(page.getByRole('columnheader', { name: 'SNOMED CT' })).toBeVisible();
});
