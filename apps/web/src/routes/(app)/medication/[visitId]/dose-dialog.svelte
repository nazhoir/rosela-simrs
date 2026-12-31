<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- One dose given to the patient, or not given and why. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, t } from '@rosela/i18n';
	import { Badge, Dialog, Field, Input, Select } from '@rosela/ui';
	import { page } from '$app/state';
	import { api } from '#lib/api.js';
	import FormActions from '#lib/components/form-actions.svelte';
	import { given } from '#lib/forms.js';
	import { session } from '#lib/session.svelte.js';

	let {
		drug,
		people,
		onclose,
		onsaved
	}: {
		/** The drug to record, or null while the dialog is closed. */
		drug: Schemas['HandedDrug'] | null;
		people: Schemas['Employee'][];
		onclose: () => void;
		onsaved: (data: Schemas['VisitMedication']) => void;
	} = $props();

	const statuses: Schemas['DoseStatus'][] = ['given', 'held', 'refused', 'missed'];
	let failure = $state<string | null>(null);
	let busy = $state(false);
	let form = $state({
		status: 'given' as Schemas['DoseStatus'],
		quantity: '1',
		dose: '',
		given_at: '',
		note: '',
		checked_by: ''
	});
	$effect(() => {
		if (!drug) return;
		failure = null;
		form = {
			status: 'given',
			quantity: String(Math.min(1, Number(drug.left))),
			dose: drug.dose,
			given_at: '',
			note: '',
			checked_by: ''
		};
	});

	async function save(e: SubmitEvent) {
		e.preventDefault();
		if (!drug) return;
		busy = true;
		const isGiven = form.status === 'given';
		const { data, error } = await api.POST(
			'/api/v1/facilities/{facility_id}/visits/{visit_id}/doses',
			{
				params: { path: { facility_id: session.facilityId!, visit_id: page.params.visitId! } },
				body: {
					dispense_item_id: drug.dispense_item_id,
					compound_id: drug.compound_id,
					status: form.status,
					quantity: isGiven ? form.quantity.trim().replace(',', '.') : undefined,
					dose: given(form.dose),
					given_at: form.given_at ? new Date(form.given_at).toISOString() : undefined,
					note: given(form.note),
					checked_by: isGiven && form.checked_by ? form.checked_by : undefined
				}
			}
		);
		busy = false;
		if (data) onsaved(data);
		else failure = errorText(error);
	}
</script>

<Dialog
	open={!!drug}
	title="Catat pemberian {drug?.name ?? ''}"
	description={drug ? `${drug.dose}, ${drug.frequency} · ${t(`route.${drug.route}`)}` : undefined}
	error={failure}
	{onclose}
>
	{#if drug}
		<form class="grid gap-4" onsubmit={save}>
			<div class="grid gap-4 sm:grid-cols-2">
				<Field label="Status" id="dose-status">
					<Select id="dose-status" bind:value={form.status}>
						{#each statuses as s (s)}<option value={s}>{t(`dose.status.${s}`)}</option>{/each}
					</Select>
				</Field>
				<Field label="Waktu (kosongkan bila sekarang)" id="dose-at">
					<Input id="dose-at" type="datetime-local" bind:value={form.given_at} />
				</Field>
				{#if form.status === 'given'}
					<Field label="Jumlah ({drug.unit}), sisa {Number(drug.left)}" id="dose-quantity">
						<Input id="dose-quantity" bind:value={form.quantity} inputmode="decimal" required />
					</Field>
					<Field label="Dosis" id="dose-dose">
						<Input id="dose-dose" bind:value={form.dose} />
					</Field>
				{/if}
			</div>
			{#if form.status === 'given' && drug.high_alert}
				<div class="grid gap-2">
					<p><Badge tone="danger">High alert</Badge></p>
					<Field label="Diperiksa ulang oleh" id="dose-check">
						<Select id="dose-check" bind:value={form.checked_by} required>
							<option value="" disabled>Pilih petugas kedua</option>
							{#each people as p (p.id)}<option value={p.id}>{p.full_name}</option>{/each}
						</Select>
					</Field>
				</div>
			{/if}
			<Field label={form.status === 'given' ? 'Catatan' : 'Alasan tidak diberikan'} id="dose-note">
				<Input id="dose-note" bind:value={form.note} required={form.status !== 'given'} />
			</Field>
			<FormActions label="Simpan pemberian" loading={busy} oncancel={onclose} />
		</form>
	{/if}
</Dialog>
