// SPDX-License-Identifier: AGPL-3.0-or-later
// What the styles show of a component's state: the one marked item of the
// side menu, and tabs, checkboxes and radio buttons. Runs after phase0,
// which sets the installation up.
import { expect, test, type Page } from '@playwright/test';

// One sign-in for the whole file: the API allows 50 per address in 15
// minutes, and the other files use most of them.
test.describe.configure({ mode: 'serial' });
let page: Page;

test.beforeAll(async ({ browser }) => {
	page = await browser.newPage();
	await page.goto('/login');
	await page.getByLabel('Nama pengguna').fill('admin');
	await page.getByLabel('Kata sandi').fill('kuda-baterai-staples-benar');
	await page.getByRole('button', { name: 'Masuk', exact: true }).click();
	await expect(page.getByRole('heading', { name: /Selamat datang/ })).toBeVisible();
});

test.afterAll(() => page.close());

const menu = () => page.getByRole('navigation', { name: 'Navigasi utama' });

/** The side menu items that are drawn as the open page. */
const marked = () =>
	menu()
		.getByRole('link')
		.evaluateAll((links) =>
			links
				.filter((a) => getComputedStyle(a).backgroundColor !== 'rgba(0, 0, 0, 0)')
				.map((a) => a.textContent?.trim())
		);

test('only the open page is marked in the side menu', async () => {
	await expect.poll(marked).toEqual(['Beranda']);
	const home = menu().getByRole('link', { name: 'Beranda' });
	await expect(home).toHaveAttribute('aria-current', 'page');
	await expect(home).toHaveCSS('background-color', 'rgb(246, 230, 234)');
	await expect(home).toHaveCSS('color', 'rgb(92, 10, 36)');
	await expect(home).toHaveCSS('font-weight', '600');

	// The dark theme marks it too.
	await page.getByRole('button', { name: 'Pakai tema gelap' }).click();
	await expect(home).toHaveCSS('background-color', 'rgb(58, 22, 33)');
	await expect.poll(marked).toEqual(['Beranda']);

	await menu().getByRole('link', { name: 'Unit', exact: true }).click();
	await expect(page).toHaveURL(/\/units$/);
	await expect.poll(marked).toEqual(['Unit']);
	await page.getByRole('button', { name: 'Pakai tema terang' }).click();
});

test('a page under a menu item marks that item', async () => {
	await page.goto('/quality/report');
	await expect.poll(marked).toEqual(['Mutu dan keselamatan']);
	await expect(menu().getByRole('link', { name: 'Mutu dan keselamatan' })).toHaveAttribute(
		'aria-current',
		'true'
	);
	// A menu item under another one: only the closest is marked.
	await page.goto('/reports/pivot');
	await expect.poll(marked).toEqual(['Susun laporan']);
});

test('a patient keeps the menu item they were opened from', async () => {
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
		// The patient is still there when the test is tried again.
		if (!res.ok && res.status !== 409) throw new Error(await res.text());
	});
	await menu().getByRole('link', { name: 'Pendaftaran' }).click();
	await page.getByLabel('No. RM, NIK atau nama').fill('Ratih Contoh');
	await page.getByRole('button', { name: 'Cari', exact: true }).click();
	await page.getByRole('button', { name: /Ratih Contoh/ }).click();
	await page.getByRole('link', { name: 'Buka data pasien' }).click();
	await expect(page).toHaveURL(/\/patients\//);
	await expect.poll(marked).toEqual(['Pendaftaran']);
});

test('the chosen tab, checkbox and radio button are drawn as chosen', async () => {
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

test('on a phone the menu is a drawer that closes when an item is chosen', async () => {
	await page.setViewportSize({ width: 390, height: 800 });
	await page.goto('/');
	await expect(page.getByRole('heading', { name: /Selamat datang/ })).toBeVisible();
	await expect(menu()).toBeHidden();
	await page.getByRole('button', { name: 'Menu', exact: true }).click();
	await expect.poll(marked).toEqual(['Beranda']);
	await menu().getByRole('link', { name: 'Unit', exact: true }).click();
	await expect(page).toHaveURL(/\/units$/);
	await expect(menu()).toBeHidden();
});

test('tabs that wrap on a phone stay inside their list', async () => {
	await page.setViewportSize({ width: 390, height: 800 });
	await page.goto('/stock');
	const list = page.getByRole('tablist', { name: 'Bagian gudang farmasi' });
	const last = list.getByRole('tab').last();
	await expect(last).toBeVisible();
	const outer = (await list.boundingBox())!;
	const inner = (await last.boundingBox())!;
	expect(inner.y + inner.height).toBeLessThanOrEqual(outer.y + outer.height);
});
