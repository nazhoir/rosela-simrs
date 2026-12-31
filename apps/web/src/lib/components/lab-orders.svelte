<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Laboratory on the examination page: order tests for this visit and read
     the results once the laboratory has validated them. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, formatDateTime, t } from '@rosela/i18n';
	import { Badge, Button, Card, Checkbox, FieldLegend, FieldSet, Table } from '@rosela/ui';
	import { toggle } from '#lib/forms.js';
	import { api } from '#lib/api.js';
	import FormError from '#lib/components/form-error.svelte';
	import OrderDialog from '#lib/components/order-dialog.svelte';
	import { emptyOrder, flagTone } from '#lib/orders.js';
	import { session } from '#lib/session.svelte.js';

	let { visitId, open }: { visitId: string; open: boolean } = $props();
	const facility_id = session.facilityId!;
	const canOrder = session.can('lab.order.create');
	let tests = $state<Schemas['LabTest'][]>([]);
	let panels = $state<Schemas['LabPanel'][]>([]);
	let chosenPanels = $state<string[]>([]);
	let orders = $state<Schemas['LabOrder'][]>([]);
	let draft = $state(emptyOrder());
	let failure = $state<string | null>(null);
	let busy = $state(false);
	let ordering = $state(false);
	function start() {
		failure = null;
		draft = emptyOrder();
		chosenPanels = [];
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
		if (!canOrder) return;
		const params = { path: { facility_id } };
		api
			.GET('/api/v1/facilities/{facility_id}/lab/tests', { params })
			.then(({ data }) => (tests = data?.items ?? []));
		api
			.GET('/api/v1/facilities/{facility_id}/lab/panels', { params })
			.then(({ data }) => (panels = data?.items ?? []));
	});

	async function order(e: SubmitEvent) {
		e.preventDefault();
		busy = true;
		const { error } = await api.POST(
			'/api/v1/facilities/{facility_id}/visits/{visit_id}/lab-orders',
			{
				params: { path: { facility_id, visit_id: visitId } },
				body: {
					test_ids: draft.chosen,
					panel_ids: chosenPanels,
					priority: draft.priority,
					clinical_note: draft.note || undefined
				}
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
				<Table.Root class="w-full text-left text-xs">
					<Table.Body>
						{#each o.items as i (i.id)}
							<Table.Row class="align-top">
								<Table.Cell class="py-0.5 pe-2">{i.test_name}</Table.Cell>
								<Table.Cell class="py-0.5 pe-2 tabular-nums">
									{#if i.result}
										<Badge tone={flagTone(i.result.flag)}>
											{i.result.value_numeric ?? i.result.value_text}
											{i.unit ?? ''}
											{i.result.flag === 'normal' ? '' : `(${t(`lab.flag.${i.result.flag}`)})`}
										</Badge>
										{#if i.result.note}<span class="block">{i.result.note}</span>{/if}
									{:else}-{/if}
								</Table.Cell>
								<Table.Cell class="py-0.5 text-muted-foreground">{i.reference ?? ''}</Table.Cell>
							</Table.Row>
						{/each}
					</Table.Body>
				</Table.Root>
				{#if o.conclusion}<p class="text-xs">Kesan: {o.conclusion}</p>{/if}
				{#if o.suggestion}<p class="text-xs">Saran: {o.suggestion}</p>{/if}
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

<OrderDialog
	bind:open={ordering}
	bind:order={draft}
	title="Permintaan laboratorium"
	id="lab-orders"
	size="lg"
	error={failure}
	{busy}
	ready={chosenPanels.length > 0}
	onsubmit={order}
	onclose={() => (failure = null)}
>
	{#if panels.length > 0}
		<FieldSet class="grid gap-1 sm:grid-cols-2">
			<FieldLegend class="mb-1 text-xs font-semibold text-muted-foreground">Paket</FieldLegend>
			{#each panels as panel (panel.id)}
				<label class="flex items-center gap-2 text-sm">
					<Checkbox
						checked={chosenPanels.includes(panel.id)}
						onCheckedChange={(c) => (chosenPanels = toggle(chosenPanels, panel.id, c))}
					/>
					{panel.name}
				</label>
			{/each}
		</FieldSet>
	{/if}
	{#each sections as section (section)}
		<FieldSet class="grid gap-1 sm:grid-cols-2">
			<FieldLegend class="mb-1 text-xs font-semibold text-muted-foreground">{section}</FieldLegend>
			{#each tests.filter((x) => x.section === section) as test (test.id)}
				<label class="flex items-center gap-2 text-sm">
					<Checkbox
						checked={draft.chosen.includes(test.id)}
						onCheckedChange={(c) => (draft.chosen = toggle(draft.chosen, test.id, c))}
					/>
					{test.name}
				</label>
			{/each}
		</FieldSet>
	{/each}
</OrderDialog>
