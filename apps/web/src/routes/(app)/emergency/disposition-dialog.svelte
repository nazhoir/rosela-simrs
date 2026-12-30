<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Ends an emergency visit with its disposition. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, t } from '@rosela/i18n';
	import { Dialog, Field, Input, Select, Textarea } from '@rosela/ui';
	import { api } from '#lib/api.js';
	import FormActions from '#lib/components/form-actions.svelte';
	import { session } from '#lib/session.svelte.js';

	type Visit = Schemas['EmergencyVisit'];
	type Disposition = Schemas['Disposition'];
	let {
		doctors,
		onsaved
	}: {
		doctors: Schemas['Employee'][];
		onsaved: (visit: Visit) => void;
	} = $props();

	const dispositions: Disposition[] = [
		'discharged',
		'admitted',
		'referred',
		'against_advice',
		'left_unseen',
		'died',
		'dead_on_arrival'
	];

	const facility_id = session.facilityId!;
	let open = $state(false);
	let failure = $state<string | null>(null);
	let busy = $state(false);
	let current = $state<Visit | null>(null);
	const emptyDisposition = {
		disposition: 'discharged' as Disposition,
		practitioner_id: '',
		destination: '',
		reason: '',
		time_of_death: '',
		note: ''
	};
	let dispo = $state({ ...emptyDisposition });

	export function start(visit: Visit) {
		current = visit;
		dispo = { ...emptyDisposition, practitioner_id: visit.visit.practitioner_id ?? '' };
		failure = null;
		open = true;
	}

	function close() {
		open = false;
		failure = null;
	}

	async function saveDisposition(e: SubmitEvent) {
		e.preventDefault();
		if (!current) return;
		busy = true;
		const { data, error } = await api.POST(
			'/api/v1/facilities/{facility_id}/emergency/visits/{visit_id}/disposition',
			{
				params: { path: { facility_id, visit_id: current.visit.id } },
				body: {
					disposition: dispo.disposition,
					practitioner_id: dispo.practitioner_id || undefined,
					destination: dispo.destination || undefined,
					reason: dispo.reason || undefined,
					time_of_death: dispo.time_of_death
						? new Date(dispo.time_of_death).toISOString()
						: undefined,
					note: dispo.note || undefined
				}
			}
		);
		busy = false;
		if (data) {
			close();
			onsaved(data);
		} else failure = errorText(error);
	}
</script>

<Dialog
	{open}
	title="Disposisi"
	description="Mengakhiri kunjungan IGD. Diagnosis utama diisi dulu di rekam medis, kecuali pasien pergi sebelum diperiksa atau meninggal sebelum tiba."
	size="lg"
	error={failure}
	onclose={close}
>
	<form class="grid gap-3" onsubmit={saveDisposition}>
		<div class="grid gap-3 sm:grid-cols-2">
			<Field label="Disposisi" id="dispo">
				<Select id="dispo" bind:value={dispo.disposition}>
					{#each dispositions as d (d)}
						<option value={d}>{t(`emergency.disposition.${d}`)}</option>
					{/each}
				</Select>
			</Field>
			{#if dispo.disposition !== 'left_unseen'}
				<Field label="Dokter penanggung jawab" id="dpjp">
					<Select id="dpjp" bind:value={dispo.practitioner_id}>
						<option value="">Pilih dokter</option>
						{#each doctors as d (d.id)}<option value={d.id}>{d.full_name}</option>{/each}
					</Select>
				</Field>
			{/if}
			{#if dispo.disposition === 'admitted' || dispo.disposition === 'referred'}
				<Field label={dispo.disposition === 'admitted' ? 'Ruang rawat' : 'Faskes tujuan'} id="dest">
					<Input id="dest" bind:value={dispo.destination} />
				</Field>
			{/if}
			{#if dispo.disposition === 'died' || dispo.disposition === 'dead_on_arrival'}
				<Field label="Waktu meninggal" id="tod">
					<Input id="tod" type="datetime-local" bind:value={dispo.time_of_death} />
				</Field>
			{/if}
		</div>
		{#if dispo.disposition === 'referred' || dispo.disposition === 'against_advice'}
			<Field label="Alasan" id="reason">
				<Textarea id="reason" rows={2} bind:value={dispo.reason} />
			</Field>
		{/if}
		<Field label="Catatan (opsional)" id="dispo-note">
			<Textarea id="dispo-note" rows={2} bind:value={dispo.note} />
		</Field>
		<FormActions label="Simpan disposisi" loading={busy} oncancel={close} />
	</form>
</Dialog>
