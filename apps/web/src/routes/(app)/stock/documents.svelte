<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Goods received, transfers and stock counts, newest first. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { formatDateTime, formatRupiah, t } from '@rosela/i18n';
	import { Button, Card, DataTable, Dialog, Table } from '@rosela/ui';
	import { api } from '#lib/api.js';
	import { formatDate } from '#lib/format.js';
	import { session } from '#lib/session.svelte.js';

	/** `saved` is the notice of the last saved document; a new one loads the list again. */
	let { saved }: { saved: string | null } = $props();

	const facility_id = session.facilityId!;
	let documents = $state<Schemas['StockDocumentEntry'][]>([]);
	let shown = $state<Schemas['StockDocumentDetail'] | null>(null);
	$effect(() => {
		void saved;
		api
			.GET('/api/v1/facilities/{facility_id}/pharmacy/stock-documents', {
				params: { path: { facility_id } }
			})
			.then(({ data }) => (documents = data?.items ?? []));
	});
	async function showDocument(id: string) {
		const { data } = await api.GET(
			'/api/v1/facilities/{facility_id}/pharmacy/stock-documents/{document_id}',
			{ params: { path: { facility_id, document_id: id } } }
		);
		shown = data ?? null;
	}
</script>

<Card>
	<DataTable
		columns={['Waktu', 'Nomor', 'Jenis', 'Gudang', 'Pemasok / tujuan', 'Baris', 'Petugas', '']}
		rows={documents}
		empty="Belum ada penerimaan, mutasi atau stok opname."
	>
		{#snippet row(d)}
			<Table.Cell class="px-3 py-2 text-xs">{formatDateTime(d.created_at)}</Table.Cell>
			<Table.Cell class="px-3 py-2 font-mono text-xs">{d.number}</Table.Cell>
			<Table.Cell class="px-3 py-2">{t(`stock_document.${d.kind}`)}</Table.Cell>
			<Table.Cell class="px-3 py-2">{d.store_name}</Table.Cell>
			<Table.Cell class="px-3 py-2">
				{d.other_name ?? '-'}{d.reference ? ` · ${d.reference}` : ''}
			</Table.Cell>
			<Table.Cell class="px-3 py-2 tabular-nums">{d.item_count}</Table.Cell>
			<Table.Cell class="px-3 py-2">{d.user_name}</Table.Cell>
			<Table.Cell class="px-3 py-2 text-right">
				<Button size="sm" variant="ghost" onclick={() => showDocument(d.id)}>Lihat</Button>
			</Table.Cell>
		{/snippet}
	</DataTable>
</Card>

<Dialog
	open={!!shown}
	title={shown ? `${t(`stock_document.${shown.document.kind}`)} ${shown.document.number}` : ''}
	description={shown?.document.note ?? undefined}
	size="lg"
	onclose={() => (shown = null)}
>
	{#if shown}
		<DataTable
			columns={['Obat', 'Batch', 'Kedaluwarsa', 'Jumlah', 'Stok sistem', 'Harga beli', 'Alasan']}
			rows={shown.lines}
		>
			{#snippet row(l)}
				<Table.Cell class="px-3 py-2">{l.drug_name}</Table.Cell>
				<Table.Cell class="px-3 py-2 font-mono text-xs">{l.batch_no}</Table.Cell>
				<Table.Cell class="px-3 py-2">{formatDate(l.expiry_date)}</Table.Cell>
				<Table.Cell class="px-3 py-2 tabular-nums">{Number(l.quantity)} {l.unit}</Table.Cell>
				<Table.Cell class="px-3 py-2 tabular-nums">
					{l.system_qty ? Number(l.system_qty) : '-'}
				</Table.Cell>
				<Table.Cell class="px-3 py-2 tabular-nums">
					{l.unit_cost ? formatRupiah(l.unit_cost) : '-'}
				</Table.Cell>
				<Table.Cell class="px-3 py-2">{l.reason ?? '-'}</Table.Cell>
			{/snippet}
		</DataTable>
	{/if}
</Dialog>
