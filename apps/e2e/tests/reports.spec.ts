// SPDX-License-Identifier: AGPL-3.0-or-later
// A ready-made report is picked, regrouped and filtered. Runs after phase0,
// which sets the installation up.
import { expect, test } from '@playwright/test';

test('a ready-made report is picked and changed', async ({ page }) => {
	await page.goto('/login');
	await page.getByLabel('Nama pengguna').fill('admin');
	await page.getByLabel('Kata sandi').fill('kuda-baterai-staples-benar');
	await page.getByRole('button', { name: 'Masuk', exact: true }).click();
	await expect(page.getByRole('heading', { name: /Selamat datang/ })).toBeVisible();

	await page.goto('/reports/pivot');
	await page.getByRole('button', { name: 'Laporan siap pakai' }).click();
	const dialog = page.getByRole('dialog', { name: 'Laporan siap pakai' });
	await dialog.getByLabel('Cari laporan').fill('per agama');
	await dialog.getByRole('button', { name: 'Kunjungan per agama' }).click();
	await expect(page.getByRole('columnheader', { name: 'Agama' })).toBeVisible();
	await expect(page.getByRole('columnheader', { name: 'Jumlah pasien' })).toBeVisible();

	// Another number, and only one payer.
	await page.getByLabel('Waktu tunggu, median (menit)').check();
	await expect(page.getByRole('columnheader', { name: /Waktu tunggu, median/ })).toBeVisible();
	await page.getByLabel('Tambah saringan').selectOption('payer');
	const filter = page.getByRole('dialog', { name: /Saring penjamin/ });
	await filter.getByLabel('Umum').check();
	await filter.getByRole('button', { name: 'Pakai' }).click();
	await expect(page.getByRole('button', { name: /Penjamin: Umum/ })).toBeVisible();
});

test('what is recorded beyond the identity is shown at registration', async ({ page }) => {
	await page.goto('/login');
	await page.getByLabel('Nama pengguna').fill('admin');
	await page.getByLabel('Kata sandi').fill('kuda-baterai-staples-benar');
	await page.getByRole('button', { name: 'Masuk', exact: true }).click();
	await expect(page.getByRole('heading', { name: /Selamat datang/ })).toBeVisible();

	const patient = await page.evaluate(async () => {
		const me = await (await fetch('/api/v1/auth/me')).json();
		const facility = me.facilities[0].facility.id;
		const res = await fetch(`/api/v1/facilities/${facility}/patients`, {
			method: 'POST',
			headers: { 'content-type': 'application/json', 'x-csrf-token': me.csrf_token },
			body: JSON.stringify({
				nik: '3301015505700091',
				full_name: 'Wulandari Contoh',
				birth_date: '1970-05-15',
				sex: 'female'
			})
		});
		if (!res.ok) throw new Error(await res.text());
		return res.json();
	});

	await page.goto(`/patients/${patient.id}`);
	await page.getByRole('button', { name: 'Ubah data tambahan' }).click();
	const dialog = page.getByRole('dialog', { name: 'Data tambahan pasien' });
	await dialog.getByLabel('Catatan untuk petugas').fill('Panggil dari dekat');
	await dialog.getByLabel('Suku').fill('Jawa');
	await dialog.getByLabel('Rungu').check();
	await dialog.getByLabel('TNI atau POLRI').selectOption('army');
	await dialog.getByLabel('Status').selectOption('family');
	await dialog.getByLabel('Satuan').fill('Kodim Contoh');
	await dialog.getByRole('button', { name: 'Simpan' }).click();
	await expect(dialog).toBeHidden();
	await expect(page.getByText('TNI AD, Keluarga anggota')).toBeVisible();

	await page.goto('/registration');
	await page.getByLabel('No. RM, NIK atau nama').fill('Wulandari');
	await page.getByRole('button', { name: 'Cari' }).click();
	await page.getByRole('button', { name: /Wulandari Contoh/ }).click();
	await expect(page.getByText('Panggil dari dekat')).toBeVisible();
});
