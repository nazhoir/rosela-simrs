<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Sends an outgoing referral through Sisrute. The form starts with what
     the record holds; whoever sends it checks and completes it. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, t } from '@rosela/i18n';
	import { Checkbox, Collapsible, Dialog, Field, Input, Select, Textarea } from '@rosela/ui';
	import { onMount } from 'svelte';
	import { api } from '#lib/api.js';
	import FormActions from '#lib/components/form-actions.svelte';
	import { given } from '#lib/forms.js';
	import { session } from '#lib/session.svelte.js';
	import SisruteCode from './sisrute-code.svelte';

	let {
		referral,
		onclose,
		onsent
	}: {
		referral: Schemas['PatientReferral'];
		onclose: () => void;
		onsent: () => void;
	} = $props();

	type Code = Schemas['CodedName'] | null;
	// svelte-ignore state_referenced_locally
	const path = { facility_id: session.facilityId!, referral_id: referral.id };
	const kinds: Schemas['SisruteKind'][] = ['outpatient', 'emergency', 'partial'];
	const criteria = [
		'criterion',
		'special_criterion',
		'staff',
		'service_category',
		'care_class',
		'care_kind',
		'equipment',
		'infrastructure'
	] as const;

	let draft = $state<Schemas['SisruteDraft'] | null>(null);
	let kind = $state<Schemas['SisruteKind']>('emergency');
	let codes = $state<Partial<Record<Schemas['SisruteList'], Code>>>({});
	let conscious = $state(true);
	let pain = $state('0');
	let form = $state({
		other_reason: '',
		bpjs_referral_number: '',
		doctor_name: '',
		doctor_nik: '',
		officer_name: '',
		officer_nik: '',
		findings: '',
		blood_pressure: '',
		pulse: '',
		temperature: '',
		respiration: '',
		general_condition: '',
		allergy: '',
		laboratory: '',
		radiology: '',
		treatment: ''
	});
	let failure = $state<string | null>(null);
	let busy = $state(false);

	onMount(async () => {
		const { data, error } = await api.GET(
			'/api/v1/facilities/{facility_id}/referrals/{referral_id}/sisrute',
			{ params: { path } }
		);
		if (!data) {
			failure = errorText(error);
			return;
		}
		draft = data;
		form = {
			...form,
			doctor_name: data.doctor_name ?? '',
			doctor_nik: data.doctor_nik ?? '',
			officer_name: data.officer_name,
			officer_nik: data.officer_nik ?? '',
			findings: data.findings,
			blood_pressure: data.blood_pressure ?? '',
			pulse: data.pulse ?? '',
			temperature: data.temperature ?? '',
			respiration: data.respiration ?? '',
			allergy: data.allergy ?? '',
			treatment: data.treatment ?? ''
		};
	});

	async function send(e: SubmitEvent) {
		e.preventDefault();
		const { facility, reason, diagnosis } = codes;
		if (!facility || !reason || !diagnosis) {
			failure = 'Pilih fasilitas tujuan, alasan dan diagnosis dari daftar Sisrute.';
			return;
		}
		busy = true;
		const { data, error } = await api.POST(
			'/api/v1/facilities/{facility_id}/referrals/{referral_id}/sisrute',
			{
				params: { path },
				body: {
					...form,
					other_reason: given(form.other_reason),
					bpjs_referral_number: given(form.bpjs_referral_number),
					allergy: given(form.allergy),
					laboratory: given(form.laboratory),
					radiology: given(form.radiology),
					treatment: given(form.treatment),
					kind,
					facility,
					reason,
					diagnosis,
					service: codes.service?.code,
					criteria: {
						criterion: codes.criterion?.code ?? null,
						special_criterion: codes.special_criterion?.code ?? null,
						staff: codes.staff?.code ?? null,
						service_category: codes.service_category?.code ?? null,
						care_class: codes.care_class?.code ?? null,
						care_kind: codes.care_kind?.code ?? null,
						equipment: codes.equipment?.code ?? null,
						infrastructure: codes.infrastructure?.code ?? null
					},
					conscious,
					pain: Number(pain)
				}
			}
		);
		busy = false;
		failure = error ? errorText(error) : null;
		if (data) onsent();
	}
</script>

<Dialog
	open
	title="Kirim ke Sisrute"
	description={draft
		? `${draft.patient_name} · ${draft.mrn} · NIK ${draft.nik ?? 'belum ada'}`
		: undefined}
	size="xl"
	error={failure}
	{onclose}
