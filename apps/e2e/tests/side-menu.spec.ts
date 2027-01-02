// SPDX-License-Identifier: AGPL-3.0-or-later
// What the styles show of a component's state: the one marked item of the
// side menu, and tabs, checkboxes and radio buttons. Runs after phase0,
// which sets the installation up.
import { expect, test, type Page } from '@playwright/test';

async function signIn(page: Page) {
	await page.goto('/login');
	await page.getByLabel('Nama pengguna').fill('admin');
	await page.getByLabel('Kata sandi').fill('kuda-baterai-staples-benar');
	await page.getByRole('button', { name: 'Masuk', exact: true }).click();
	await expect(page.getByRole('heading', { name: /Selamat datang/ })).toBeVisible();
}

const menu = (page: Page) => page.getByRole('navigation', { name: 'Navigasi utama' });

/** The side menu items that are drawn as the open page. */
const marked = (page: Page) =>
	menu(page)
		.getByRole('link')
		.evaluateAll((links) =>
			links
				.filter((a) => getComputedStyle(a).backgroundColor !== 'rgba(0, 0, 0, 0)')
				.map((a) => a.textContent?.trim())
		);

test('only the open page is marked in the side menu', async ({ page }) => {
	await signIn(page);
	await expect.poll(() => marked(page)).toEqual(['Beranda']);
	const home = menu(page).getByRole('link', { name: 'Beranda' });
	await expect(home).toHaveAttribute('aria-current', 'page');
	await expect(home).toHaveCSS('background-color', 'rgb(246, 230, 234)');
	await expect(home).toHaveCSS('color', 'rgb(92, 10, 36)');
	await expect(home).toHaveCSS('font-weight', '600');

	// The dark theme marks it too.
	await page.getByRole('button', { name: 'Pakai tema gelap' }).click();
	await expect(home).toHaveCSS('background-color', 'rgb(58, 22, 33)');
	await expect.poll(() => marked(page)).toEqual(['Beranda']);

	await menu(page).getByRole('link', { name: 'Unit', exact: true }).click();
	await expect(page).toHaveURL(/\/units$/);
	await expect.poll(() => marked(page)).toEqual(['Unit']);
});

test('a page under a menu item marks that item', async ({ page }) => {
	await signIn(page);
	await page.goto('/quality/report');
	await expect.poll(() => marked(page)).toEqual(['Mutu dan keselamatan']);
	await expect(menu(page).getByRole('link', { name: 'Mutu dan keselamatan' })).toHaveAttribute(
		'aria-current',
		'true'
	);
	// A menu item under another one: only the closest is marked.
	await page.goto('/reports/pivot');
	await expect.poll(() => marked(page)).toEqual(['Susun laporan']);
});

test('a patient keeps the menu item they were opened from', async ({ page }) => {
	await signIn(page);
	await page.evaluate(async () => {
		const me = await (await fetch('/api/v1/auth/me')).json();
		const facility = me.facilities[0].facility.id;
		const res = await fetch(`/api/v1/facilities/${facility}/patients`, {
			method: 'POST',
			headers: { 'content-type': 'application/json', 'x-csrf-token': me.csrf_token },
			body: JSON.stringify({
				nik: '3301015505800095',
				full_name: 'Ratih Contoh',
				birth_date: '1980-05-15',
				sex: 'female'
			})
		});
		if (!res.ok) throw new Error(await res.text());
	});
	await menu(page).getByRole('link', { name: 'Pendaftaran' }).click();
	await page.getByLabel('No. RM, NIK atau nama').fill('Ratih Contoh');
	await page.getByRole('button', { name: 'Cari', exact: true }).click();
	await page.getByRole('button', { name: /Ratih Contoh/ }).click();
	await page.getByRole('link', { name: 'Buka data pasien' }).click();
	await expect(page).toHaveURL(/\/patients\//);
	await expect.poll(() => marked(page)).toEqual(['Pendaftaran']);
});

test('on a phone the menu is a drawer that closes when an item is chosen', async ({ page }) => {
	await page.setViewportSize({ width: 390, height: 800 });
	await signIn(page);
	await expect(menu(page)).toBeHidden();
	await page.getByRole('button', { name: 'Menu', exact: true }).click();
	await expect.poll(() => marked(page)).toEqual(['Beranda']);
	await menu(page).getByRole('link', { name: 'Unit', exact: true }).click();
	await expect(page).toHaveURL(/\/units$/);
	await expect(menu(page)).toBeHidden();
});

test('the chosen tab, checkbox and radio button are drawn as chosen', async ({ page }) => {
	await signIn(page);
	await expect(page.locator('header [data-slot="separator"]')).toHaveCSS('width', '1px');

	await page.goto('/guide');
	const tabs = page.getByRole('tablist', { name: 'Pilih panduan' });
	await expect(tabs.getByRole('tab', { name: /Admin/ })).toHaveCSS(
		'background-color',
		'rgb(251, 248, 247)'
	);
	await expect(tabs.getByRole('tab', { name: 'Dokter' })).toHaveCSS(
		'background-color',
		'rgba(0, 0, 0, 0)'
	);
	// The content is under the tabs, not beside them.
	const list = (await tabs.boundingBox())!;
	const content = (await page.getByRole('tabpanel').boundingBox())!;
	expect(content.y).toBeGreaterThanOrEqual(list.y + list.height);

	const step = page.getByRole('checkbox', { name: 'Tandai selesai: Amankan akun Anda' });
	await step.check();
	await expect(step).toHaveCSS('background-color', 'rgb(163, 18, 63)');

	await page.goto('/registration');
	await page.getByRole('button', { name: 'Pasien baru' }).click();
	const sex = page.getByRole('dialog', { name: 'Pasien baru' }).getByRole('radio', {
		name: 'Perempuan'
	});
	await sex.check();
	await expect(sex).toHaveCSS('background-color', 'rgb(163, 18, 63)');
});

test('tabs that wrap on a phone stay inside their list', async ({ page }) => {
	await page.setViewportSize({ width: 390, height: 800 });
	await signIn(page);
	await page.goto('/stock');
	const list = page.getByRole('tablist', { name: 'Bagian gudang farmasi' });
	const last = list.getByRole('tab').last();
	await expect(last).toBeVisible();
	const outer = (await list.boundingBox())!;
	const inner = (await last.boundingBox())!;
	expect(inner.y + inner.height).toBeLessThanOrEqual(outer.y + outer.height);
});
