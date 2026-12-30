<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Changes a stay: another bed, another attending doctor (DPJP), or the
     discharge with its summary (resume medis). -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, t } from '@rosela/i18n';
	import { Dialog, Field, Input, Select, Textarea } from '@rosela/ui';
	import { api } from '#lib/api.js';
	import FormActions from '#lib/components/form-actions.svelte';
	import { session } from '#lib/session.svelte.js';
	import type { StayAction } from './stay.js';

	type Admission = Schemas['Admission'];
	let {
		freeBeds,
		doctors,
		onsaved
	}: {
		freeBeds: Schemas['BoardBed'][];
		doctors: Schemas['Employee'][];
		onsaved: (admission: Admission) => void;
	} = $props();

	const kinds: Schemas['DischargeKind'][] = [
		'on_advice',
		'against_advice',
		'referred',
		'absconded',
		'died'
	];
	const conditions: Schemas['DischargeCondition'][] = [
		'recovered',
		'improved',
		'not_improved',
		'died'
	];

	const facility_id = session.facilityId!;
	let action = $state<StayAction | null>(null);
	let current = $state<Admission | null>(null);
	let failure = $state<string | null>(null);
	let busy = $state(false);
	/** The visit the texts below were typed for; they never carry over to another. */
	let typedFor = '';
	const emptyMove = { bed_id: '', reason: '' };
	let move = $state({ ...emptyMove });
	let attending = $state('');
	const emptyOut = {
		kind: 'on_advice' as Schemas['DischargeKind'],
		condition: 'improved' as Schemas['DischargeCondition'],
		time_of_death: '',
		referred_to: '',
		reason: '',
		hospital_course: '',
		instructions: '',
		follow_up: ''
	};
	let out = $state({ ...emptyOut });

	export function start(which: StayAction, admission: Admission) {
		current = admission;
		attending = admission.attending_id;
		if (typedFor !== admission.visit.id) {
			typedFor = admission.visit.id;
			move = { ...emptyMove };
			out = { ...emptyOut };
		}
		failure = null;
		action = which;
	}

	function close() {
		action = null;
		failure = null;
	}

	async function act(e: SubmitEvent) {
		e.preventDefault();
		if (!current) return;
		busy = true;
		const path = { facility_id, visit_id: current.visit.id };
		const res =
			action === 'transfer'
				? await api.POST(
						'/api/v1/facilities/{facility_id}/inpatient/admissions/{visit_id}/transfer',
						{ params: { path }, body: move }
					)
				: action === 'attending'
					? await api.PUT(
							'/api/v1/facilities/{facility_id}/inpatient/admissions/{visit_id}/attending',
							{ params: { path }, body: { attending_id: attending } }
						)
					: await api.POST(
							'/api/v1/facilities/{facility_id}/inpatient/admissions/{visit_id}/discharge',
							{
								params: { path },
								body: {
									kind: out.kind,
									condition: out.condition,
									time_of_death: out.time_of_death
										? new Date(out.time_of_death).toISOString()
										: undefined,
									referred_to: out.referred_to || undefined,
									reason: out.reason || undefined,
									hospital_course: out.hospital_course,
									instructions: out.instructions || undefined,
									follow_up: out.follow_up || undefined
								}
							}
						);
		busy = false;
		if (res.data) {
			close();
			typedFor = '';
			onsaved(res.data);
		} else failure = errorText(res.error);
	}
</script>

<Dialog
	open={!!action}
	title={action === 'transfer'
		? 'Pindah tempat tidur'
		: action === 'attending'
			? 'Ganti DPJP'
			: 'Pulangkan pasien'}
	description={action === 'discharge'
		? 'Diagnosis utama diisi dulu di rekam medis. Resep draf terakhir ikut dikirim ke farmasi.'
		: current?.visit.patient_name}
	size={action === 'discharge' ? 'lg' : 'md'}
	error={failure}
	onclose={close}
>
	<form class="grid gap-3" onsubmit={act}>
		{#if action === 'transfer'}
			<Field label="Tempat tidur tujuan" id="to">
				<Select id="to" bind:value={move.bed_id}>
					<option value="">Pilih tempat tidur kosong</option>
					{#each freeBeds as b (b.bed_id)}
						<option value={b.bed_id}>
							{b.unit_name} · {b.room_name}
							{b.bed_code} · {t(`care_class.${b.care_class}`)}
						</option>
					{/each}
				</Select>
			</Field>
			<Field label="Alasan pindah" id="why">
				<Input id="why" bind:value={move.reason} />
			</Field>
		{:else if action === 'attending'}
			<Field label="DPJP baru" id="new-dpjp">
				<Select id="new-dpjp" bind:value={attending}>
					{#each doctors as d (d.id)}<option value={d.id}>{d.full_name}</option>{/each}
				</Select>
			</Field>
		{:else}
			<div class="grid gap-3 sm:grid-cols-2">
				<Field label="Cara keluar" id="kind">
					<Select id="kind" bind:value={out.kind}>
						{#each kinds as k (k)}<option value={k}>
								{t(`discharge.kind.${k}`)}
							</option>{/each}
					</Select>
				</Field>
				<Field label="Keadaan keluar" id="cond">
					<Select id="cond" bind:value={out.condition}>
						{#each conditions as c (c)}<option value={c}>
								{t(`discharge.condition.${c}`)}
							</option>{/each}
					</Select>
				</Field>
				{#if out.kind === 'referred'}
					<Field label="Faskes tujuan" id="ref">
						<Input id="ref" bind:value={out.referred_to} />
					</Field>
				{/if}
				{#if out.kind === 'died'}
					<Field label="Waktu meninggal" id="tod">
						<Input id="tod" type="datetime-local" bind:value={out.time_of_death} />
					</Field>
				{/if}
			</div>
			{#if out.kind === 'referred' || out.kind === 'against_advice'}
				<Field label="Alasan" id="reason">
					<Textarea id="reason" rows={2} bind:value={out.reason} />
				</Field>
			{/if}
			<Field label="Ringkasan perawatan" id="course">
				<Textarea id="course" rows={4} bind:value={out.hospital_course} />
			</Field>
			<Field label="Instruksi di rumah (opsional)" id="instr">
				<Textarea id="instr" rows={2} bind:value={out.instructions} />
			</Field>
			<Field label="Kontrol (opsional)" id="fu">
				<Input id="fu" placeholder="Poli penyakit dalam, 1 minggu" bind:value={out.follow_up} />
			</Field>
		{/if}
		<FormActions
			label={action === 'discharge' ? 'Pulangkan pasien' : t('action.save')}
			loading={busy}
			oncancel={close}
		/>
	</form>
</Dialog>
