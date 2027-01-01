// SPDX-License-Identifier: AGPL-3.0-or-later
// An employee's file and a payroll from draft to paid. Runs after phase0,
// which sets the installation up.
import { expect, test } from '@playwright/test';

test('an employee has a file and is paid', async ({ page }) => {
	await page.goto('/login');
	await page.getByLabel('Nama pengguna').fill('admin');
	await page.getByLabel('Kata sandi').fill('kuda-baterai-staples-benar');
	await page.getByRole('button', { name: 'Masuk', exact: true }).click();
	await expect(page.getByRole('heading', { name: /Selamat datang/ })).toBeVisible();

	await page.evaluate(async () => {
		const me = await (await fetch('/api/v1/auth/me')).json();
		const res = await fetch(`/api/v1/facilities/${me.facilities[0].facility.id}/employees`, {
			method: 'POST',
			headers: { 'content-type': 'application/json', 'x-csrf-token': me.csrf_token },
			body: JSON.stringify({
				employee_number: 'PAY-001',
				full_name: 'Wulan Contoh',
				profession: 'Perawat'
			})
		});
		if (!res.ok) throw new Error(await res.text());
	});

	await page.goto('/personnel');
	await page.getByRole('link', { name: 'Wulan Contoh' }).click();
	await expect(page.getByRole('heading', { name: 'Wulan Contoh' })).toBeVisible();
	await page.getByRole('button', { name: 'Ubah data' }).click();
	const profile = page.getByRole('dialog', { name: 'Data pegawai' });
	await profile.getByLabel('Jabatan', { exact: true }).fill('Kepala ruang');
	await profile.getByRole('button', { name: 'Simpan' }).click();
	await expect(profile).toBeHidden();
	await expect(page.getByText('Kepala ruang')).toBeVisible();

	await page.getByRole('button', { name: 'Tambah riwayat' }).click();
	const career = page.getByRole('dialog', { name: 'Tambah riwayat' });
	await career.getByLabel('Jabatan', { exact: true }).fill('Perawat pelaksana');
	await career.getByRole('button', { name: 'Simpan' }).click();
	await expect(page.getByText('Perawat pelaksana')).toBeVisible();

	await page.getByRole('button', { name: 'Ubah komponen gaji' }).click();
	const pay = page.getByRole('dialog', { name: /Komponen gaji/ });
	await pay.getByLabel('Jumlah baris 1').fill('4.500.000');
	await pay.getByRole('button', { name: 'Simpan' }).click();
	await expect(pay).toBeHidden();
	await expect(page.getByText('Diterima per bulan')).toBeVisible();

	await page.goto('/payroll');
	await page.getByRole('button', { name: 'Buat daftar gaji' }).click();
	await page.getByRole('button', { name: 'Buat draf' }).click();
	await expect(page.getByRole('row', { name: /Wulan Contoh/ })).toBeVisible();
	await page.getByRole('button', { name: 'Bayar', exact: true }).click();
	await page.getByLabel('Referensi transfer').fill('TRF-CONTOH-1');
	await page.getByRole('button', { name: 'Catat pembayaran' }).click();
	await expect(page.getByRole('button', { name: 'Cetak semua slip' })).toBeVisible();
});
