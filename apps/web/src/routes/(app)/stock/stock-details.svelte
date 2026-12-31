<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- One drug: its batches in every store and its stock card in one of them. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { formatDateTime, t } from '@rosela/i18n';
	import { Badge, Card, DataTable, Dialog, Field, Select, Table } from '@rosela/ui';
	import { api } from '#lib/api.js';
	import { formatDate } from '#lib/format.js';
	import { session } from '#lib/session.svelte.js';
	import { expiryTone, lotsOf } from './batches.js';

	let { stores }: { stores: Schemas['Store'][] } = $props();

	const facility_id = session.facilityId!;
	const storeName = (id: string) => stores.find((s) => s.id === id)?.name ?? '-';
	let line = $state<Schemas['StockLine'] | null>(null);
	let lots = $state<Schemas['StockLot'][]>([]);
	let cardStore = $state('');
	let card = $state<Schemas['LedgerLine'][]>([]);

	/** Shows a drug, with the stock card of `store_id` or of the first active store. */
	export async function show(picked: Schemas['StockLine'], store_id: string) {
		line = picked;
		cardStore = store_id || stores.find((s) => s.is_active)?.id || '';
		lots = await lotsOf(facility_id, picked.drug_id);
	}
	$effect(() => {
		if (!line || !cardStore) {
			card = [];
			return;
		}
		const drug_id = line.drug_id;
		api
			.GET('/api/v1/facilities/{facility_id}/pharmacy/stock/{drug_id}/ledger', {
				params: { path: { facility_id, drug_id }, query: { store_id: cardStore } }
			})
			.then(({ data }) => (card = data?.items ?? []));
	});
</script>

<Dialog
	open={!!line}
	title="{line?.name ?? ''} {line?.strength ?? ''}"
	size="xl"
	onclose={() => (line = null)}
>
	<div class="grid gap-4 lg:grid-cols-2">
		<Card title="Batch" description="Stok per gudang, urut kedaluwarsa.">
			<DataTable columns={['Gudang', 'Batch', 'Kedaluwarsa', 'Jumlah']} rows={lots}>
				{#snippet row(l)}
					<Table.Cell class="px-3 py-2">{storeName(l.store_id)}</Table.Cell>
					<Table.Cell class="px-3 py-2 font-mono text-xs">{l.batch_no}</Table.Cell>
					<Table.Cell class="px-3 py-2">
						<Badge tone={l.expired ? 'danger' : expiryTone(l.expiry_date)}>
							{formatDate(l.expiry_date)}
						</Badge>
					</Table.Cell>
					<Table.Cell class="px-3 py-2 tabular-nums">{Number(l.quantity)}</Table.Cell>
				{/snippet}
			</DataTable>
		</Card>
		<Card title="Kartu stok" description="Setiap keluar masuk tercatat dan tidak bisa diubah.">
			<Field label="Gudang" id="card-store">
				<Select id="card-store" bind:value={cardStore}>
					{#each stores as s (s.id)}<option value={s.id}>{s.name}</option>{/each}
				</Select>
			</Field>
			<div class="mt-3">
				<DataTable
					columns={['Waktu', 'Jenis', 'Dokumen', 'Batch', 'Jumlah', 'Saldo']}
					rows={card}
					empty="Belum ada mutasi di gudang ini."
				>
					{#snippet row(m)}
						<Table.Cell class="px-3 py-2 text-xs">{formatDateTime(m.created_at)}</Table.Cell>
						<Table.Cell class="px-3 py-2">{t(`movement.kind.${m.kind}`)}</Table.Cell>
						<Table.Cell class="px-3 py-2 font-mono text-xs">{m.reference_no}</Table.Cell>
						<Table.Cell class="px-3 py-2 font-mono text-xs">{m.batch_no}</Table.Cell>
						<Table.Cell
							class="px-3 py-2 tabular-nums {Number(m.quantity) < 0
								? 'text-destructive'
								: 'text-foreground'}"
						>
							{Number(m.quantity) > 0 ? '+' : ''}{Number(m.quantity)}
						</Table.Cell>
						<Table.Cell class="px-3 py-2 tabular-nums">{Number(m.balance_after)}</Table.Cell>
					{/snippet}
				</DataTable>
			</div>
		</Card>
	</div>
</Dialog>
