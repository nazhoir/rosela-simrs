<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Consultations of a visit: a doctor asks another, or a nurse reports to a
     doctor in the SBAR form. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, t } from '@rosela/i18n';
	import { Button, Card, Checkbox, Dialog, Field, Label, Select, Textarea } from '@rosela/ui';
	import { api } from '#lib/api.js';
	import ConsultationView from '#lib/components/consultation-view.svelte';
	import FormActions from '#lib/components/form-actions.svelte';
	import FormError from '#lib/components/form-error.svelte';
	import { given } from '#lib/forms.js';
	import { activeDoctors } from '#lib/reference.js';
	import { session } from '#lib/session.svelte.js';

	let { visitId, editable }: { visitId: string; editable: boolean } = $props();
	const facility_id = session.facilityId!;
	const canAsk = session.can('emr.consultation.request');
	const purposes = ['opinion', 'evaluation', 'joint_care', 'take_over', 'perioperative'] as const;
	const empty = {
		purpose: 'opinion' as Schemas['ConsultationPurpose'],
		practitioner_id: '',
		urgent: false,
		question: '',
		background: '',
		assessment: '',
		recommendation: ''
	};
	let items = $state<Schemas['Consultation'][]>([]);
	let doctors = $state<Schemas['Employee'][]>([]);
	let kind = $state<Schemas['ConsultationKind'] | null>(null);
	let form = $state({ ...empty });
	let failure = $state<string | null>(null);
	let busy = $state(false);

	const labels = $derived(
		kind === 'nursing'
			? {
					question: 'Situation: yang terjadi sekarang',
					background: 'Background: latar belakang',
					assessment: 'Assessment: penilaian Anda',
					recommendation: 'Recommendation: yang diharapkan'
				}
			: {
					question: 'Pertanyaan',
					background: 'Riwayat dan pemeriksaan (opsional)',
					assessment: 'Diagnosis kerja (opsional)',
					recommendation: 'Terapi yang sudah diberikan (opsional)'
				}
	);

	async function load() {
		const { data, error } = await api.GET(
			'/api/v1/facilities/{facility_id}/visits/{visit_id}/consultations',
			{ params: { path: { facility_id, visit_id: visitId } } }
		);
		failure = error ? errorText(error) : null;
		if (data) items = data.items;
	}
	$effect(() => {
		void visitId;
		void load();
	});

	async function start(k: Schemas['ConsultationKind']) {
		form = { ...empty };
		failure = null;
		kind = k;
		if (!doctors.length) doctors = await activeDoctors(facility_id);
	}

	async function save(e: SubmitEvent) {
		e.preventDefault();
		if (!kind) return;
		busy = true;
		const { error } = await api.POST(
			'/api/v1/facilities/{facility_id}/visits/{visit_id}/consultations',
			{
				params: { path: { facility_id, visit_id: visitId } },
				body: {
					kind,
					purpose: kind === 'medical' ? form.purpose : undefined,
					practitioner_id: form.practitioner_id,
					urgent: form.urgent,
					question: form.question,
					background: given(form.background),
					assessment: given(form.assessment),
					recommendation: given(form.recommendation)
				}
			}
		);
		busy = false;
		if (error) failure = errorText(error);
		else {
			kind = null;
			await load();
		}
	}
</script>

{#if items.length > 0 || (canAsk && editable)}
	<Card title="Konsultasi" contentClass="grid gap-3">
		<FormError message={kind ? null : failure} />
		{#each items as k (k.id)}
			<ConsultationView item={k} onchange={load} />
		{/each}
		{#if canAsk && editable}
			<div class="flex flex-wrap gap-2">
				<Button size="sm" variant="outline" onclick={() => start('medical')}>
					Minta konsultasi dokter
				</Button>
				<Button size="sm" variant="outline" onclick={() => start('nursing')}>
					Lapor ke dokter (SBAR)
				</Button>
			</div>
		{/if}
	</Card>
{/if}

<Dialog
	open={kind !== null}
	title={kind === 'nursing' ? 'Lapor ke dokter (SBAR)' : 'Minta konsultasi dokter'}
	size="lg"
	error={failure}
	onclose={() => (kind = null)}
>
	<form class="grid gap-4" onsubmit={save}>
		<div class="grid gap-3 sm:grid-cols-2">
			<Field label="Dokter" id="consult-doctor">
				<Select id="consult-doctor" bind:value={form.practitioner_id}>
					<option value="">Pilih dokter</option>
					{#each doctors as d (d.id)}<option value={d.id}>{d.full_name}</option>{/each}
				</Select>
			</Field>
			{#if kind === 'medical'}
				<Field label="Tujuan" id="consult-purpose">
					<Select id="consult-purpose" bind:value={form.purpose}>
						{#each purposes as p (p)}
							<option value={p}>{t(`emr.consultation.purpose.${p}`)}</option>
						{/each}
					</Select>
				</Field>
			{/if}
		</div>
		<Label class="font-normal">
			<Checkbox bind:checked={form.urgent} /> Segera, pasien menunggu jawaban
		</Label>
		{#each ['question', 'background', 'assessment', 'recommendation'] as const as key (key)}
			<Field label={labels[key]} id="consult-{key}">
				<Textarea
					id="consult-{key}"
					rows={key === 'question' ? 3 : 2}
					maxlength={4000}
					bind:value={form[key]}
				/>
			</Field>
		{/each}
		<FormActions
			label="Kirim"
			loading={busy}
			disabled={!form.practitioner_id || !form.question.trim()}
			oncancel={() => (kind = null)}
		/>
	</form>
</Dialog>
