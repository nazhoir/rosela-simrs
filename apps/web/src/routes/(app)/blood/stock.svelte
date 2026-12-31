<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- The bags in stock by component and group, and those that left it. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, formatRupiah, t } from '@rosela/i18n';
	import { Badge, Button, Card, DataTable, Field, Input, Select, Table } from '@rosela/ui';
	import { api } from '#lib/api.js';
	import FormError from '#lib/components/form-error.svelte';
	import ReasonDialog from '#lib/components/reason-dialog.svelte';
	import { formatDate, monthStart, today } from '#lib/format.js';
	import { session } from '#lib/session.svelte.js';
	import { groups, groupText, inDays } from './blood.js';
	import ReceiveDialog from './receive-dialog.svelte';

	const facility_id = session.facilityId!;
	const manages = session.can('blood.bank.manage');
	const statuses = ['available', 'issued', 'discarded'] as const;
	let status = $state<Schemas['BagStatus']>('available');
	let from = $state(monthStart());
	let to = $state(today());
	let rows = $state<Schemas['BloodBag'][]>([]);
	let component = $state('');
	let failure = $state<string | null>(null);
	let receiving = $state(false);
	let discarding = $state<Schemas['BloodBag'] | null>(null);

	async function load() {
		const { data, error } = await api.GET('/api/v1/facilities/{facility_id}/blood/bags', {
			params: {
				path: { facility_id },
				query: status === 'available' ? { status } : { status, from, to }
			}
		});
		rows = data?.items ?? [];
		failure = data ? null : errorText(error);
	}
	$effect(() => {
		void load();
	});

	const names = $derived([...new Set(rows.map((b) => b.component))].sort());
	const shown = $derived(rows.filter((b) => !component || b.component === component));
	/** Bags that can still be given, by component and group. */
	const summary = $derived(
		names.map((id) => {
			const own = rows.filter((b) => b.component === id && !b.expired);
			return {
				id,
				total: own.length,
				counts: groups.map((g) => own.filter((b) => b.blood_group === g).length)
			};
		})
	);
	const soon = inDays(3);

	async function discard(reason: string) {
		const { error } = await api.POST(
			'/api/v1/facilities/{facility_id}/blood/bags/{bag_id}/discard',
			{ params: { path: { facility_id, bag_id: discarding!.id } }, body: { reason } }
		);
		if (error) return errorText(error);
		await load();
		return null;
	}
</script>

<FormError message={failure} />
{#if status === 'available'}
	<Card title="Kantong siap pakai">
		<DataTable
			columns={['Komponen', ...groups.map((g) => t(`blood.group.${g}`)), 'Jumlah']}
			rows={summary}
			empty="Tidak ada darah di stok."
		>
			{#snippet row(s)}
				<Table.Cell class="px-3 py-2 font-medium">{s.id}</Table.Cell>
				{#each s.counts as n, i (i)}
					<Table.Cell class="px-3 py-2 tabular-nums">{n}</Table.Cell>
				{/each}
				<Table.Cell class="px-3 py-2 font-semibold tabular-nums">{s.total}</Table.Cell>
			{/snippet}
		</DataTable>
	</Card>
{/if}
<Card>
	<div class="mb-3 flex flex-wrap items-end gap-3">
		<Field label="Status" id="status">
			<Select id="status" bind:value={status}>
				{#each statuses as s (s)}<option value={s}>{t(`blood.bag.${s}`)}</option>{/each}
			</Select>
		</Field>
		<Field label="Komponen" id="component">
			<Select id="component" bind:value={component}>
				<option value="">Semua</option>
				{#each names as n (n)}<option value={n}>{n}</option>{/each}
			</Select>
		</Field>
		{#if status !== 'available'}
			<Field label="Diambil dari" id="from">
				<Input id="from" type="date" bind:value={from} />
			</Field>
			<Field label="Sampai" id="to"><Input id="to" type="date" bind:value={to} /></Field>
		{/if}
		{#if manages}
			<Button class="ml-auto" onclick={() => (receiving = true)}>Terima dari luar</Button>
		{/if}
	</div>
	<DataTable
		columns={['No. kantong', 'Komponen', 'Golongan', 'Diambil', 'Kedaluwarsa', 'Harga', '']}
		rows={shown}
		empty="Tidak ada kantong."
	>
		{#snippet row(b)}
			<Table.Cell class="px-3 py-2 font-medium">
				{b.number}
				{#if b.source}<p class="text-xs text-muted-foreground">{b.source}</p>{/if}
			</Table.Cell>
			<Table.Cell class="px-3 py-2">{b.component}</Table.Cell>
			<Table.Cell class="px-3 py-2 font-semibold">{groupText(b)}</Table.Cell>
			<Table.Cell class="px-3 py-2">{formatDate(b.collected_on)}</Table.Cell>
			<Table.Cell class="px-3 py-2">
				{formatDate(b.expires_on)}
				{#if b.status === 'available' && b.expired}
					<Badge tone="danger">Kedaluwarsa</Badge>
				{:else if b.status === 'available' && b.expires_on <= soon}
					<Badge tone="primary">Segera pakai</Badge>
				{/if}
				{#if b.discard_reason}
					<p class="text-xs text-muted-foreground">{b.discard_reason}</p>
				{/if}
			</Table.Cell>
			<Table.Cell class="px-3 py-2 tabular-nums">{formatRupiah(b.price)}</Table.Cell>
			<Table.Cell class="px-3 py-2 text-right">
				{#if manages && b.status === 'available'}
					<Button size="sm" variant="ghost" onclick={() => (discarding = b)}>Musnahkan</Button>
				{/if}
			</Table.Cell>
		{/snippet}
	</DataTable>
</Card>

{#if receiving}
	<ReceiveDialog onclose={() => (receiving = false)} saved={load} />
{/if}
{#if discarding}
	<ReasonDialog
		title="Musnahkan kantong"
		description={`${discarding.component} ${groupText(discarding)}, nomor ${discarding.number}.`}
		label="Musnahkan"
		act={discard}
		onclose={() => (discarding = null)}
	/>
{/if}
