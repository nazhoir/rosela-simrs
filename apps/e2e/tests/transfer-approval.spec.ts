// SPDX-License-Identifier: AGPL-3.0-or-later
// The bank account a creditor is paid on. Sending money needs a bank, which
// this installation has none of. Runs after phase0, which sets it up.
import { expect, test } from '@playwright/test';

test('a creditor gets a bank account', async ({ page }) => {
	await page.goto('/login');
	await page.getByLabel('Nama pengguna').fill('admin');
	await page.getByLabel('Kata sandi').fill('kuda-baterai-staples-benar');
	await page.getByRole('button', { name: 'Masuk', exact: true }).click();
	await expect(page.getByRole('heading', { name: /Selamat datang/ })).toBeVisible();

	await page.goto('/payables');
	await page.getByRole('button', { name: 'Pemberi utang lain' }).click();
	await page.getByRole('button', { name: 'Tambah pemberi utang' }).click();
	const creditor = page.getByRole('dialog', { name: 'Tambah pemberi utang' });
	await creditor.getByLabel('Kode').fill('KR-TF');
	await creditor.getByLabel('Nama').fill('Jasa Kebersihan Contoh');
	await creditor.getByRole('button', { name: 'Simpan' }).click();
	await expect(page.getByRole('row', { name: /Jasa Kebersihan Contoh/ })).toBeVisible();

	await page.getByRole('button', { name: 'Rekening penerima' }).click();
	await page.getByRole('button', { name: 'Tambah rekening' }).click();
	const account = page.getByRole('dialog', { name: 'Tambah rekening' });
	await account.getByLabel('Penerima').selectOption({ label: 'Jasa Kebersihan Contoh' });
	await account.getByLabel('Kode bank').fill('008');
	await account.getByLabel('Nama bank').fill('Bank Contoh');
	await account.getByLabel('Nomor rekening').fill('7001002003');
	await account.getByLabel('Atas nama').fill('Jasa Kebersihan Contoh');
	await account.getByRole('button', { name: 'Simpan' }).click();
	const row = page.getByRole('row', { name: /Jasa Kebersihan Contoh/ });
	await expect(row).toContainText('7001002003');
	await expect(row).toContainText('Belum diperiksa');

	await page.getByRole('button', { name: 'Transfer bank' }).click();
	await expect(page.getByText('Belum ada transfer. Ajukan dari tab Utang.')).toBeVisible();
});
