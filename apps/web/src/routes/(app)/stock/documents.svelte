<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Every document of the store, newest first, and the check of receipts. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, formatDateTime, formatRupiah, t } from '@rosela/i18n';
	import { Badge, Button, Card, DataTable, Dialog, Field, Input, Select, Table } from '@rosela/ui';
	import { api } from '#lib/api.js';
	import { formatDate } from '#lib/format.js';
	import { given } from '#lib/forms.js';
	import { session } from '#lib/session.svelte.js';

	/** `saved` is the notice of the last saved document; a new one loads the list again. */
	let { saved }: { saved: string | null } = $props();

	const facility_id = session.facilityId!;
	const kinds: Schemas['StockDocument'][] = [
		'receipt',
		'grant',
		'transfer',
		'issue',
		'supplier_return',
		'disposal',
		'stock_count'
	];
	let kind = $state<Schemas['StockDocument'] | ''>('');
	let documents = $state<Schemas['StockDocumentEntry'][]>([]);
	let shown = $state<Schemas['StockDocumentDetail'] | null>(null);
	$effect(() => {
		void saved;
		const query = { kind: kind || undefined };
		api
			.GET('/api/v1/facilities/{facility_id}/pharmacy/stock-documents', {
				params: { path: { facility_id }, query }
			})
			.then(({ data }) => (documents = data?.items ?? []));
	});
	let note = $state('');
	let failure = $state<string | null>(null);
	let busy = $state(false);
	const toCheck = $derived(
		shown?.document.kind === 'receipt' &&
			!shown.document.verified_at &&
			session.can('pharmacy.receipt.verify')
	);
	async function check() {
		if (!shown) return;
		busy = true;
		const { data, error } = await api.POST(
			'/api/v1/facilities/{facility_id}/pharmacy/receipts/{receipt_id}/check',
			{
				params: { path: { facility_id, receipt_id: shown.document.id } },
				body: { note: given(note) }
			}
		);
		busy = false;
		failure = error ? errorText(error) : null;
		if (!data) return;
		shown = data;
		documents = documents.map((d) => (d.id === data.document.id ? data.document : d));
	}
	async function showDocument(id: string) {
		const { data } = await api.GET(
			'/api/v1/facilities/{facility_id}/pharmacy/stock-documents/{document_id}',
			{ params: { path: { facility_id, document_id: id } } }
		);
		note = '';
		failure = null;
		shown = data ?? null;
	}
</script>

<Card>
	<div class="mb-3 max-w-64">
		<Field label="Jenis dokumen" id="doc-kind">
			<Select id="doc-kind" bind:value={kind}>
				<option value="">Semua</option>
				{#each kinds as k (k)}<option value={k}>{t(`stock_document.${k}`)}</option>{/each}
			</Select>
		</Field>
	</div>
	<DataTable
		columns={['Waktu', 'Nomor', 'Jenis', 'Gudang', 'Pemasok / tujuan', 'Baris', 'Petugas', '']}
		rows={documents}
		empty="Belum ada dokumen."
	>
		{#snippet row(d)}
			<Table.Cell class="px-3 py-2 text-xs">{formatDateTime(d.created_at)}</Table.Cell>
			<Table.Cell class="px-3 py-2 font-mono text-xs">{d.number}</Table.Cell>
			<Table.Cell class="px-3 py-2">
				{t(`stock_document.${d.kind}`)}
				{#if d.kind === 'receipt'}
					<Badge tone={d.verified_at ? 'success' : 'neutral'}>
						{d.verified_at ? 'Diperiksa' : 'Belum diperiksa'}
					</Badge>
				{/if}
			</Table.Cell>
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
	error={failure}
	onclose={() => (shown = null)}
>
	{#if shown}
		{#if shown.document.reason}<p class="text-sm">Alasan: {shown.document.reason}</p>{/if}
		{#if shown.document.verified_at}
			<p class="text-sm">
				Diperiksa oleh {shown.document.verified_by_name},
				{formatDateTime(shown.document.verified_at)}. {shown.document.verify_note ?? ''}
			</p>
		{/if}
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
		{#if toCheck}
			<div class="flex flex-wrap items-end gap-3 border-t pt-4">
				<div class="min-w-48 flex-1">
					<Field label="Catatan pemeriksaan" id="check-note">
						<Input id="check-note" bind:value={note} placeholder="Kosongkan bila sesuai" />
					</Field>
				</div>
				<Button loading={busy} onclick={check}>Tandai sudah diperiksa</Button>
			</div>
		{/if}
	{/if}
</Dialog>
