// SPDX-License-Identifier: AGPL-3.0-or-later
// The phase 0 path through the web app, in order: first-run setup, sign-in,
// master data, a new user with a temporary password, and a session ended
// from another device.
import { expect, test, type Page } from '@playwright/test';
import { SETUP_TOKEN } from '../playwright.config';

const ADMIN = { username: 'admin', password: 'kuda-baterai-staples-benar' };
const NURSE = {
	username: 'sari.perawat',
	temporary: 'sementara-kopi-hangat-77',
	new: 'teh-manis-pagi-hari-99'
};

async function signIn(page: Page, username: string, password: string) {
	await page.goto('/login');
	await page.getByLabel('Nama pengguna').fill(username);
	await page.getByLabel('Kata sandi').fill(password);
	await page.getByRole('button', { name: 'Masuk', exact: true }).click();
}

test.describe.configure({ mode: 'serial' });

test('the setup wizard creates the first facility and admin', async ({ page }) => {
	await page.goto('/setup');
	await page.getByLabel('Token pemasangan').fill(SETUP_TOKEN);
	await page.getByLabel('Kode fasyankes').fill('klinik-e2e');
	await page.getByLabel('Nama fasyankes').fill('Klinik Uji Coba');
	await page.getByRole('button', { name: 'Lanjut' }).click();
	await page.getByLabel('Nama pengguna').fill(ADMIN.username);
	await page.getByLabel('Nama tampilan').fill('Admin Uji');
	await page.getByLabel('Kata sandi', { exact: true }).fill(ADMIN.password);
	await page.getByLabel('Ulangi kata sandi').fill(ADMIN.password);
	await page.getByRole('button', { name: 'Lanjut' }).click();
	await page.getByRole('button', { name: 'Selesaikan pemasangan' }).click();
	await expect(page).toHaveURL(/\/login$/);
});

test('the admin signs in and sees the grouped side menu', async ({ page }) => {
	await signIn(page, ADMIN.username, ADMIN.password);
	await expect(page.getByRole('heading', { name: 'Selamat datang, Admin Uji' })).toBeVisible();
	const nav = page.getByRole('navigation', { name: 'Navigasi utama' });
	await expect(nav.getByText('Pelayanan')).toBeVisible();
	await expect(nav.getByText('Administrasi')).toBeVisible();
	await expect(nav.getByRole('link', { name: 'Pengguna' })).toBeVisible();
	await expect(nav.getByRole('link', { name: 'Peran', exact: true })).toBeVisible();
});

test('the header stays at the top and the side menu scrolls on its own', async ({ page }) => {
	await signIn(page, ADMIN.username, ADMIN.password);
	await expect(page.getByRole('heading', { name: 'Selamat datang, Admin Uji' })).toBeVisible();
	const header = page.locator('header', { has: page.getByRole('button', { name: 'Keluar' }) });
	await expect(header).toHaveCSS('position', 'sticky');
	await expect(header).toHaveCSS('top', '0px');

	const menu = page.locator('[data-slot="sidebar-content"]');
	await expect(menu).toHaveCSS('overflow-y', 'auto');
	const brand = page.locator('[data-slot="sidebar-header"]');
	const last = menu.getByRole('link', { name: 'Keamanan akun' });
	await menu.evaluate((el) => (el.scrollTop = el.scrollHeight));
	await expect(last).toBeInViewport();
	await expect(brand).toBeInViewport();
	await page.evaluate(() => window.scrollTo(0, document.body.scrollHeight));
	await expect(header).toBeInViewport();
});

test('the admin follows the step-by-step guide', async ({ page }) => {
	await signIn(page, ADMIN.username, ADMIN.password);
	await expect(
		page.getByRole('heading', { name: 'Panduan admin: menyiapkan fasyankes' })
	).toBeVisible();
	await page
		.getByRole('navigation', { name: 'Navigasi utama' })
		.getByRole('link', { name: 'Panduan' })
		.click();
	await expect(page.getByRole('heading', { name: 'Panduan', exact: true })).toBeVisible();
	await expect(page.getByRole('tab', { name: /Admin/ })).toHaveAttribute('aria-selected', 'true');
	await page.getByRole('checkbox', { name: 'Tandai selesai: Amankan akun Anda' }).check();
	await expect(page.getByText(/^1 dari \d+ langkah selesai$/)).toBeVisible();
	await page.getByRole('tab', { name: 'Dokter' }).click();
	await expect(page.getByText('Tulis CPPT dengan format SOAP')).toBeVisible();
	await page.getByRole('tab', { name: /Admin/ }).click();
	await page.getByRole('link', { name: 'Buka Unit' }).click();
	await expect(page).toHaveURL(/\/units$/);
});

