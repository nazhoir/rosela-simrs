// SPDX-License-Identifier: AGPL-3.0-or-later
// A drug is given to the facility, asked for by a unit, handed over and sold.
// Runs after phase0, which sets the installation up.
import { expect, test } from '@playwright/test';

test('a unit asks the pharmacy store for stock', async ({ page }) => {
	await page.goto('/login');
	await page.getByLabel('Nama pengguna').fill('admin');
	await page.getByLabel('Kata sandi').fill('kuda-baterai-staples-benar');
	await page.getByRole('button', { name: 'Masuk', exact: true }).click();
	await expect(page.getByRole('heading', { name: /Selamat datang/ })).toBeVisible();

	await page.goto('/drugs');
	await page.getByRole('button', { name: 'Tambah obat' }).click();
	const drug = page.getByRole('dialog', { name: 'Tambah obat' });
	await drug.getByLabel('Kode', { exact: true }).fill('KASA-01');
	await drug.getByLabel('Nama dagang').fill('Kasa steril');
	await drug.getByLabel('Satuan', { exact: true }).fill('lembar');
	await drug.getByLabel('Harga (Rp)').fill('1500');
	await drug.getByLabel('Jenis barang').selectOption('supply');
	await drug.getByRole('button', { name: 'Tambah', exact: true }).click();
	await expect(page.getByRole('row', { name: /KASA-01/ })).toContainText('BMHP');

	await page.goto('/stock');
	await page.getByRole('tab', { name: 'Gudang dan pemasok' }).click();
	await page.getByRole('button', { name: 'Tambah gudang' }).click();
	const store = page.getByRole('dialog', { name: 'Tambah gudang atau depo' });
	await store.getByLabel('Kode').fill('GDG-E2E');
	await store.getByLabel('Nama').fill('Gudang Uji');
	await store.getByRole('button', { name: 'Tambah', exact: true }).click();
	await expect(page.getByRole('row', { name: /GDG-E2E/ })).toBeVisible();

	await page.getByRole('button', { name: 'Hibah masuk' }).click();
	const grant = page.getByRole('dialog', { name: 'Hibah masuk' });
	await grant.getByLabel('Diterima di').selectOption({ label: 'Gudang Uji' });
	await grant.getByLabel('Pemberi hibah').fill('Yayasan Contoh');
	await grant.getByLabel('Obat baris 1').selectOption({ label: 'Kasa steril' });
	await grant.getByLabel('Nomor batch baris 1').fill('K1');
	await grant.getByLabel('Kedaluwarsa baris 1').fill('2099-12-31');
	await grant.getByLabel('Jumlah baris 1').fill('100');
	await grant.getByLabel('Harga beli baris 1').fill('1000');
	await grant.getByRole('button', { name: 'Simpan hibah' }).click();
	await expect(page.getByText(/Hibah HO-\S+ tersimpan/)).toBeVisible();

	await page.getByRole('tab', { name: 'Stok', exact: true }).click();
	await expect(page.getByRole('row', { name: /KASA-01/ })).toContainText('100 lembar');

	await page.getByRole('tab', { name: 'Permintaan' }).click();
	await page.getByRole('button', { name: 'Minta obat atau BHP' }).click();
	const ask = page.getByRole('dialog', { name: 'Minta obat atau BHP' });
	await ask.getByLabel('Minta dari').selectOption({ label: 'Gudang Uji' });
	await ask.getByLabel('Untuk', { exact: true }).selectOption({ index: 1 });
	await ask.getByLabel('Obat baris 1').selectOption({ label: 'Kasa steril' });
	await ask.getByLabel('Jumlah baris 1').fill('30');
	await ask.getByRole('button', { name: 'Kirim permintaan' }).click();
	await expect(ask).toBeHidden();
	await page.getByRole('row', { name: /PO-/ }).getByRole('button', { name: 'Buka' }).click();
	const request = page.getByRole('dialog', { name: /Permintaan PO-/ });
	await request.getByRole('button', { name: 'Berikan' }).click();
	await expect(request.getByText(/dokumen PK-/)).toBeVisible();
	await page.keyboard.press('Escape');

	await page.getByRole('tab', { name: 'Stok', exact: true }).click();
	await expect(page.getByRole('row', { name: /KASA-01/ })).toContainText('70 lembar');
	await page.getByRole('tab', { name: 'Perencanaan' }).click();
	await expect(page.getByText('Nilai pemakaian')).toBeVisible();

	// Two of them are sold over the counter, and one comes back.
	await page.goto('/sales');
	await page.getByRole('button', { name: 'Penjualan baru' }).click();
	const sale = page.getByRole('dialog', { name: 'Penjualan baru' });
	await sale.getByLabel('Dari depo').selectOption({ label: 'Gudang Uji' });
	await sale.getByLabel('Nama pembeli').fill('Bu Contoh');
	await sale.getByLabel('Tambah obat atau BMHP').fill('Kasa');
	await sale.getByRole('option', { name: /Kasa steril/ }).click();
	await sale.getByLabel('Jumlah Kasa steril').fill('2');
	await expect(sale.getByText('Rp 3.000').first()).toBeVisible();
	await sale.getByRole('button', { name: 'Simpan penjualan' }).click();
	await expect(page.getByRole('heading', { name: /Penjualan JB-/ })).toBeVisible();
	await page.getByRole('button', { name: 'Retur dari pembeli' }).click();
	const back = page.getByRole('dialog', { name: 'Retur dari pembeli' });
	await back.getByLabel('Jumlah retur Kasa steril').fill('1');
	await back.getByLabel('Alasan').fill('Kelebihan');
	await back.getByRole('button', { name: 'Simpan retur' }).click();
	await expect(page.getByRole('row', { name: /RJ-/ })).toContainText('Tunai');
});
