<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Admits a patient to a bed: one found by name, or one the emergency
     department sent. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, t } from '@rosela/i18n';
	import { Badge, Button, Dialog, Field, Input, Select, Textarea } from '@rosela/ui';
	import { api } from '#lib/api.js';
	import FormActions from '#lib/components/form-actions.svelte';
	import PatientSearch from '#lib/components/patient-search.svelte';
	import { session } from '#lib/session.svelte.js';

	let {
		freeBeds,
		doctors,
		onadmitted
	}: {
		freeBeds: Schemas['BoardBed'][];
		doctors: Schemas['Employee'][];
		onadmitted: (admission: Schemas['Admission']) => void;
	} = $props();

	const facility_id = session.facilityId!;
	let open = $state(false);
	let failure = $state<string | null>(null);
	let busy = $state(false);
	let q = $state('');
	let results = $state<Schemas['PatientSummary'][]>([]);
	const emptyAdmission = {
		patient_id: '',
		patient_name: '',
		bed_id: '',
		attending_id: '',
		origin: 'direct' as Schemas['AdmissionOrigin'],
		origin_visit_id: '',
		payer: 'self_pay' as Schemas['Payer'],
		entitled_class: '' as Schemas['EntitledClass'] | '',
		admission_diagnosis: '',
		note: ''
	};
	let admission = $state({ ...emptyAdmission });

	/** Opens the form, empty or for a patient who waits in the emergency department. */
	export function start(pending?: Schemas['PendingAdmission']) {
		admission = pending
			? {
					...emptyAdmission,
					patient_id: pending.patient_id,
					patient_name: `${pending.patient_name} · No. RM ${pending.mrn}`,
					origin: 'emergency',
					origin_visit_id: pending.visit_id,
					attending_id: pending.practitioner_id ?? '',
					payer: pending.payer,
					admission_diagnosis: pending.diagnosis ?? ''
				}
			: { ...emptyAdmission };
		q = '';
		results = [];
		failure = null;
		open = true;
	}

	function close() {
		open = false;
		failure = null;
	}

	async function admit(e: SubmitEvent) {
		e.preventDefault();
		busy = true;
		const { data, error } = await api.POST(
			'/api/v1/facilities/{facility_id}/inpatient/admissions',
			{
				params: { path: { facility_id } },
				body: {
					patient_id: admission.patient_id,
					bed_id: admission.bed_id,
					attending_id: admission.attending_id,
					origin: admission.origin,
					origin_visit_id: admission.origin_visit_id || undefined,
					payer: admission.payer,
					entitled_class: admission.entitled_class || undefined,
					admission_diagnosis: admission.admission_diagnosis,
					note: admission.note || undefined
				}
			}
		);
		busy = false;
		if (data) {
			close();
			onadmitted(data);
		} else failure = errorText(error);
	}
</script>

<Dialog {open} title="Pasien masuk rawat inap" size="lg" error={failure} onclose={close}>
	<form class="grid gap-3" onsubmit={admit}>
		{#if admission.patient_id}
			<p class="text-sm">
				<strong>{admission.patient_name}</strong>
				{#if admission.origin === 'emergency'}<Badge>
						{t('admission.origin.emergency')}
					</Badge>{/if}
				<Button
					size="sm"
					variant="link"
					onclick={() =>
						(admission = { ...admission, patient_id: '', origin: 'direct', origin_visit_id: '' })}
				>
					Ganti
				</Button>
			</p>
		{:else}
			<PatientSearch
				bind:q
				bind:results
				onpick={(p) =>
					(admission = {
						...admission,
						patient_id: p.id,
						patient_name: `${p.full_name} · No. RM ${p.mrn}`
					})}
				onerror={(message) => (failure = message)}
			/>
		{/if}
		<div class="grid gap-3 sm:grid-cols-2">
			<Field label="Tempat tidur" id="bed">
				<Select id="bed" bind:value={admission.bed_id}>
					<option value="">Pilih tempat tidur kosong</option>
					{#each freeBeds as b (b.bed_id)}
						<option value={b.bed_id}>
							{b.unit_name} · {b.room_name}
							{b.bed_code} · {t(`care_class.${b.care_class}`)}
							{b.room_sex !== 'mixed' ? `· ${t(`room_sex.${b.room_sex}`)}` : ''}
						</option>
					{/each}
				</Select>
			</Field>
			<Field label="Dokter penanggung jawab (DPJP)" id="dpjp">
				<Select id="dpjp" bind:value={admission.attending_id}>
					<option value="">Pilih dokter</option>
					{#each doctors as d (d.id)}<option value={d.id}>{d.full_name}</option>{/each}
				</Select>
			</Field>
			{#if admission.origin !== 'emergency'}
				<Field label="Asal" id="origin">
					<Select id="origin" bind:value={admission.origin}>
						<option value="direct">{t('admission.origin.direct')}</option>
						<option value="outpatient">{t('admission.origin.outpatient')}</option>
					</Select>
				</Field>
			{/if}
			<Field label="Penjamin" id="payer">
				<Select id="payer" bind:value={admission.payer}>
					<option value="self_pay">{t('payer.self_pay')}</option>
					<option value="bpjs">{t('payer.bpjs')}</option>
				</Select>
			</Field>
			{#if admission.payer === 'bpjs'}
				<Field label="Hak kelas peserta" id="entitled">
					<Select id="entitled" bind:value={admission.entitled_class}>
						<option value="">Belum diketahui</option>
						{#each ['class_1', 'class_2', 'class_3'] as c (c)}
							<option value={c}>{t(`care_class.${c}`)}</option>
						{/each}
					</Select>
				</Field>
			{/if}
		</div>
		<Field label="Diagnosis masuk" id="adx">
			<Input id="adx" bind:value={admission.admission_diagnosis} />
		</Field>
		<Field label="Catatan (opsional)" id="anote">
			<Textarea id="anote" rows={2} bind:value={admission.note} />
		</Field>
		<FormActions
			label="Terima pasien"
			loading={busy}
			disabled={!admission.patient_id || !admission.bed_id || !admission.attending_id}
			oncancel={close}
		/>
	</form>
</Dialog>