test('a wrong password is refused with an Indonesian message', async ({ page }) => {
	await signIn(page, ADMIN.username, 'salah-salah-salah-1');
	await expect(page.getByText('Nama pengguna atau kata sandi salah.')).toBeVisible();
});

test('a unit is added and listed', async ({ page }) => {
	await signIn(page, ADMIN.username, ADMIN.password);
	await page.getByRole('link', { name: 'Unit' }).click();
	await page.getByRole('button', { name: 'Tambah unit' }).click();
	const dialog = page.getByRole('dialog', { name: 'Tambah unit' });
	await dialog.getByLabel('Kode').fill('poli-umum');
	await dialog.getByLabel('Nama', { exact: true }).fill('Poli Umum');
	await dialog.getByRole('button', { name: 'Tambah' }).click();
	await expect(dialog).toBeHidden();
	await expect(page.getByRole('cell', { name: 'POLI-UMUM' })).toBeVisible();
});

test('a new user must replace the temporary password first', async ({ page }) => {
	await signIn(page, ADMIN.username, ADMIN.password);
	await page.getByRole('link', { name: 'Pengguna' }).click();
	await page.getByRole('button', { name: 'Tambah pengguna' }).click();
	const dialog = page.getByRole('dialog');
	await dialog.getByLabel('Nama pengguna').fill(NURSE.username);
	await dialog.getByLabel('Nama tampilan').fill('Sari Perawat');
	await dialog.getByLabel('Kata sandi sementara').fill(NURSE.temporary);
	await dialog.getByLabel('Petugas', { exact: true }).check();
	await dialog.getByRole('button', { name: 'Simpan' }).click();
	await expect(page.getByText('Pengguna Sari Perawat dibuat.')).toBeVisible();
	await expect(page.getByText('Belum ganti kata sandi')).toBeVisible();

	await page.getByRole('button', { name: 'Keluar' }).click();
	await signIn(page, NURSE.username, NURSE.temporary);
	await expect(page.getByRole('heading', { name: 'Ganti kata sandi sementara' })).toBeVisible();
	await page.getByLabel('Kata sandi saat ini').fill(NURSE.temporary);
	await page.getByLabel('Kata sandi baru', { exact: true }).fill(NURSE.new);
	await page.getByLabel('Ulangi kata sandi baru').fill(NURSE.new);
	await page.getByRole('button', { name: 'Simpan' }).click();
	await expect(page.getByRole('heading', { name: 'Selamat datang, Sari Perawat' })).toBeVisible();
	// Staff do not manage users.
	await expect(page.getByRole('link', { name: 'Pengguna' })).toHaveCount(0);
});

test('a session ended from another device returns to the sign-in page', async ({ browser }) => {
	const office = await browser.newContext();
	const ward = await browser.newContext();
	const a = await office.newPage();
	const b = await ward.newPage();
	await signIn(a, NURSE.username, NURSE.new);
	await signIn(b, NURSE.username, NURSE.new);
	await expect(b.getByRole('heading', { name: /Selamat datang/ })).toBeVisible();

	await a
		.getByRole('navigation', { name: 'Navigasi utama' })
		.getByRole('link', { name: 'Keamanan akun' })
		.click();
	await a.getByRole('button', { name: 'Keluarkan semua perangkat lain' }).click();
	// The ward's open tab hears it over the event stream.
	await expect(b).toHaveURL(/\/login$/, { timeout: 15_000 });
	await expect(
		b.getByText('Sesi Anda diakhiri dari perangkat lain atau sudah habis. Silakan masuk lagi.')
	).toBeVisible();
	await office.close();
	await ward.close();
});
