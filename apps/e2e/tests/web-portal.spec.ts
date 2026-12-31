// SPDX-License-Identifier: AGPL-3.0-or-later
// A patient reads an announcement and writes in the portal, and the staff
// answers. Runs after phase0, which sets the installation up.
import { expect, test } from '@playwright/test';

test('a patient writes in the portal and gets an answer', async ({ page, browser }) => {
	await page.goto('/login');
	await page.getByLabel('Nama pengguna').fill('admin');
	await page.getByLabel('Kata sandi').fill('kuda-baterai-staples-benar');
	await page.getByRole('button', { name: 'Masuk', exact: true }).click();
	await expect(page.getByRole('heading', { name: /Selamat datang/ })).toBeVisible();

	await page.goto('/portal-messages');
	await page.getByRole('button', { name: 'Tulis pengumuman' }).click();
	const dialog = page.getByRole('dialog', { name: 'Tulis pengumuman' });
	await dialog.getByLabel('Judul').fill('Poli gigi tutup hari Senin');
	await dialog.getByLabel('Isi').fill('Poli gigi buka lagi hari Selasa.');
	await dialog.getByRole('button', { name: 'Simpan' }).click();
	await expect(page.getByRole('cell', { name: /Poli gigi tutup/ })).toBeVisible();

	// A patient with an activation code.
	const invite = await page.evaluate(async () => {
		const me = await (await fetch('/api/v1/auth/me')).json();
		const base = `/api/v1/facilities/${me.facilities[0].facility.id}`;
		const post = async (path: string, body: object) => {
			const res = await fetch(`${base}/${path}`, {
				method: 'POST',
				headers: { 'content-type': 'application/json', 'x-csrf-token': me.csrf_token },
				body: JSON.stringify(body)
			});
			if (!res.ok) throw new Error(`${path}: ${res.status} ${await res.text()}`);
			return res.json();
		};
		const patient = await post('patients', {
			nik: '3301015505850094',
			full_name: 'Dahlia Contoh',
			birth_date: '1985-05-15',
			sex: 'female'
		});
		return post(`patients/${patient.id}/portal/invite`, {}) as Promise<{
			mrn: string;
			code: string;
		}>;
	});

	const context = await browser.newContext();
	const portal = await context.newPage();
	await portal.goto('/portal?activate');
	await portal.getByLabel('Nomor rekam medis').fill(invite.mrn);
	await portal.getByLabel('Tanggal lahir').fill('1985-05-15');
	await portal.getByLabel(/Kode aktivasi/).fill(invite.code);
	await portal.getByLabel('Kata sandi baru').fill('kunjungan-sehat-teh-hangat');
	await portal.getByRole('button', { name: 'Aktifkan dan masuk' }).click();
	await expect(portal.getByText('Poli gigi tutup hari Senin')).toBeVisible();
	await portal.getByRole('button', { name: 'Pesan', exact: true }).click();
	await portal.getByLabel('Perihal').fill('Jadwal dokter anak');
	await portal.getByLabel('Pesan', { exact: true }).fill('Hari apa dokter anak praktik?');
	await portal.getByRole('button', { name: 'Kirim' }).click();
	await expect(portal.getByText('Hari apa dokter anak praktik?')).toBeVisible();

	await page.reload();
	await page.getByRole('button', { name: /Jadwal dokter anak/ }).click();
	await page.getByLabel('Jawaban').fill('Senin dan Kamis pagi.');
	await page.getByRole('button', { name: 'Kirim jawaban' }).click();
	await expect(page.getByText('Senin dan Kamis pagi.')).toBeVisible();

	await portal.reload();
	await portal.getByRole('button', { name: 'Pesan', exact: true }).click();
	await expect(portal.getByText('Senin dan Kamis pagi.')).toBeVisible();
	await context.close();
});
