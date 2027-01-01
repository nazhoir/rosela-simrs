// SPDX-License-Identifier: AGPL-3.0-or-later
// The page for updating the server. There is no update agent here (it is
// tested by scripts/update-smoke-test.sh), so its answers are given by the
// test. Runs after phase0, which sets the installation up.
import { expect, test } from '@playwright/test';

const at = '2027-01-01T03:00:00Z';
const job = {
	from: '0.1.0',
	to: '0.2.0',
	phase: 'preparing',
	ended: false,
	cancellable: true,
	failed_in: null,
	progress: 40,
	planned_at: at,
	started_at: at,
	finished_at: null,
	error: null,
	detail: null,
	warnings: [] as string[]
};

test('the admin updates the server from the app', async ({ page }) => {
	const update = {
		version: '0.1.0',
		available: true,
		kind: 'compose',
		offer: null as object | null,
		checked_at: null as string | null,
		job: null as typeof job | object | null
	};
	let away = false;
	const started: unknown[] = [];
	await page.route('**/api/v1/system/update', (route) =>
		away ? route.abort() : route.fulfill({ json: update })
	);
	await page.route('**/api/v1/system/update/check', (route) => {
		update.checked_at = at;
		update.offer = { version: '0.2.0', page: 'https://example.org', blocked: null };
		return route.fulfill({ json: update });
	});
	await page.route('**/api/v1/system/update/start', (route) => {
		started.push(route.request().postDataJSON());
		update.job = job;
		return route.fulfill({ json: update });
	});

	await page.goto('/login');
	await page.getByLabel('Nama pengguna').fill('admin');
	await page.getByLabel('Kata sandi').fill('kuda-baterai-staples-benar');
	await page.getByRole('button', { name: 'Masuk', exact: true }).click();
	await expect(page.getByRole('heading', { name: /Selamat datang/ })).toBeVisible();

	await page.getByRole('link', { name: 'Pembaruan sistem' }).click();
	await page.getByRole('button', { name: 'Periksa pembaruan' }).click();
	await expect(page.getByText('Versi 0.2.0 tersedia')).toBeVisible();
	await page.getByRole('button', { name: 'Perbarui ke 0.2.0' }).click();
	const dialog = page.getByRole('dialog', { name: 'Perbarui server ke 0.2.0' });
	await dialog.getByLabel('Kapan server berhenti').selectOption('15');
	await dialog.getByRole('button', { name: 'Mulai pembaruan' }).click();
	await expect(dialog).toBeHidden();
	expect(started).toEqual([{ version: '0.2.0', delay_minutes: 15 }]);
	await expect(page.getByText('Mengunduh dan memeriksa versi baru')).toBeVisible();
	await expect(page.getByRole('button', { name: 'Batalkan pembaruan' })).toBeVisible();

	// The server goes away in the middle of it, and the page waits.
	update.job = { ...job, phase: 'stopping', cancellable: false, progress: null };
	await expect(page.getByRole('button', { name: 'Batalkan pembaruan' })).toBeHidden();
	away = true;
	await expect(page.getByText('Server sedang berhenti untuk diperbarui.')).toBeVisible();

	// It comes back as it was, with the reason.
	update.job = {
		...job,
		phase: 'rolled_back',
		ended: true,
		cancellable: false,
		failed_in: 'starting',
		finished_at: at,
		error: 'not_healthy',
		detail: 'the API did not answer'
	};
	away = false;
	await expect(page.getByText('Pembaruan ke 0.2.0 gagal; versi 0.1.0 dikembalikan.')).toBeVisible();
	await expect(page.getByText('Versi baru tidak menjawab dengan benar')).toBeVisible();
	await page.getByText('Rincian teknis').click();
	await expect(page.getByText('the API did not answer')).toBeVisible();
});
