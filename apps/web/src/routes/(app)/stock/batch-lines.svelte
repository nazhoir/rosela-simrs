<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Picks batches of a store, drug by drug, and how much of each. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { Button, DataTable, Field, Input, Select, Table } from '@rosela/ui';
	import { formatDate } from '#lib/format.js';
	import { session } from '#lib/session.svelte.js';
	import { drugName, lotsOf, pick, type PickLine } from './batches.js';

	let {
		lines = $bindable(),
		store_id,
		drugs,
		label,
		id,
		expired = false
	}: {
		lines: PickLine[];
		store_id: string;
		drugs: Schemas['Drug'][];
		/** What happens to the quantity, such as Dipindahkan. */
		label: string;
		/** Sets the drug field apart from other forms on the page. */
		id: string;
		/** Offers expired batches too. */
		expired?: boolean;
	} = $props();

	const facility_id = session.facilityId!;
	let drug = $state('');
	let lots = $state<Schemas['StockLot'][]>([]);
	$effect(() => {
		if (!store_id || !drug) {
			lots = [];
			return;
		}
		const all = expired;
		lotsOf(facility_id, drug, store_id).then((l) => (lots = l.filter((x) => all || !x.expired)));
	});
</script>

<Field label="Obat" {id}>
	<Select {id} bind:value={drug} disabled={!store_id}>
		<option value="">Pilih obat untuk melihat batch</option>
		{#each drugs as d (d.id)}<option value={d.id}>{drugName(drugs, d.id)}</option>{/each}
	</Select>
</Field>
{#if drug}
	<div class="flex flex-wrap gap-2">
		{#each lots as lot (lot.batch_id)}
			<Button size="sm" variant="outline" onclick={() => (lines = pick(lines, drug, lot))}>
				{lot.batch_no} · {formatDate(lot.expiry_date)} · {Number(lot.quantity)}
			</Button>
		{:else}
			<p class="text-sm text-muted-foreground">Tidak ada stok obat ini di gudang asal.</p>
		{/each}
	</div>
{/if}
<DataTable
	columns={['Obat', 'Batch', 'Tersedia', label, '']}
	rows={lines}
	empty="Pilih obat lalu klik batch yang dimaksud."
>
	{#snippet row(l)}
		<Table.Cell class="px-3 py-2">{drugName(drugs, l.drug_id)}</Table.Cell>
		<Table.Cell class="px-3 py-2 font-mono text-xs">{l.lot.batch_no}</Table.Cell>
		<Table.Cell class="px-3 py-2 tabular-nums">{Number(l.lot.quantity)}</Table.Cell>
		<Table.Cell class="px-3 py-2">
			<Input
				bind:value={l.quantity}
				inputmode="decimal"
				aria-label="Jumlah {label.toLowerCase()}"
			/>
		</Table.Cell>
		<Table.Cell class="px-3 py-2 text-right">
			<Button size="sm" variant="ghost" onclick={() => (lines = lines.filter((x) => x !== l))}>
				Hapus
			</Button>
		</Table.Cell>
	{/snippet}
</DataTable>
