<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Records a referral: the letter a patient came with, or the facility a
     patient goes to. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, t } from '@rosela/i18n';
	import { Dialog, Field, Input, Select, Textarea } from '@rosela/ui';
	import { api } from '#lib/api.js';
	import FormActions from '#lib/components/form-actions.svelte';
	import { given } from '#lib/forms.js';
	import { today } from '#lib/format.js';
	import { session } from '#lib/session.svelte.js';

	let {
		visitId,
		direction,
		patientName,
		diagnosis = '',
		onclose,
		onsaved
	}: {
		visitId: string;
		direction: Schemas['ReferralDirection'];
		patientName?: string;
		/** Filled in for a start, such as the primary diagnosis. */
		diagnosis?: string;
		onclose: () => void;
		onsaved: (r: Schemas['PatientReferral']) => void;
	} = $props();

	const facility_id = session.facilityId!;
	const kinds = ['surgical', 'non_surgical', 'obstetric', 'child', 'other'] as const;
	const transports = ['own', 'our_ambulance', 'other_ambulance'] as const;
	// svelte-ignore state_referenced_locally
	let form = $state({
		number: '',
		referred_on: today(),
		other_facility: '',
		other_address: '',
		other_doctor: '',
		kind: 'non_surgical' as Schemas['ReferralKind'],
		diagnosis,
		reason: '',
		transport: '' as Schemas['Transport'] | ''
	});
	let failure = $state<string | null>(null);
	let busy = $state(false);
	const incoming = $derived(direction === 'in');

	async function save(e: SubmitEvent) {
		e.preventDefault();
		busy = true;
		const { data, error } = await api.POST(
			'/api/v1/facilities/{facility_id}/visits/{visit_id}/referrals',
			{
				params: { path: { facility_id, visit_id: visitId } },
				body: {
					direction,
					number: incoming ? given(form.number) : undefined,
					referred_on: form.referred_on || undefined,
					other_facility: form.other_facility,
					other_address: given(form.other_address),
					other_doctor: given(form.other_doctor),
					kind: form.kind,
					diagnosis: form.diagnosis,
					reason: given(form.reason),
					transport: form.transport || undefined
				}
			}
		);
		busy = false;
		if (data) onsaved(data);
		else failure = errorText(error);
	}
</script>

<Dialog
	open
	title={incoming ? 'Catat rujukan masuk' : 'Catat rujukan keluar'}
	description={patientName}
	size="lg"
	error={failure}
	{onclose}
>
	<form class="grid gap-4" onsubmit={save}>
		<div class="grid gap-3 sm:grid-cols-2">
			<Field label={incoming ? 'Dirujuk dari' : 'Dirujuk ke'} id="other_facility">
				<Input id="other_facility" maxlength={200} bind:value={form.other_facility} />
			</Field>
			<Field label="Alamat (opsional)" id="other_address">
				<Input id="other_address" maxlength={300} bind:value={form.other_address} />
			</Field>
			<Field
				label={incoming ? 'Dokter perujuk (opsional)' : 'Dokter yang dituju (opsional)'}
				id="other_doctor"
			>
				<Input id="other_doctor" maxlength={200} bind:value={form.other_doctor} />
			</Field>
			{#if incoming}
				<Field label="Nomor surat rujukan (opsional)" id="number">
					<Input id="number" maxlength={100} bind:value={form.number} />
				</Field>
			{/if}
			<Field label="Tanggal rujukan" id="referred_on">
				<Input id="referred_on" type="date" max={today()} bind:value={form.referred_on} />
			</Field>
			<Field label="Jenis" id="referral-kind">
				<Select id="referral-kind" bind:value={form.kind}>
					{#each kinds as k (k)}<option value={k}>{t(`visit.referral.kind.${k}`)}</option>{/each}
				</Select>
			</Field>
			<Field label="Kendaraan (opsional)" id="transport">
				<Select id="transport" bind:value={form.transport}>
					<option value="">Tidak dicatat</option>
					{#each transports as k (k)}
						<option value={k}>{t(`visit.referral.transport.${k}`)}</option>
					{/each}
				</Select>
			</Field>
		</div>
		<Field label="Diagnosis" id="referral-diagnosis">
			<Input id="referral-diagnosis" maxlength={500} bind:value={form.diagnosis} />
		</Field>
		<Field
			label={incoming
				? 'Keterangan (opsional)'
				: 'Alasan dan tindakan yang sudah diberikan (opsional)'}
			id="referral-reason"
		>
			<Textarea id="referral-reason" rows={2} maxlength={1000} bind:value={form.reason} />
		</Field>
		<FormActions
			loading={busy}
			disabled={!form.other_facility.trim() || !form.diagnosis.trim()}
			oncancel={onclose}
		/>
	</form>
</Dialog>
