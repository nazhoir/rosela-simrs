<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- One clinical form: read and print it, go on with a draft, correct it or
     mark it as entered in error. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, formatDateTime, t } from '@rosela/i18n';
	import { Alert, Button, Card, Dialog, Field, Input } from '@rosela/ui';
	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import { api } from '#lib/api.js';
	import { ageText, answerText, placeOf, toTyped } from '#lib/clinical-forms.js';
	import ClinicalFormEditor from '#lib/components/clinical-form-editor.svelte';
	import ClinicalFormResult from '#lib/components/clinical-form-result.svelte';
	import ClinicalFormSources from '#lib/components/clinical-form-sources.svelte';
	import LetterView from '#lib/components/letter-view.svelte';
	import FormActions from '#lib/components/form-actions.svelte';
	import FormError from '#lib/components/form-error.svelte';
	import { formatDate } from '#lib/format.js';
	import { session } from '#lib/session.svelte.js';

	const facility_id = session.facilityId!;
	const form_id = $derived(page.params.formId!);
	let record = $state<Schemas['FormRecord'] | null>(null);
	let editing = $state(false);
	let voiding = $state(false);
	let reason = $state('');
	let failure = $state<string | null>(null);
	let busy = $state(false);

	$effect(() => {
		editing = false;
		api
			.GET('/api/v1/facilities/{facility_id}/forms/{form_id}', {
				params: { path: { facility_id, form_id } }
			})
			.then(({ data, error }) => {
				record = data ?? null;
				failure = data ? null : errorText(error);
			});
	});

	function saved(next: Schemas['FormRecord']) {
		editing = false;
		// A correction is a new record with its own address.
		if (next.id === form_id) record = next;
		else goto(resolve('/(app)/forms/[formId]', { formId: next.id }));
	}

	async function markVoid(e: SubmitEvent) {
		e.preventDefault();
		busy = true;
		const { data, error } = await api.POST(
			'/api/v1/facilities/{facility_id}/forms/{form_id}/void',
			{ params: { path: { facility_id, form_id } }, body: { reason } }
		);
		busy = false;
		failure = data ? null : errorText(error);
		if (data) {
			record = data;
			voiding = false;
		}
	}

	const r = $derived(record);
	const items = $derived((record?.definition.sections ?? []).flatMap((s) => s.items));
	const sections = $derived(
		(record?.definition.sections ?? []).map((s) => ({
			title: s.title,
			rows: s.items
				.filter((i) => record?.asked.includes(i.id))
				.map((i) => ({ id: i.id, label: i.label, text: answerText(i, record?.answers[i.id]) }))
				// An optional question left open adds nothing to read.
				.filter((r) => r.text !== '' || record?.status === 'draft')
		}))
	);
</script>

