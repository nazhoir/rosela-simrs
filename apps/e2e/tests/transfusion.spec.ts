// SPDX-License-Identifier: AGPL-3.0-or-later
// The blood bank: a component, a donor and a bag from outside. Runs after
// phase0, which sets the installation up.
import { expect, test } from '@playwright/test';

test('a donor gives and a bag from outside is in stock', async ({ page }) => {
	await page.goto('/login');
	await page.getByLabel('Nama pengguna').fill('admin');
	await page.getByLabel('Kata sandi').fill('kuda-baterai-staples-benar');
	await page.getByRole('button', { name: 'Masuk', exact: true }).click();
	await expect(page.getByRole('heading', { name: /Selamat datang/ })).toBeVisible();

	await page.goto('/blood');
	await page.getByRole('button', { name: 'Komponen', exact: true }).click();
	await page.getByRole('button', { name: 'Tambah komponen' }).click();
	const component = page.getByRole('dialog', { name: 'Tambah komponen' });
	await component.getByLabel('Kode').fill('PRC');
	await component.getByLabel('Nama').fill('Packed Red Cell');
	await component.getByLabel('Harga per kantong').fill('360000');
	await component.getByRole('button', { name: 'Simpan' }).click();
	await expect(component).toBeHidden();
	await expect(page.getByRole('row', { name: /Packed Red Cell/ })).toBeVisible();

	await page.getByRole('button', { name: 'Pendonor', exact: true }).click();
	await page.getByRole('button', { name: 'Tambah pendonor' }).click();
	const donor = page.getByRole('dialog', { name: 'Tambah pendonor' });
	await donor.getByLabel('Nama lengkap').fill('Donor Contoh');
	await donor.getByLabel('Tanggal lahir').fill('1990-05-01');
	await donor.getByLabel('Golongan darah').selectOption('o');
	await donor.getByRole('button', { name: 'Simpan' }).click();
	await expect(donor).toBeHidden();
	const row = page.getByRole('row', { name: /Donor Contoh/ });
	await row.getByRole('button', { name: 'Donasi' }).click();
	const donation = page.getByRole('dialog', { name: 'Donasi baru' });
	await donation.getByLabel('Berat badan (kg)').fill('60');
	await donation.getByLabel('Hemoglobin (g/dL)').fill('14');
	await donation.getByLabel('Tekanan sistolik').fill('120');
	await donation.getByLabel('Tekanan diastolik').fill('80');
	await donation.getByRole('button', { name: 'Simpan donasi' }).click();
	await expect(donation).toBeHidden();
	await expect(row.getByText('1 kali')).toBeVisible();

	await page.getByRole('button', { name: 'Stok darah' }).click();
	await page.getByRole('button', { name: 'Terima dari luar' }).click();
	const bag = page.getByRole('dialog', { name: 'Terima darah dari luar' });
	await bag.getByLabel('Asal darah').fill('UDD Contoh');
	await bag.getByLabel('Nomor kantong').fill('K-1');
	await bag.getByLabel('Komponen').selectOption({ label: 'Packed Red Cell' });
	await expect(bag.getByLabel('Kedaluwarsa')).toHaveValue(/.+/);
	await bag.getByLabel('Golongan darah').selectOption('o');
	await bag.getByRole('button', { name: 'Simpan' }).click();
	await expect(bag).toBeHidden();
	await expect(page.getByRole('row', { name: /K-1/ })).toBeVisible();
});
