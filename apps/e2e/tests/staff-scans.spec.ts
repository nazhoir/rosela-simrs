// SPDX-License-Identifier: AGPL-3.0-or-later
// An attendance card and an attendance machine. Runs after phase0, which
// sets the installation up, and adds an employee of its own.
import { expect, test } from '@playwright/test';

test('an employee gets a card and a machine is registered', async ({ page }) => {
	await page.goto('/login');
	await page.getByLabel('Nama pengguna').fill('admin');
	await page.getByLabel('Kata sandi').fill('kuda-baterai-staples-benar');
	await page.getByRole('button', { name: 'Masuk', exact: true }).click();
	await expect(page.getByRole('heading', { name: /Selamat datang/ })).toBeVisible();

	await page.goto('/employees');
	await page.getByRole('button', { name: 'Tambah pegawai' }).click();
	const person = page.getByRole('dialog', { name: 'Tambah pegawai' });
	await person.getByLabel('NIP / nomor pegawai').fill('SCAN-001');
	await person.getByLabel('Nama lengkap').fill('Petugas Scan');
	await person.getByLabel('Profesi').fill('Perawat');
	await person.getByRole('button', { name: 'Tambah' }).click();
	await expect(person).toBeHidden();

	await page.goto('/clock-devices');
	await page.getByRole('button', { name: 'Mesin presensi' }).click();
	await page.getByRole('button', { name: 'Tambah mesin' }).click();
	const dialog = page.getByRole('dialog', { name: 'Tambah mesin' });
	await dialog.getByLabel('Nama').fill('Pintu belakang');
	await dialog.getByLabel('Nomor seri').fill('CONTOH-0001');
	await dialog.getByRole('button', { name: 'Simpan' }).click();
	await expect(dialog).toBeHidden();
	const machine = page.getByRole('row', { name: /CONTOH-0001/ });
	await expect(machine.getByText('Belum pernah')).toBeVisible();

	await machine.getByRole('button', { name: 'Baca file' }).click();
	const read = page.getByRole('dialog', { name: 'Baca file dari Pintu belakang' });
	const now = new Date(Date.now() + 7 * 3_600_000).toISOString();
	await read.getByLabel('File catatan presensi').setInputFiles({
		name: 'attlog.dat',
		mimeType: 'text/plain',
		buffer: Buffer.from(`\t4242\t${now.slice(0, 10)} ${now.slice(11, 19)}\t1\t0\t1\t0\r\n`)
	});
	await read.getByRole('button', { name: 'Baca', exact: true }).click();
	await expect(read).toBeHidden();
	await expect(page.getByText('1 dari 1 scan baru masuk.')).toBeVisible();

	await page.getByRole('button', { name: 'Catatan scan' }).click();
	await expect(page.getByText('Nomor 4242, belum dikenal')).toBeVisible();
	await page.getByRole('button', { name: 'Kartu dan nomor pegawai' }).click();
	await expect(page.getByText('Nomor yang belum dikenal')).toBeVisible();

	const row = page.getByRole('row', { name: /Petugas Scan/ });
	await row.getByRole('button', { name: 'Buat kartu' }).click();
	await expect(row.getByRole('button', { name: 'Ganti kartu' })).toBeVisible();
});
