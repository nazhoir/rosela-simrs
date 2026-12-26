<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Radiology on the examination page: order examinations for this visit,
     read the radiologist's report and open the images in the PACS viewer. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, formatDateTime, t } from '@rosela/i18n';
	import { Badge, Button, Card, Dialog, Field, Select, Textarea } from '@rosela/ui';
	import { api } from '#lib/api.js';
	import FormActions from '#lib/components/form-actions.svelte';
	import FormError from '#lib/components/form-error.svelte';
	import { session } from '#lib/session.svelte.js';

	let { visitId, open }: { visitId: string; open: boolean } = $props();
	const facility_id = session.facilityId!;
	const canOrder = session.can('radiology.order.create');
	let exams = $state<Schemas['RadiologyExam'][]>([]);
	let orders = $state<Schemas['RadiologyOrder'][]>([]);
	let chosen = $state<string[]>([]);
	let priority = $state<'routine' | 'urgent'>('routine');
	let note = $state('');
	let failure = $state<string | null>(null);
	let busy = $state(false);
	let ordering = $state(false);
	function start() {
		failure = null;
		chosen = [];
		priority = 'routine';
		note = '';
		ordering = true;
	}

	async function load() {
		const res = await api.GET(
			'/api/v1/facilities/{facility_id}/visits/{visit_id}/radiology-orders',
			{ params: { path: { facility_id, visit_id: visitId } } }
		);
		orders = res.data?.items ?? [];
	}
	$effect(() => {
		void visitId;
		load();
		if (canOrder)
			api
				.GET('/api/v1/facilities/{facility_id}/radiology/exams', {
					params: { path: { facility_id } }
				})
				.then(({ data }) => (exams = data?.items ?? []));
	});

	async function order(e: SubmitEvent) {
		e.preventDefault();
		busy = true;
		const { error } = await api.POST(
			'/api/v1/facilities/{facility_id}/visits/{visit_id}/radiology-orders',
			{
				params: { path: { facility_id, visit_id: visitId } },
				body: { exam_ids: chosen, priority, clinical_note: note || undefined }
			}
		);
		busy = false;
		if (error) failure = errorText(error);
		else {
			failure = null;
			ordering = false;
			await load();
		}
	}
</script>

<Card title="Radiologi" description="Ekspertise tampil setelah dokter radiologi menulisnya.">
	<FormError message={ordering ? null : failure} />
	{#if canOrder && open && exams.length > 0}
		<Button class="mb-4" size="sm" variant="outline" onclick={start}>
			Minta pemeriksaan radiologi
		</Button>
	{/if}
	<ul class="grid gap-3 text-sm">
		{#each orders as o (o.id)}
			<li class="grid gap-1.5 rounded-lg border p-3">
				<p class="flex flex-wrap items-center justify-between gap-2">
					<span class="font-medium">{o.exam_name}</span>
					<Badge tone={o.status === 'reported' ? 'success' : 'neutral'}>
						{t(`radiology.status.${o.status}`)}
					</Badge>
				</p>
				<p class="font-mono text-xs text-muted-foreground">{o.number}</p>
				{#if o.report}
					<p class="text-xs whitespace-pre-line">{o.report.findings}</p>
					<p class="text-xs"><strong>Kesan:</strong> {o.report.impression}</p>
					<p class="text-xs text-muted-foreground">
						{o.report.reporter_name} · {formatDateTime(o.report.reported_at)}
						{o.report.addendum_reason ? ` · Adendum: ${o.report.addendum_reason}` : ''}
					</p>
				{/if}
				{#if o.viewer_link}
					<button
						type="button"
						class="text-xs font-semibold text-primary underline"
						onclick={() => window.open(o.viewer_link!, '_blank', 'noopener,noreferrer')}
					>
						Buka gambar di PACS
					</button>
				{/if}
			</li>
		{:else}
			<li class="text-muted-foreground">Belum ada permintaan radiologi.</li>
		{/each}
	</ul>
</Card>

<Dialog
	bind:open={ordering}
	title="Permintaan radiologi"
	size="lg"
	error={failure}
	onclose={() => (failure = null)}
>
	<form class="grid gap-4" onsubmit={order}>
		<fieldset class="grid gap-1">
			<legend class="sr-only">Pemeriksaan radiologi</legend>
			{#each exams as exam (exam.id)}
				<label class="flex items-center gap-2 text-sm">
					<input type="checkbox" value={exam.id} bind:group={chosen} />
					{exam.name} <span class="text-xs text-muted-foreground">{exam.modality}</span>
				</label>
			{/each}
		</fieldset>
		<Field label="Prioritas" id="radiology-orders-priority">
			<Select id="radiology-orders-priority" bind:value={priority}>
				<option value="routine">{t('lab.priority.routine')}</option>
				<option value="urgent">{t('lab.priority.urgent')}</option>
			</Select>
		</Field>
		<Field label="Informasi klinis (opsional)" id="radiology-orders-note">
			<Textarea id="radiology-orders-note" bind:value={note} rows={2} />
		</Field>
		<FormActions
			label="Kirim permintaan"
			loading={busy}
			disabled={chosen.length === 0}
			oncancel={() => (ordering = false)}
		/>
	</form>
</Dialog>
