<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Laboratory on the examination page: order tests for this visit and read
     the results once the laboratory has validated them. -->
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
	const canOrder = session.can('lab.order.create');
	let tests = $state<Schemas['LabTest'][]>([]);
	let orders = $state<Schemas['LabOrder'][]>([]);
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
	const sections = $derived([...new Set(tests.map((x) => x.section))]);

	async function load() {
		const res = await api.GET('/api/v1/facilities/{facility_id}/visits/{visit_id}/lab-orders', {
			params: { path: { facility_id, visit_id: visitId } }
		});
		orders = res.data?.items ?? [];
	}
	$effect(() => {
		void visitId;
		load();
		if (canOrder)
			api
				.GET('/api/v1/facilities/{facility_id}/lab/tests', { params: { path: { facility_id } } })
				.then(({ data }) => (tests = data?.items ?? []));
	});

	async function order(e: SubmitEvent) {
		e.preventDefault();
		busy = true;
		const { error } = await api.POST(
			'/api/v1/facilities/{facility_id}/visits/{visit_id}/lab-orders',
			{
				params: { path: { facility_id, visit_id: visitId } },
				body: { test_ids: chosen, priority, clinical_note: note || undefined }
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

	function tone(flag: string): 'neutral' | 'danger' | 'primary' {
		if (flag.startsWith('critical')) return 'danger';
		return flag === 'normal' ? 'neutral' : 'primary';
	}
</script>

<Card title="Laboratorium" description="Hasil tampil setelah divalidasi laboratorium.">
	<FormError message={ordering ? null : failure} />
	{#if canOrder && open && tests.length > 0}
		<Button class="mb-4" size="sm" variant="outline" onclick={start}>
			Minta pemeriksaan laboratorium
		</Button>
	{/if}
	<ul class="grid gap-3 text-sm">
		{#each orders as o (o.entry.id)}
			<li class="grid gap-1.5 rounded-lg border p-3">
				<p class="flex flex-wrap items-center justify-between gap-2">
					<span class="font-mono text-xs">{o.entry.number}</span>
					<Badge tone={o.entry.status === 'validated' ? 'success' : 'neutral'}>
						{t(`lab.status.${o.entry.status}`)}
					</Badge>
				</p>
				{#if o.has_critical}
					<p class="rounded-md bg-destructive/10 px-2 py-1 text-xs font-semibold text-destructive">
						Ada nilai kritis. Segera tindak lanjuti.
					</p>
				{/if}
				<table class="w-full text-left text-xs">
					<tbody>
						{#each o.items as i (i.id)}
							<tr class="align-top">
								<td class="py-0.5 pe-2">{i.test_name}</td>
								<td class="py-0.5 pe-2 tabular-nums">
									{#if i.result}
										<Badge tone={tone(i.result.flag)}>
											{i.result.value_numeric ?? i.result.value_text}
											{i.unit ?? ''}
											{i.result.flag === 'normal' ? '' : `(${t(`lab.flag.${i.result.flag}`)})`}
										</Badge>
										{#if i.result.note}<span class="block">{i.result.note}</span>{/if}
									{:else}-{/if}
								</td>
								<td class="py-0.5 text-muted-foreground">{i.reference ?? ''}</td>
							</tr>
						{/each}
					</tbody>
				</table>
				{#if o.conclusion}<p class="text-xs">Kesimpulan: {o.conclusion}</p>{/if}
				{#if o.validated_at}
					<p class="text-xs text-muted-foreground">
						Divalidasi {o.validated_by_name} · {formatDateTime(o.validated_at)}
					</p>
				{/if}
			</li>
		{:else}
			<li class="text-muted-foreground">Belum ada permintaan laboratorium.</li>
		{/each}
	</ul>
</Card>

<Dialog
	bind:open={ordering}
	title="Permintaan laboratorium"
	size="lg"
	error={failure}
	onclose={() => (failure = null)}
>
	<form class="grid gap-4" onsubmit={order}>
		{#each sections as section (section)}
			<fieldset class="grid gap-1 sm:grid-cols-2">
				<legend class="mb-1 text-xs font-semibold text-muted-foreground">{section}</legend>
				{#each tests.filter((x) => x.section === section) as test (test.id)}
					<label class="flex items-center gap-2 text-sm">
						<input type="checkbox" value={test.id} bind:group={chosen} />
						{test.name}
					</label>
				{/each}
			</fieldset>
		{/each}
		<Field label="Prioritas" id="lab-orders-priority">
			<Select id="lab-orders-priority" bind:value={priority}>
				<option value="routine">{t('lab.priority.routine')}</option>
				<option value="urgent">{t('lab.priority.urgent')}</option>
			</Select>
		</Field>
		<Field label="Informasi klinis (opsional)" id="lab-orders-note">
			<Textarea id="lab-orders-note" bind:value={note} rows={2} />
		</Field>
		<FormActions
			label="Kirim permintaan"
			loading={busy}
			disabled={chosen.length === 0}
			oncancel={() => (ordering = false)}
		/>
	</form>
</Dialog>
