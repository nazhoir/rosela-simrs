<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Records what was measured and collected from a donor. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, t } from '@rosela/i18n';
	import { Dialog, Field, Input, Select, Textarea } from '@rosela/ui';
	import { api } from '#lib/api.js';
	import FormActions from '#lib/components/form-actions.svelte';
	import { given } from '#lib/forms.js';
	import { today } from '#lib/format.js';
	import { session } from '#lib/session.svelte.js';
	import { groupText } from './blood.js';

	let {
		donor,
		onclose,
		saved
	}: { donor: Schemas['Donor']; onclose: () => void; saved: () => void } = $props();

	const facility_id = session.facilityId!;
	const kinds = ['voluntary', 'replacement', 'autologous'] as const;
	const bagKinds = ['single', 'double', 'triple', 'quadruple'] as const;
	let form = $state({
		donated_on: today(),
		kind: 'voluntary' as Schemas['DonationKind'],
		place: '',
		bag_kind: 'triple' as Schemas['BagKind'],
		volume_ml: 350,
		weight_kg: '',
		haemoglobin: '',
		systolic: '',
		diastolic: '',
		exception: ''
	});
	let failure = $state<string | null>(null);
	let busy = $state(false);

	async function save(e: SubmitEvent) {
		e.preventDefault();
		busy = true;
		const { error } = await api.POST('/api/v1/facilities/{facility_id}/blood/donations', {
			params: { path: { facility_id } },
			body: {
				donor_id: donor.id,
				donated_on: form.donated_on,
				kind: form.kind,
				place: given(form.place),
				bag_kind: form.bag_kind,
				volume_ml: Number(form.volume_ml),
				weight_kg: String(form.weight_kg),
				haemoglobin: String(form.haemoglobin),
				systolic: Number(form.systolic),
				diastolic: Number(form.diastolic),
				exception: given(form.exception)
			}
		});
		busy = false;
		failure = error ? errorText(error) : null;
		if (failure) return;
		saved();
		onclose();
	}
</script>

<Dialog
	open
	title="Donasi baru"
	description={`${donor.full_name}, golongan darah ${groupText(donor)}.`}
	size="lg"
	error={failure}
	{onclose}
>
	<form class="grid gap-4 sm:grid-cols-2" onsubmit={save}>
		<Field label="Tanggal" id="donated_on">
			<Input id="donated_on" type="date" required max={today()} bind:value={form.donated_on} />
		</Field>
		<Field label="Jenis donasi" id="kind">
			<Select id="kind" bind:value={form.kind}>
				{#each kinds as k (k)}<option value={k}>{t(`blood.donation.${k}`)}</option>{/each}
			</Select>
		</Field>
		<Field label="Berat badan (kg)" id="weight_kg">
			<Input id="weight_kg" type="number" required min={1} step="0.1" bind:value={form.weight_kg} />
		</Field>
		<Field label="Hemoglobin (g/dL)" id="haemoglobin">
			<Input
				id="haemoglobin"
				type="number"
				required
				min={1}
				step="0.1"
				bind:value={form.haemoglobin}
			/>
		</Field>
		<Field label="Tekanan sistolik" id="systolic">
			<Input id="systolic" type="number" required min={40} max={300} bind:value={form.systolic} />
		</Field>
		<Field label="Tekanan diastolik" id="diastolic">
			<Input id="diastolic" type="number" required min={20} max={200} bind:value={form.diastolic} />
		</Field>
		<Field label="Kantong" id="bag_kind" hint="Menentukan berapa komponen yang bisa dipisah.">
			<Select id="bag_kind" bind:value={form.bag_kind}>
				{#each bagKinds as k (k)}<option value={k}>{t(`blood.bag_kind.${k}`)}</option>{/each}
			</Select>
		</Field>
		<Field label="Volume" id="volume_ml">
			<Select id="volume_ml" bind:value={form.volume_ml}>
				<option value={350}>350 mL</option>
				<option value={450}>450 mL</option>
			</Select>
		</Field>
		<Field label="Tempat (opsional)" id="place" hint="Misalnya nama kegiatan mobile unit.">
			<Input id="place" maxlength={200} bind:value={form.place} />
		</Field>
		<Field
			label="Izin dokter (opsional)"
			id="exception"
			hint="Isi bila ada syarat donor yang tidak terpenuhi: siapa dokternya dan alasannya."
		>
			<Textarea id="exception" rows={2} maxlength={300} bind:value={form.exception} />
		</Field>
		<div class="sm:col-span-2">
			<FormActions label="Simpan donasi" loading={busy} oncancel={onclose} />
		</div>
	</form>
</Dialog>
