<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- A stock count (stok opname): what is on the shelf, batch by batch. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText } from '@rosela/i18n';
	import { Badge, DataTable, Dialog, Field, Input, Select, Table } from '@rosela/ui';
	import { api } from '#lib/api.js';
	import FormActions from '#lib/components/form-actions.svelte';
	import { formatDate } from '#lib/format.js';
	import { session } from '#lib/session.svelte.js';
	import { drugName, lotsOf, pick, type PickLine } from './batches.js';

	let {
		open = $bindable(),
		stores,
		drugs,
		onsaved
	}: {
		open: boolean;
		/** The stores in use. */
		stores: Schemas['Store'][];
		drugs: Schemas['Drug'][];
		onsaved: (message: string) => void;
	} = $props();

	const facility_id = session.facilityId!;
	let failure = $state<string | null>(null);
	let busy = $state(false);
	let count = $state({ store_id: '', note: '' });
	let drug = $state('');
	let lines = $state<PickLine[]>([]);
	$effect(() => {
		const store = count.store_id;
		const drug_id = drug;
		if (!store || !drug_id) return;
		lotsOf(facility_id, drug_id, store).then((found) => {
			let next = lines;
			for (const lot of found) next = pick(next, drug_id, lot);
			lines = next.map((l) =>
				l.quantity === '' && l.drug_id === drug_id ? { ...l, quantity: l.lot.quantity } : l
			);
		});
	});

	function close() {
		open = false;
		failure = null;
		// The batches load when a drug is picked, so an empty list starts unpicked.
		if (lines.length === 0) drug = '';
	}

	async function saveCount(e: SubmitEvent) {
		e.preventDefault();
		busy = true;
		const { data, error } = await api.POST(
			'/api/v1/facilities/{facility_id}/pharmacy/stock-counts',
			{
				params: { path: { facility_id } },
				body: {
					...count,
					note: count.note || undefined,
					items: lines.map((l) => ({
						batch_id: l.lot.batch_id,
						counted_qty: l.quantity,
						reason: l.reason || undefined
					}))
				}
			}
		);
		busy = false;
		if (error) failure = errorText(error);
		else {
			lines = [];
			close();
			onsaved(`Stok opname ${data.document.number} tersimpan.`);
		}
	}
</script>

<Dialog
	bind:open
	title="Stok opname"
	description="Hitung fisik per batch. Selisih dengan stok sistem dicatat sebagai penyesuaian dan wajib diberi alasan, misalnya rusak atau kedaluwarsa."
	size="xl"
	error={failure}
	onclose={close}
>
	<form class="grid gap-4" onsubmit={saveCount} novalidate>
		<div class="grid gap-4 sm:grid-cols-2">
			<Field label="Gudang" id="c-store">
				<Select id="c-store" bind:value={count.store_id} onchange={() => (lines = [])}>
					<option value="" disabled>Pilih gudang</option>
					{#each stores as s (s.id)}<option value={s.id}>{s.name}</option>{/each}
				</Select>
			</Field>
			<Field label="Tambah obat" id="c-drug">
				<Select id="c-drug" bind:value={drug} disabled={!count.store_id}>
					<option value="">Pilih obat yang dihitung</option>
					{#each drugs as d (d.id)}<option value={d.id}>{drugName(drugs, d.id)}</option>{/each}
				</Select>
			</Field>
		</div>
		<DataTable
			columns={['Obat', 'Batch', 'Kedaluwarsa', 'Stok sistem', 'Hasil hitung', 'Alasan selisih']}
			rows={lines}
			empty="Pilih obat; semua batch yang ada di gudang ini akan tampil."
		>
			{#snippet row(l)}
				<Table.Cell class="px-3 py-2">{drugName(drugs, l.drug_id)}</Table.Cell>
				<Table.Cell class="px-3 py-2 font-mono text-xs">{l.lot.batch_no}</Table.Cell>
				<Table.Cell class="px-3 py-2">
					<Badge tone={l.lot.expired ? 'danger' : 'neutral'}>
						{formatDate(l.lot.expiry_date)}
					</Badge>
				</Table.Cell>
				<Table.Cell class="px-3 py-2 tabular-nums">{Number(l.lot.quantity)}</Table.Cell>
				<Table.Cell class="px-3 py-2">
					<Input bind:value={l.quantity} inputmode="decimal" aria-label="Hasil hitung" />
				</Table.Cell>
				<Table.Cell class="px-3 py-2">
					<Input
						bind:value={l.reason}
						aria-label="Alasan selisih"
						placeholder={Number(l.quantity) === Number(l.lot.quantity) ? '' : 'Wajib diisi'}
					/>
				</Table.Cell>
			{/snippet}
		</DataTable>
		<Field label="Catatan" id="c-note"><Input id="c-note" bind:value={count.note} /></Field>
		<FormActions
			label="Posting stok opname"
			loading={busy}
			disabled={lines.length === 0}
			oncancel={close}
		/>
	</form>
</Dialog>
