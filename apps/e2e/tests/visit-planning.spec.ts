// SPDX-License-Identifier: AGPL-3.0-or-later
// Around a visit: an appointment that becomes a visit, a referral, a
// consultation and a scanned document. Runs after phase0, which sets the
// installation up and adds the unit POLI-UMUM.
import { expect, test } from '@playwright/test';

test('an appointment becomes a visit, with a referral and a document', async ({ page }) => {
	await page.goto('/login');
	await page.getByLabel('Nama pengguna').fill('admin');
	await page.getByLabel('Kata sandi').fill('kuda-baterai-staples-benar');
	await page.getByRole('button', { name: 'Masuk', exact: true }).click();
	await expect(page.getByRole('heading', { name: /Selamat datang/ })).toBeVisible();

	// Someone who was never here phones for today.
	await page.goto('/appointments');
	await page.getByRole('button', { name: 'Janji temu baru' }).click();
	const booking = page.getByRole('dialog', { name: 'Janji temu baru' });
	await booking.getByLabel('Nama pasien baru').fill('Kartika Contoh');
	await booking.getByLabel('Nomor HP').fill('081234567891');
	await booking.getByRole('button', { name: 'Simpan' }).click();
	await expect(booking).toBeHidden();
	const row = page.getByRole('row', { name: /Kartika Contoh/ });
	await expect(row.getByText('Dijadwalkan')).toBeVisible();

	// They come: the record is made, and the queue number is given.
	await row.getByRole('button', { name: 'Datang' }).click();
	const record = page.getByRole('dialog', { name: /Data pasien untuk Kartika/ });
	await record.getByLabel('NIK', { exact: true }).fill('3301015505800092');
	await record.getByLabel('Tanggal lahir').fill('1980-05-15');
	await record.getByLabel('Perempuan').check();
	await record.getByRole('button', { name: 'Daftarkan dan beri nomor' }).click();
	await expect(page.getByText(/Kartika Contoh terdaftar di/)).toBeVisible();
	await expect(row.getByText('Sudah datang')).toBeVisible();

	// The letter they came with.
	await page.goto('/referrals');
	await page.getByRole('button', { name: 'Rujukan masuk' }).click();
	const pick = page.getByRole('dialog', { name: 'Pilih kunjungan hari ini' });
	await pick.getByLabel('Nama atau No. RM').fill('Kartika');
	await pick.getByRole('button', { name: /Kartika Contoh/ }).click();
	const referral = page.getByRole('dialog', { name: 'Catat rujukan masuk' });
	await referral.getByLabel('Dirujuk dari').fill('Puskesmas Contoh');
	await referral.getByLabel('Diagnosis').fill('Hipertensi');
	await referral.getByRole('button', { name: 'Simpan' }).click();
	await expect(page.getByRole('row', { name: /Puskesmas Contoh/ })).toBeVisible();

	// Its scan, kept with the patient.
	await page.goto('/registration');
	await page.getByLabel('No. RM, NIK atau nama').fill('Kartika');
	await page.getByRole('button', { name: 'Cari' }).click();
	await page.getByRole('button', { name: /Kartika Contoh/ }).click();
	await page.getByRole('link', { name: /identitas|data pasien/i }).click();
	await page.getByRole('button', { name: 'Unggah berkas' }).click();
	const upload = page.getByRole('dialog', { name: 'Unggah berkas' });
	await upload.getByLabel('Berkas', { exact: true }).setInputFiles({
		name: 'surat-rujukan.png',
		mimeType: 'image/png',
		buffer: Buffer.from(
			'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==',
			'base64'
		)
	});
	await expect(upload.getByLabel('Judul')).toHaveValue('surat-rujukan');
	await upload.getByRole('button', { name: 'Unggah' }).click();
	await expect(upload).toBeHidden();
	await page.getByRole('button', { name: 'Lihat' }).click();
	await expect(page.getByRole('img', { name: 'surat-rujukan' })).toBeVisible();
});
