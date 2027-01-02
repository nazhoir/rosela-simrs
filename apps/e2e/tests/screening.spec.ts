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

async function signIn(page: Page) {
	await page.goto('/login');
	await page.getByLabel('Nama pengguna').fill('admin');
	await page.getByLabel('Kata sandi').fill('kuda-baterai-staples-benar');
	await page.getByRole('button', { name: 'Masuk', exact: true }).click();
	await expect(page.getByRole('heading', { name: /Selamat datang/ })).toBeVisible();
}

/** A visit today of a new patient in the unit POLI-UMUM. */
async function visitOf(page: Page, nik: string, full_name: string, birth_date: string) {
	const units = await call(page, 'GET', 'units');
	const unit = units.items.find((u: { code: string }) => u.code === 'POLI-UMUM');
	const patient = await call(page, 'POST', 'patients', {
		nik,
		full_name,
		birth_date,
		sex: 'female'
	});
	return call(page, 'POST', 'visits', { patient_id: patient.id, unit_id: unit.id });
}

test('a screening is filled, scored, signed and registered', async ({ page }) => {
	await signIn(page);
	const visit = await visitOf(page, '3301010101010001', 'Yohana Contoh', '1972-03-14');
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

test('observations are recorded again and read as one table', async ({ page }) => {
	await signIn(page);
	const visit = await visitOf(page, '3301010101010013', 'Sari Contoh', '1980-06-01');

	for (const [glucose, outcome] of [
		['60', 'Hipoglikemia level 1'],
		['120', '70 sampai 180 mg/dL']
	]) {
		await page.goto(`/forms/visit/${visit.id}/glucose`);
		await page.getByLabel('Gula darah, mg/dL').fill(glucose!);
		await page.getByLabel('Waktu', { exact: true }).selectOption('Sewaktu');
		await expect(page.getByText(outcome!)).toBeVisible();
		await page.getByRole('button', { name: 'Tanda tangani' }).click();
		await expect(page.getByText(/diamati/)).toBeVisible();
	}

	await page.getByRole('link', { name: 'Formulir kunjungan ini' }).click();
	await expect(page.getByText(/2 catatan/)).toBeVisible();
	await page.getByRole('link', { name: 'Catatan cek gula darah' }).click();
	await expect(page.getByRole('cell', { name: '60', exact: true })).toBeVisible();
	await expect(page.getByRole('cell', { name: '120', exact: true })).toBeVisible();
});

test('a consent is signed on the screen and reads as a letter', async ({ page }) => {
	await signIn(page);
	const visit = await visitOf(page, '3301010101010021', 'Wati Contoh', '1990-02-10');

	await page.goto(`/forms/visit/${visit.id}/privacy_request`);
	// By id: the signature pad's label holds the same words and may be drawn first.
	await page.locator('#q-signer').selectOption('pasien sendiri');
	await page.locator('#q-signer_name').fill('Wati Contoh');
	await page.getByLabel('kamar tersendiri').check();
	await page.locator('#signer-declarant').fill('Wati Contoh');
	const pad = page.getByRole('img', { name: 'Tanda tangan yang menyatakan' });
	await pad.scrollIntoViewIfNeeded();
	const box = (await pad.boundingBox())!;
	await page.mouse.move(box.x + 40, box.y + 40);
	await page.mouse.down();
	await page.mouse.move(box.x + 120, box.y + 80, { steps: 5 });
	await page.mouse.up();
	await page.getByRole('button', { name: 'Tanda tangani' }).click();

	await expect(page.getByText('Saya meminta privasi berupa: kamar tersendiri.')).toBeVisible();
	await expect(page.getByRole('img', { name: 'Tanda tangan' })).toBeVisible();
});

test('infections are recorded per day and read as a rate', async ({ page }) => {
	await signIn(page);
	await page.goto('/quality');
	await page.getByRole('button', { name: 'Buat catatan' }).click();
	const dialog = page.getByRole('dialog', { name: 'Buat catatan' });
	await dialog.getByLabel('Cari').fill('harian per ruang');
	await dialog.getByRole('link', { name: /Surveilans HAIs harian/ }).click();
	await page.waitForURL(/quality\/new\/hais_daily/);

	const inputs = page.locator('input[id^="q-"]');
	await expect(inputs.first()).toBeVisible();
	for (const input of await inputs.all()) await input.fill('0');
	await page.locator('#q-patient_days').fill('40');
	await page.locator('#q-ventilator_days').fill('20');
	await page.locator('#q-vap').fill('1');
	await page.getByRole('button', { name: 'Simpan', exact: true }).click();
	await expect(page.getByText(/Dicatat oleh/)).toBeVisible();

	await page.goto('/quality/report');
	await page.getByLabel('Formulir').selectOption('hais_daily');
	await expect(page.getByRole('row', { name: /Laju VAP/ })).toContainText('50');
});