{#snippet findings(r: Schemas['FormRecord'])}
	{#if r.result.conclusion || r.result.scores.length || r.result.alerts.length}
		<Card title="Hasil">
			<ClinicalFormResult result={r.result} />
		</Card>
	{/if}
	{#each sections.filter((s) => s.rows.length > 0) as s (s.title)}
		<Card title={s.title} class="break-inside-avoid">
			<dl class="grid gap-2 text-sm">
				{#each s.rows as row (row.id)}
					<div class="flex flex-wrap justify-between gap-x-6 gap-y-0.5 border-b pb-2 last:border-0">
						<dt class="max-w-prose text-muted-foreground">{row.label}</dt>
						<dd class="font-medium whitespace-pre-line">{row.text || '-'}</dd>
					</div>
				{/each}
			</dl>
		</Card>
	{/each}
	<p class="text-sm">
		{r.signed_at ? 'Ditandatangani' : 'Dibuat'}
		{r.author_name}{r.author_profession ? `, ${t(`practitioner.${r.author_profession}`)}` : ''} ·
		{formatDateTime(r.signed_at ?? r.created_at)}
	</p>
{/snippet}

<FormError message={voiding ? null : failure} />
{#if r}
	<div
		class="flex flex-wrap items-start justify-between gap-3 {r.letter.length ? 'print:hidden' : ''}"
	>
		<div class="grid gap-1">
			<p class="hidden text-sm font-semibold print:block">
				{session.facility?.facility.name ?? ''}
			</p>
			<h1 class="text-2xl font-extrabold">{r.title}</h1>
			<p class="text-sm">
				<strong>{r.patient.full_name}</strong> · No. RM {r.patient.mrn} · {t(
					`sex.${r.patient.sex}`
				)} · {ageText(r.age_months)} ({formatDate(r.patient.birth_date)})
			</p>
			<p class="text-sm text-muted-foreground">
				{placeOf(r)}, {formatDate(r.visit_date)} · {t(`form.status.${r.status}`)}
				{#if r.series}· diamati {formatDateTime(r.observed_at)}{/if}
			</p>
		</div>
		{#if !editing}
			<div class="flex flex-wrap gap-2 print:hidden">
				{#if r.editable}
					<Button onclick={() => (editing = true)}>
						{r.status === 'draft' ? 'Lanjutkan mengisi' : 'Koreksi'}
					</Button>
					<Button
						variant="outline"
						onclick={() => {
							failure = null;
							reason = '';
							voiding = true;
						}}
					>
						{r.status === 'draft' ? 'Buang draf' : 'Batalkan'}
					</Button>
				{/if}
				<Button variant="outline" onclick={() => window.print()}>Cetak</Button>
				{#if r.visit_id}
					<Button
						variant="outline"
						href={resolve('/(app)/forms/visit/[visitId]', { visitId: r.visit_id })}
					>
						Formulir kunjungan ini
					</Button>
				{/if}
			</div>
		{/if}
	</div>

	{#if r.status === 'voided'}
		<Alert tone="danger">
			Dibatalkan oleh {r.voided_by_name}, {r.voided_at ? formatDateTime(r.voided_at) : ''}. Alasan: {r.void_reason}
		</Alert>
	{/if}
	{#if r.replaced_by}
		<Alert tone="danger">
			Formulir ini sudah dikoreksi.
			<a class="underline" href={resolve('/(app)/forms/[formId]', { formId: r.replaced_by })}>
				Buka koreksinya
			</a>
		</Alert>
	{/if}
	{#if r.replaces}
		<Alert>
			Koreksi dari
			<a class="underline" href={resolve('/(app)/forms/[formId]', { formId: r.replaces })}>
				formulir sebelumnya
			</a>. Alasan: {r.correction_reason}
		</Alert>
	{/if}

	{#if !r.visit_id}
		<Alert>
			Dipindahkan dari sistem lama (no. {r.old_reference}). Isinya tampil seperti aslinya dan tidak
			bisa diubah.
		</Alert>
	{/if}

	{#if editing && r.visit_id}
		<ClinicalFormEditor
			visitId={r.visit_id}
			definition={r.definition}
			initial={toTyped(items, r.answers)}
			record={r}
			onsaved={saved}
			oncancel={() => (editing = false)}
		/>
	{:else}
		{#if r.letter.length}<LetterView record={r} />{/if}
		{#if !r.letter.length || r.result.alerts.length}{@render findings(r)}{/if}
	{/if}
	{#if r.definition.sources.length}
		<div class={r.letter.length ? 'print:hidden' : ''}>
			<ClinicalFormSources definition={r.definition} />
		</div>
	{/if}
	<Dialog
		bind:open={voiding}
		title={r.status === 'draft' ? 'Buang draf' : 'Batalkan formulir'}
		description={r.status === 'draft'
			? 'Draf tidak bisa dilanjutkan lagi.'
			: 'Formulir yang salah input tetap bisa dibaca, tetapi tidak lagi berlaku.'}
		error={failure}
		size="sm"
	>
		<form class="grid gap-4" onsubmit={markVoid}>
			<Field label="Alasan" id="void-reason">
				<Input id="void-reason" bind:value={reason} required />
			</Field>
			<FormActions
				label={r.status === 'draft' ? 'Buang draf' : 'Batalkan formulir'}
				loading={busy}
				oncancel={() => (voiding = false)}
			/>
		</form>
	</Dialog>
{:else if !failure}
	<p class="text-muted-foreground">Memuat…</p>
{/if}
