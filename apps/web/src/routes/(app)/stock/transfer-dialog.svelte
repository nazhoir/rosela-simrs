<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Moves batches from one store to another. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText } from '@rosela/i18n';
	import { Button, DataTable, Dialog, Field, Input, Select, Table } from '@rosela/ui';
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
	let transfer = $state({ from_store_id: '', to_store_id: '', note: '' });
	let drug = $state('');
	let lots = $state<Schemas['StockLot'][]>([]);
	let lines = $state<PickLine[]>([]);
	$effect(() => {
		const store = transfer.from_store_id;
		if (!store || !drug) {
			lots = [];
			return;
		}
		lotsOf(facility_id, drug, store).then((l) => (lots = l.filter((x) => !x.expired)));
	});
	function close() {
		open = false;
		failure = null;
		// The batches load when a drug is picked, so an empty list starts unpicked.
		if (lines.length === 0) drug = '';
	}

	async function saveTransfer(e: SubmitEvent) {
		e.preventDefault();
		busy = true;
		const { data, error } = await api.POST('/api/v1/facilities/{facility_id}/pharmacy/transfers', {
			params: { path: { facility_id } },
			body: {
				...transfer,
				note: transfer.note || undefined,
				items: lines.map((l) => ({ batch_id: l.lot.batch_id, quantity: l.quantity }))
			}
		});
		busy = false;
		if (error) failure = errorText(error);
		else {
			lines = [];
			close();
			onsaved(`Mutasi ${data.document.number} tersimpan.`);
		}
	}
</script>

<Dialog
	bind:open
	title="Mutasi antar gudang"
	description="Pindahkan batch dari gudang ke depo. Stok langsung berkurang di asal dan bertambah di tujuan."
	size="lg"
	error={failure}
	onclose={close}
>
	<form class="grid gap-4" onsubmit={saveTransfer} novalidate>
		<div class="grid gap-4 sm:grid-cols-3">
			<Field label="Dari" id="t-from">
				<Select id="t-from" bind:value={transfer.from_store_id} onchange={() => (lines = [])}>
					<option value="" disabled>Pilih gudang asal</option>
					{#each stores as s (s.id)}<option value={s.id}>{s.name}</option>{/each}
				</Select>
			</Field>
			<Field label="Ke" id="t-to">
				<Select id="t-to" bind:value={transfer.to_store_id}>
					<option value="" disabled>Pilih gudang tujuan</option>
					{#each stores.filter((s) => s.id !== transfer.from_store_id) as s (s.id)}
						<option value={s.id}>{s.name}</option>
					{/each}
				</Select>
			</Field>
			<Field label="Obat" id="t-drug">
				<Select id="t-drug" bind:value={drug} disabled={!transfer.from_store_id}>
					<option value="">Pilih obat untuk melihat batch</option>
					{#each drugs as d (d.id)}<option value={d.id}>{drugName(drugs, d.id)}</option>{/each}
				</Select>
			</Field>
		</div>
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
			columns={['Obat', 'Batch', 'Tersedia', 'Dipindahkan', '']}
			rows={lines}
			empty="Pilih obat lalu klik batch yang akan dipindahkan."
		>
			{#snippet row(l)}
				<Table.Cell class="px-3 py-2">{drugName(drugs, l.drug_id)}</Table.Cell>
				<Table.Cell class="px-3 py-2 font-mono text-xs">{l.lot.batch_no}</Table.Cell>
				<Table.Cell class="px-3 py-2 tabular-nums">{Number(l.lot.quantity)}</Table.Cell>
				<Table.Cell class="px-3 py-2">
					<Input bind:value={l.quantity} inputmode="decimal" aria-label="Jumlah dipindahkan" />
				</Table.Cell>
				<Table.Cell class="px-3 py-2 text-right">
					<Button size="sm" variant="ghost" onclick={() => (lines = lines.filter((x) => x !== l))}>
						Hapus
					</Button>
				</Table.Cell>
			{/snippet}
		</DataTable>
		<Field label="Catatan" id="t-note"><Input id="t-note" bind:value={transfer.note} /></Field>
		<FormActions
			label="Simpan mutasi"
			loading={busy}
			disabled={lines.length === 0}
			oncancel={close}
		/>
	</form>
</Dialog>
