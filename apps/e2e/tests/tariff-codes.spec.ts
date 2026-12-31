// SPDX-License-Identifier: AGPL-3.0-or-later
// The connection with Mandiri Inhealth and a tariff's code are kept. No
// service answers at that address. Runs after phase0, which sets the
// installation up.
import { expect, test } from '@playwright/test';

test('a tariff gets its Inhealth code and price', async ({ page }) => {
	await page.goto('/login');
	await page.getByLabel('Nama pengguna').fill('admin');
	await page.getByLabel('Kata sandi').fill('kuda-baterai-staples-benar');
	await page.getByRole('button', { name: 'Masuk', exact: true }).click();
	await expect(page.getByRole('heading', { name: /Selamat datang/ })).toBeVisible();

	await page.goto('/inhealth');
	await page.getByRole('button', { name: 'Pengaturan', exact: true }).click();
	await page.getByRole('button', { name: 'Ubah sambungan' }).click();
	const form = page.getByRole('dialog', { name: 'Sambungan Inhealth' });
	await form.getByLabel('Alamat layanan').fill('http://127.0.0.1:9');
	await form.getByLabel('Kode provider').fill('0301R001');
	await form.getByLabel('Token').fill('token-contoh');
	await form.getByLabel('Aktif').click();
	await form.getByRole('button', { name: 'Simpan' }).click();
	await expect(form).toBeHidden();

	await page.getByLabel('Cari nama').first().fill('a');
	await page.getByRole('button', { name: 'Cari', exact: true }).first().click();
	const first = page.getByRole('row').filter({ hasText: 'Belum ada' }).first();
	await first.getByRole('button', { name: 'Ubah' }).click();
	const code = page.getByRole('dialog', { name: /^Kode / });
	await code.getByLabel('Kode', { exact: true }).fill('RJ01');
	await code.getByLabel('Harga yang disepakati (opsional)').fill('20000');
	await code.getByRole('button', { name: 'Simpan' }).click();
	await expect(page.getByRole('row', { name: /RJ01/ })).toContainText('20.000');
});
