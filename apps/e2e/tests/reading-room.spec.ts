// SPDX-License-Identifier: AGPL-3.0-or-later
// A book is added, lent and brought back. Runs after phase0, which sets the
// installation up.
import { expect, test } from '@playwright/test';

test('a book is lent and brought back', async ({ page }) => {
	await page.goto('/login');
	await page.getByLabel('Nama pengguna').fill('admin');
	await page.getByLabel('Kata sandi').fill('kuda-baterai-staples-benar');
	await page.getByRole('button', { name: 'Masuk', exact: true }).click();
	await expect(page.getByRole('heading', { name: /Selamat datang/ })).toBeVisible();

	await page.goto('/library');
	await page.getByRole('button', { name: 'Tambah judul' }).click();
	const title = page.getByRole('dialog', { name: 'Tambah judul' });
	await title.getByLabel('Judul').fill('Dasar keperawatan');
	await title.getByLabel('Kode').fill('BK-001');
	await title.getByRole('button', { name: 'Simpan judul' }).click();
	await expect(title).toBeHidden();
	const book = page.getByRole('row', { name: /Dasar keperawatan/ });
	await book.getByRole('button', { name: 'Eksemplar' }).click();
	const copies = page.getByRole('dialog', { name: /Eksemplar Dasar keperawatan/ });
	await copies.getByRole('button', { name: 'Tambah eksemplar' }).click();
	await copies.getByLabel('Nomor inventaris').fill('INV-001');
	await copies.getByRole('button', { name: 'Simpan eksemplar' }).click();
	await expect(copies.getByRole('row', { name: /INV-001/ })).toBeVisible();
	await page.keyboard.press('Escape');
	await expect(book).toContainText('1 dari 1');

	await page.getByRole('button', { name: 'Anggota', exact: true }).click();
	await page.getByRole('button', { name: 'Tambah anggota' }).click();
	const member = page.getByRole('dialog', { name: 'Anggota baru' });
	await member.getByLabel('Nomor anggota').fill('P-001');
	await member.getByLabel('Nama', { exact: true }).fill('Pegawai Contoh');
	await member.getByRole('button', { name: 'Simpan anggota' }).click();
	await expect(page.getByRole('row', { name: /Pegawai Contoh/ })).toBeVisible();

	await page.getByRole('button', { name: 'Peminjaman', exact: true }).click();
	await page.getByRole('button', { name: 'Pinjamkan' }).click();
	const lend = page.getByRole('dialog', { name: 'Pinjamkan' });
	await lend.getByLabel('Anggota').selectOption({ label: 'P-001 Pegawai Contoh' });
	await lend.getByLabel('Nomor inventaris').fill('INV-001');
	await lend.getByRole('button', { name: 'Pinjamkan' }).click();
	const loan = page.getByRole('row', { name: /Dasar keperawatan/ });
	await loan.getByRole('button', { name: 'Kembalikan' }).click();
	const back = page.getByRole('dialog', { name: 'Kembalikan' });
	await back.getByRole('button', { name: 'Kembalikan' }).click();
	await expect(page.getByText('Tidak ada peminjaman.')).toBeVisible();
});
