// SPDX-License-Identifier: AGPL-3.0-or-later
// A birth that makes a patient record, an immunisation, the medical résumé
// and a death. Runs after phase0, which sets the installation up and adds
// the unit POLI-UMUM.
import { expect, test } from '@playwright/test';

test('a child is born, immunised, and a patient dies', async ({ page }) => {
	await page.goto('/login');
	await page.getByLabel('Nama pengguna').fill('admin');
	await page.getByLabel('Kata sandi').fill('kuda-baterai-staples-benar');
	await page.getByRole('button', { name: 'Masuk', exact: true }).click();
	await expect(page.getByRole('heading', { name: /Selamat datang/ })).toBeVisible();

	// A visit today of a new patient.
	const { visit, patient } = await page.evaluate(async () => {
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
		const units = await (await fetch(`${base}/units`)).json();
		const unit = units.items.find((u: { code: string }) => u.code === 'POLI-UMUM');
		const patient = await post('patients', {
			nik: '3301015505900093',
			full_name: 'Melati Contoh',
			birth_date: '1990-05-15',
			sex: 'female'
		});
		const visit = await post('visits', { patient_id: patient.id, unit_id: unit.id });
		return { visit: visit.id as string, patient: patient.id as string };
	});

	await page.goto(`/exam/${visit}`);
	await page.getByRole('button', { name: 'Catat kelahiran' }).click();
	const birth = page.getByRole('dialog', { name: 'Catat kelahiran' });
	await birth.getByLabel('Berat (gram)').fill('3100');
	await birth.getByRole('button', { name: 'Simpan' }).click();
	await expect(birth).toBeHidden();

	// The child has a record of its own, where the first vaccine is noted.
	await page.getByRole('link', { name: /Bayi Ny. Melati Contoh/ }).click();
	await expect(page.getByRole('heading', { name: 'Bayi Ny. Melati Contoh' })).toBeVisible();
	await page.getByRole('button', { name: 'Catat imunisasi' }).click();
	const shot = page.getByRole('dialog', { name: 'Catat imunisasi' });
	await shot.getByLabel('Vaksin').fill('HB-0');
	await shot.getByRole('button', { name: 'Simpan' }).click();
	await expect(page.getByRole('cell', { name: 'HB-0' })).toBeVisible();

	await page.goto('/life-events');
	await expect(page.getByRole('row', { name: /Bayi Ny. Melati Contoh/ })).toBeVisible();

	await page.goto(`/exam/${visit}/resume`);
	await expect(page.getByText('Melati Contoh', { exact: true })).toBeVisible();

	// Recorded by hand, and from then on no visit can be registered.
	await page.goto(`/patients/${patient}`);
	await page.getByRole('button', { name: 'Catat kematian pasien' }).click();
	const death = page.getByRole('dialog', { name: 'Catat kematian pasien' });
	await death.getByLabel('Penyebab langsung').fill('Perdarahan');
	await death.getByRole('button', { name: 'Simpan' }).click();
	await expect(page.getByText('Pasien sudah meninggal')).toBeVisible();
	await page.goto('/life-events');
	await page.getByRole('button', { name: 'Kematian', exact: true }).click();
	await expect(page.getByRole('row', { name: /Melati Contoh/ })).toBeVisible();
});