>
	{#if draft}
		<form class="grid gap-5" onsubmit={send}>
			<p class="text-sm text-muted-foreground">
				Rujukan tercatat: {draft.other_facility}, {draft.diagnosis}{draft.reason
					? `, ${draft.reason}`
					: ''}. Sisrute memakai kodenya sendiri, jadi pilih lagi dari daftarnya.
			</p>
			<div class="grid gap-3 sm:grid-cols-2">
				<Field label="Jenis rujukan" id="sisrute-kind">
					<Select id="sisrute-kind" bind:value={kind}>
						{#each kinds as k (k)}
							<option value={k}>{t(`sisrute.kind.${k}`)}</option>
						{/each}
					</Select>
				</Field>
				<SisruteCode list="facility" bind:value={codes.facility} />
				<SisruteCode list="diagnosis" bind:value={codes.diagnosis} />
				<SisruteCode list="reason" bind:value={codes.reason} />
				<Field label="Alasan lain (opsional)" id="sisrute-other">
					<Input id="sisrute-other" bind:value={form.other_reason} />
				</Field>
				<Field label="Nomor rujukan BPJS (opsional)" id="sisrute-bpjs">
					<Input id="sisrute-bpjs" bind:value={form.bpjs_referral_number} />
				</Field>
			</div>

			<Collapsible.Root>
				<Collapsible.Trigger
					class="cursor-pointer text-left text-sm font-medium underline-offset-4 hover:underline"
				>
					Pelayanan dan kriteria yang dibutuhkan
				</Collapsible.Trigger>
				<Collapsible.Content class="mt-3 grid gap-3 sm:grid-cols-2">
					<SisruteCode list="service" optional bind:value={codes.service} />
					{#each criteria as c (c)}
						{#if c !== 'criterion'}
							<SisruteCode list={c} optional bind:value={codes[c]} />
						{:else if codes.diagnosis}
							<SisruteCode list={c} optional about={codes.diagnosis.code} bind:value={codes[c]} />
						{/if}
					{/each}
				</Collapsible.Content>
			</Collapsible.Root>

			<div class="grid gap-3">
				<h3 class="font-semibold">Kondisi pasien</h3>
				<Field label="Anamnesis dan pemeriksaan fisik" id="sisrute-findings">
					<Textarea id="sisrute-findings" rows={4} bind:value={form.findings} />
				</Field>
				<div class="grid gap-3 sm:grid-cols-4">
					<Field label="Tekanan darah" id="sisrute-bp">
						<Input id="sisrute-bp" bind:value={form.blood_pressure} placeholder="120/80" />
					</Field>
					<Field label="Nadi" id="sisrute-pulse">
						<Input id="sisrute-pulse" bind:value={form.pulse} />
					</Field>
					<Field label="Suhu" id="sisrute-temp">
						<Input id="sisrute-temp" bind:value={form.temperature} />
					</Field>
					<Field label="Pernapasan" id="sisrute-resp">
						<Input id="sisrute-resp" bind:value={form.respiration} />
					</Field>
				</div>
				<div class="grid gap-3 sm:grid-cols-3">
					<Field label="Nyeri" id="sisrute-pain">
						<Select id="sisrute-pain" bind:value={pain}>
							<option value="0">Tidak nyeri</option>
							<option value="1">Ringan</option>
							<option value="2">Sedang</option>
							<option value="3">Berat</option>
						</Select>
					</Field>
					<Field label="Keadaan umum" id="sisrute-general">
						<Input id="sisrute-general" bind:value={form.general_condition} />
					</Field>
					<Field label="Alergi (opsional)" id="sisrute-allergy">
						<Input id="sisrute-allergy" bind:value={form.allergy} />
					</Field>
				</div>
				<label class="flex items-center gap-2 text-sm">
					<Checkbox bind:checked={conscious} /> Pasien sadar
				</label>
				<div class="grid gap-3 sm:grid-cols-3">
					<Field label="Hasil laboratorium (opsional)" id="sisrute-lab">
						<Textarea id="sisrute-lab" rows={3} bind:value={form.laboratory} />
					</Field>
					<Field label="Hasil radiologi (opsional)" id="sisrute-rad">
						<Textarea id="sisrute-rad" rows={3} bind:value={form.radiology} />
					</Field>
					<Field label="Terapi atau tindakan (opsional)" id="sisrute-treatment">
						<Textarea id="sisrute-treatment" rows={3} bind:value={form.treatment} />
					</Field>
				</div>
			</div>

			<div class="grid gap-3 sm:grid-cols-2">
				<Field label="Dokter yang merujuk" id="sisrute-doctor">
					<Input id="sisrute-doctor" bind:value={form.doctor_name} />
				</Field>
				<Field label="NIK dokter" id="sisrute-doctor-nik">
					<Input id="sisrute-doctor-nik" inputmode="numeric" bind:value={form.doctor_nik} />
				</Field>
				<Field label="Petugas" id="sisrute-officer">
					<Input id="sisrute-officer" bind:value={form.officer_name} />
				</Field>
				<Field label="NIK petugas" id="sisrute-officer-nik">
					<Input id="sisrute-officer-nik" inputmode="numeric" bind:value={form.officer_nik} />
				</Field>
			</div>
			<FormActions label="Kirim" loading={busy} oncancel={onclose} />
		</form>
	{/if}
</Dialog>
