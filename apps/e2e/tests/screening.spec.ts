// SPDX-License-Identifier: AGPL-3.0-or-later
// A clinical form in the web app: picked for a visit, scored while it is
// filled, signed, read back and found in the register. Runs after phase0,
// which sets the installation up and adds the unit POLI-UMUM.
import { expect, test, type Page } from '@playwright/test';

/** Calls the API as the signed-in user of the page. */
async function call(page: Page, method: string, path: string, body?: unknown) {
	return page.evaluate(
		async ([method, path, body]) => {
			const me = await (await fetch('/api/v1/auth/me')).json();
			const facility = me.facilities[0].facility.id;
			const res = await fetch(`/api/v1/facilities/${facility}/${path}`, {
				method: method as string,
				headers: { 'content-type': 'application/json', 'x-csrf-token': me.csrf_token },
				body: body ? JSON.stringify(body) : undefined
			});
			if (!res.ok) throw new Error(`${path}: ${res.status} ${await res.text()}`);
			return res.json();
		},
		[method, path, body] as const
	);
}

test('a screening is filled, scored, signed and registered', async ({ page }) => {
	await page.goto('/login');
	await page.getByLabel('Nama pengguna').fill('admin');
	await page.getByLabel('Kata sandi').fill('kuda-baterai-staples-benar');
	await page.getByRole('button', { name: 'Masuk', exact: true }).click();
	await expect(page.getByRole('heading', { name: /Selamat datang/ })).toBeVisible();

	const units = await call(page, 'GET', 'units');
	const unit = units.items.find((u: { code: string }) => u.code === 'POLI-UMUM');
	const patient = await call(page, 'POST', 'patients', {
		nik: '3301010101010001',
		full_name: 'Yohana Contoh',
		birth_date: '1972-03-14',
		sex: 'female'
	});
	const visit = await call(page, 'POST', 'visits', { patient_id: patient.id, unit_id: unit.id });
	await call(page, 'POST', `visits/${visit.id}/vitals`, { systolic: 150, diastolic: 85 });

	await page.goto(`/forms/visit/${visit.id}`);
	await page.getByRole('button', { name: 'Isi formulir' }).click();
	const dialog = page.getByRole('dialog', { name: 'Pilih formulir' });
	// Only forms for a woman of this age are offered.
	await expect(dialog.getByRole('link', { name: 'Skrining kanker leher rahim' })).toBeVisible();
	await expect(dialog.getByRole('link', { name: /balita/ })).toHaveCount(0);
	await dialog.getByLabel('Cari formulir').fill('hipertensi');
	await dialog.getByRole('link', { name: 'Skrining hipertensi' }).click();

	// The vital signs are filled in; the conclusion waits for the rest.
	await expect(page.getByLabel('Sistolik, mmHg')).toHaveValue('150');
	await expect(page.getByText(/Kesimpulan muncul setelah/)).toBeVisible();
	const answer = (question: string, value: 'Ya' | 'Tidak') =>
		page
			.getByRole('group', { name: question })
			.getByRole('button', { name: value, exact: true })
			.click();
	await expect(page.getByRole('group', { name: 'Sedang minum obat hipertensi' })).toHaveCount(0);
	await answer('Pernah dinyatakan hipertensi', 'Ya');
	await answer('Sedang minum obat hipertensi', 'Tidak');
	for (const question of [
		'Orang tua atau saudara kandung hipertensi',
		'Merokok',
		'Sering makan asin',
		'Aktivitas fisik kurang dari 150 menit seminggu',
		'Kurang makan buah dan sayur',
		'Kurang istirahat'
	])
		await answer(question, 'Tidak');
	await expect(page.getByText('Hipertensi derajat 1')).toBeVisible();
	await page.getByRole('button', { name: 'Tanda tangani' }).click();

	await expect(page.getByRole('heading', { name: 'Skrining hipertensi' })).toBeVisible();
	await expect(page.getByText('150 mmHg')).toBeVisible();
	await page
		.getByRole('navigation', { name: 'Navigasi utama' })
		.getByRole('link', { name: 'Skrining' })
		.click();
	await expect(page.getByRole('cell', { name: 'Hipertensi derajat 1' })).toBeVisible();
});
