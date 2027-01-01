// SPDX-License-Identifier: AGPL-3.0-or-later
// The connection of Sisrute is kept, and the page of referrals then offers
// it. No service answers at that address. Runs after phase0, which sets the
// installation up.
import { expect, test } from '@playwright/test';

test('referrals are offered to Sisrute once it is connected', async ({ page }) => {
	await page.goto('/login');
	await page.getByLabel('Nama pengguna').fill('admin');
	await page.getByLabel('Kata sandi').fill('kuda-baterai-staples-benar');
	await page.getByRole('button', { name: 'Masuk', exact: true }).click();
	await expect(page.getByRole('heading', { name: /Selamat datang/ })).toBeVisible();

	await page.goto('/kemkes');
	await page.getByRole('button', { name: 'Ubah Sisrute' }).click();
	const form = page.getByRole('dialog', { name: 'Sisrute' });
	await form.getByLabel('Alamat layanan').fill('http://contoh.test');
	await form.getByLabel('Cons ID').fill('3301000');
	await form.getByLabel('Password').fill('sandi-contoh');
	await form.getByRole('button', { name: 'Simpan' }).click();
	await expect(form.getByText('Alamat harus diawali https://.')).toBeVisible();
	await form.getByLabel('Alamat layanan').fill('http://127.0.0.1:9/api');
	await form.getByRole('button', { name: 'Simpan' }).click();
	await expect(page.getByRole('row', { name: /Sisrute/ })).toContainText('Aktif');

	await page.goto('/referrals');
	await page.getByRole('button', { name: 'Masuk dari Sisrute' }).click();
	await expect(page.getByText(/tidak bisa dihubungi/)).toBeVisible();

	// Off again, so other tests see the page as it was.
	await page.goto('/kemkes');
	await page.getByRole('button', { name: 'Ubah Sisrute' }).click();
	await form.getByLabel('Aktif').click();
	await form.getByRole('button', { name: 'Simpan' }).click();
	await expect(page.getByRole('row', { name: /Sisrute/ })).toContainText('Nonaktif');
});
