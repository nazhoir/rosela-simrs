<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- One consultation: what was asked and what came back, with the buttons to
     answer it or take it back. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, formatDateTime, t } from '@rosela/i18n';
	import { Badge, Button, Dialog, Field, Input, Textarea } from '@rosela/ui';
	import { api } from '#lib/api.js';
	import FormActions from '#lib/components/form-actions.svelte';
	import ReasonDialog from '#lib/components/reason-dialog.svelte';
	import { given } from '#lib/forms.js';
	import { session } from '#lib/session.svelte.js';

	let {
		item: k,
		onchange
	}: { item: Schemas['Consultation']; onchange: (k: Schemas['Consultation']) => void } = $props();

	const facility_id = session.facilityId!;
	const canAnswer = session.can('emr.consultation.answer');
	const tones = { requested: 'primary', answered: 'success', cancelled: 'neutral' } as const;
	let answering = $state(false);
	let cancelling = $state(false);
	let answer = $state('');
	let diagnosis = $state('');
	let failure = $state<string | null>(null);
	let busy = $state(false);

	const parts = $derived(
		k.kind === 'nursing'
			? [
					['Situation', k.question],
					['Background', k.background],
					['Assessment', k.assessment],
					['Recommendation', k.recommendation]
				]
			: [
					['Pertanyaan', k.question],
					['Riwayat dan pemeriksaan', k.background],
					['Diagnosis kerja', k.assessment],
					['Terapi yang sudah diberikan', k.recommendation]
				]
	);

	async function save(e: SubmitEvent) {
		e.preventDefault();
		busy = true;
		const { data, error } = await api.POST(
			'/api/v1/facilities/{facility_id}/consultations/{consultation_id}/answer',
			{
				params: { path: { facility_id, consultation_id: k.id } },
				body: { answer, diagnosis: given(diagnosis) }
			}
		);
		busy = false;
		if (data) {
			answering = false;
			onchange(data);
		} else failure = errorText(error);
	}

	async function cancel(reason: string) {
		const { data, error } = await api.POST(
			'/api/v1/facilities/{facility_id}/consultations/{consultation_id}/cancel',
			{ params: { path: { facility_id, consultation_id: k.id } }, body: { reason } }
		);
		if (data) onchange(data);
		return error ? errorText(error) : null;
	}
</script>

<article class="grid gap-2 rounded-lg border p-3 text-sm">
	<header class="flex flex-wrap items-start justify-between gap-2">
		<div>
			<p class="font-medium">
				{t(`emr.consultation.kind.${k.kind}`)}
				{#if k.kind === 'medical'}· {t(`emr.consultation.purpose.${k.purpose}`)}{/if}
			</p>
			<p class="text-xs text-muted-foreground">
				{formatDateTime(k.requested_at)} · {k.requested_by_name} ke {k.practitioner_name}
			</p>
		</div>
		<span class="flex gap-1.5">
			{#if k.urgent}<Badge tone="danger">Segera</Badge>{/if}
			<Badge tone={tones[k.status]}>{t(`emr.consultation.status.${k.status}`)}</Badge>
		</span>
	</header>
	<dl class="grid gap-1.5">
		{#each parts.filter(([, text]) => text) as [label, text] (label)}
			<div>
				<dt class="text-xs text-muted-foreground">{label}</dt>
				<dd class="whitespace-pre-wrap">{text}</dd>
			</div>
		{/each}
	</dl>
	{#if k.answer}
		<div class="rounded-md bg-muted p-2.5">
			<p class="text-xs text-muted-foreground">
				Jawaban {k.answered_by_name}, {k.answered_at ? formatDateTime(k.answered_at) : ''}
			</p>
			{#if k.answer_diagnosis}<p class="font-medium">{k.answer_diagnosis}</p>{/if}
			<p class="whitespace-pre-wrap">{k.answer}</p>
		</div>
	{/if}
	{#if k.cancelled_reason}<p class="text-muted-foreground">Alasan: {k.cancelled_reason}</p>{/if}
	{#if k.status === 'requested'}
		<div class="flex flex-wrap gap-2">
			{#if k.is_mine}
				<Button size="sm" variant="ghost" onclick={() => (cancelling = true)}>Batalkan</Button>
			{:else if canAnswer}
				<Button size="sm" onclick={() => (answering = true)}>Jawab</Button>
			{/if}
		</div>
	{/if}
</article>

<Dialog
	bind:open={answering}
	title="Jawab konsultasi {k.patient_name}"
	description="Jawaban masuk rekam medis dan tidak bisa diubah sesudah disimpan."
	size="lg"
	error={failure}
>
	<form class="grid gap-4" onsubmit={save}>
		<Field label="Diagnosis (opsional)" id="answer-diagnosis">
			<Input id="answer-diagnosis" maxlength={500} bind:value={diagnosis} />
		</Field>
		<Field label="Jawaban dan anjuran" id="answer">
			<Textarea id="answer" rows={5} maxlength={4000} bind:value={answer} />
		</Field>
		<FormActions loading={busy} disabled={!answer.trim()} oncancel={() => (answering = false)} />
	</form>
</Dialog>
{#if cancelling}
	<ReasonDialog
		title="Batalkan konsultasi"
		label="Batalkan konsultasi"
		act={cancel}
		onclose={() => (cancelling = false)}
	/>
{/if}
