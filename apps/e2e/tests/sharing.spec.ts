// SPDX-License-Identifier: AGPL-3.0-or-later
// A tariff is shared with the doctor and gets a price for BPJS. Runs after
// phase0, which sets the installation up.
import { expect, test } from '@playwright/test';

test('a tariff is shared', async ({ page }) => {
	await page.goto('/login');
	await page.getByLabel('Nama pengguna').fill('admin');
	await page.getByLabel('Kata sandi').fill('kuda-baterai-staples-benar');
	await page.getByRole('button', { name: 'Masuk', exact: true }).click();
	await expect(page.getByRole('heading', { name: /Selamat datang/ })).toBeVisible();

	await page.goto('/tariffs');
	await page.getByRole('button', { name: 'Tambah tarif' }).click();
	const add = page.getByRole('dialog', { name: 'Tambah tarif' });
	await add.getByLabel('Kode').fill('EKG-01');
	await add.getByLabel('Nama layanan').fill('Rekam jantung');
	await add.getByLabel('Nominal (Rp)').fill('100000');
	await add.getByRole('button', { name: 'Tambah', exact: true }).click();
	const row = page.getByRole('row', { name: /EKG-01/ });
	await row.getByRole('button', { name: 'Ubah dan bagi hasil' }).click();
	const edit = page.getByRole('dialog', { name: 'Ubah tarif EKG-01' });
	await edit.getByLabel('Dokter (Rp)').fill('40.000');
	await expect(edit.getByText(/60\.000/)).toBeVisible();
	await edit.getByRole('button', { name: 'Tambah harga khusus' }).click();
	await edit.getByLabel('Penjamin').selectOption('bpjs');
	await edit.getByLabel('Harga (Rp)').fill('80.000');
	await edit.getByRole('button', { name: 'Simpan' }).click();
	await expect(edit).toBeHidden();

	await page.goto('/fees');
	await expect(page.getByRole('heading', { name: 'Jasa medis' })).toBeVisible();
	await expect(page.getByText('Belum ada jasa medis di periode ini.')).toBeVisible();
});
