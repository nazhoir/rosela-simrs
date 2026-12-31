<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- One quality or safety record, and what was done about an incident. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, formatDateTime, t } from '@rosela/i18n';
	import { Alert, Button, Card, Checkbox, Dialog, Field, Input, Textarea } from '@rosela/ui';
	import { page } from '$app/state';
	import { api } from '#lib/api.js';
	import { answerText } from '#lib/clinical-forms.js';
	import ClinicalFormResult from '#lib/components/clinical-form-result.svelte';
	import ClinicalFormSources from '#lib/components/clinical-form-sources.svelte';
	import FormActions from '#lib/components/form-actions.svelte';
	import FormError from '#lib/components/form-error.svelte';
	import { formatDate } from '#lib/format.js';
	import { session } from '#lib/session.svelte.js';

	const facility_id = session.facilityId!;
	const record_id = $derived(page.params.recordId!);
	let record = $state<Schemas['QualityRecord'] | null>(null);
	let note = $state('');
	let close = $state(false);
	let voiding = $state(false);
	let reason = $state('');
	let failure = $state<string | null>(null);
	let busy = $state(false);

	function took(result: { data?: Schemas['QualityRecord']; error?: unknown }): boolean {
		busy = false;
		failure = result.data ? null : errorText(result.error);
		if (result.data) record = result.data;
		return !!result.data;
	}
	$effect(() => {
		api
			.GET('/api/v1/facilities/{facility_id}/quality/records/{record_id}', {
				params: { path: { facility_id, record_id } }
			})
			.then(took);
	});

	async function followUp(e: SubmitEvent) {
		e.preventDefault();
		busy = true;
		const done = await api.POST(
			'/api/v1/facilities/{facility_id}/quality/records/{record_id}/follow-ups',
			{ params: { path: { facility_id, record_id } }, body: { note, close } }
		);
		if (took(done)) note = '';
	}

	async function markVoid(e: SubmitEvent) {
		e.preventDefault();
		busy = true;
		const done = await api.POST(
			'/api/v1/facilities/{facility_id}/quality/records/{record_id}/void',
			{ params: { path: { facility_id, record_id } }, body: { reason } }
		);
		if (took(done)) voiding = false;
	}

	const sections = $derived(
		(record?.definition.sections ?? [])
			.map((s) => ({
				title: s.title,
				rows: s.items
					.map((i) => ({ id: i.id, label: i.label, text: answerText(i, record?.answers[i.id]) }))
					.filter((r) => r.text !== '')
			}))
			.filter((s) => s.rows.length > 0)
	);
</script>

<FormError message={voiding ? null : failure} />
{#if record}
	<div class="flex flex-wrap items-start justify-between gap-3">
		<div class="grid gap-1">
			<p class="hidden text-sm font-semibold print:block">
				{session.facility?.facility.name ?? ''}
			</p>
			<h1 class="text-2xl font-extrabold">{record.title}</h1>
			<p class="text-sm text-muted-foreground">
				{formatDate(record.occurred_on)}{record.unit_name ? ` · ${record.unit_name}` : ''} ·
				{t(`quality.status.${record.status}`)}
			</p>
			{#if record.patient_name}
				<p class="text-sm">Pasien: {record.patient_name} · No. RM {record.mrn}</p>
			{/if}
		</div>
		<div class="flex flex-wrap gap-2 print:hidden">
			{#if record.voidable}
				<Button
					variant="outline"
					onclick={() => {
						failure = null;
						reason = '';
						voiding = true;
					}}
				>
					Batalkan
				</Button>
			{/if}
			<Button variant="outline" onclick={() => window.print()}>Cetak</Button>
		</div>
	</div>
	{#if record.status === 'voided'}
		<Alert tone="danger">
			Dibatalkan oleh {record.voided_by_name}, {record.voided_at
				? formatDateTime(record.voided_at)
				: ''}. Alasan: {record.void_reason}
		</Alert>
	{/if}
	{#if record.result.conclusion || record.result.scores.length || record.result.alerts.length}
		<Card title="Hasil"><ClinicalFormResult result={record.result} /></Card>
	{/if}
	{#each sections as s (s.title)}
		<Card title={s.title} class="break-inside-avoid">
			<dl class="grid gap-2 text-sm">
				{#each s.rows as row (row.id)}
					<div class="flex flex-wrap justify-between gap-x-6 gap-y-0.5 border-b pb-2 last:border-0">
						<dt class="max-w-prose text-muted-foreground">{row.label}</dt>
						<dd class="font-medium whitespace-pre-line">{row.text}</dd>
					</div>
				{/each}
			</dl>
		</Card>
	{/each}
	<p class="text-sm">Dicatat oleh {record.author_name} · {formatDateTime(record.created_at)}</p>

	{#if record.category === 'incident'}
		<Card title="Tindak lanjut" contentClass="grid gap-4">
			<ul class="grid gap-3 text-sm">
				{#each record.follow_ups as f (f.created_at)}
					<li class="border-b pb-3 last:border-0">
						<p class="whitespace-pre-line">{f.note}</p>
						<p class="text-xs text-muted-foreground">
							{f.author_name} · {formatDateTime(f.created_at)}
						</p>
					</li>
				{:else}
					<li class="text-muted-foreground">Belum ada tindak lanjut.</li>
				{/each}
			</ul>
			{#if record.status === 'open' && session.can('quality.record.manage')}
				<form class="grid gap-3 print:hidden" onsubmit={followUp}>
					<Field label="Temuan dan tindakan" id="note">
						<Textarea id="note" rows={3} bind:value={note} required />
					</Field>
					<label class="flex items-center gap-2 text-sm">
						<Checkbox bind:checked={close} />
						Tutup laporan ini
					</label>
					<div><Button type="submit" loading={busy}>Simpan tindak lanjut</Button></div>
				</form>
			{/if}
		</Card>
	{/if}
	{#if record.definition.sources.length}
		<ClinicalFormSources definition={record.definition} />
	{/if}

	<Dialog
		bind:open={voiding}
		title="Batalkan catatan"
		description="Catatan yang salah tetap bisa dibaca, tetapi tidak lagi dihitung."
		error={failure}
		size="sm"
	>
		<form class="grid gap-4" onsubmit={markVoid}>
			<Field label="Alasan" id="void-reason">
				<Input id="void-reason" bind:value={reason} required />
			</Field>
			<FormActions label="Batalkan catatan" loading={busy} oncancel={() => (voiding = false)} />
		</form>
	</Dialog>
{:else if !failure}
	<p class="text-muted-foreground">Memuat…</p>
{/if}
