<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Goods that leave a store without a prescription: handed to a unit, sent
     back to the supplier, or damaged, expired or lost. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText } from '@rosela/i18n';
	import { Dialog, Field, Input, Select } from '@rosela/ui';
	import { api } from '#lib/api.js';
	import FormActions from '#lib/components/form-actions.svelte';
	import { given } from '#lib/forms.js';
	import { session } from '#lib/session.svelte.js';
	import BatchLines from './batch-lines.svelte';
	import type { PickLine } from './batches.js';

	let {
		open = $bindable(),
		stores,
		units,
		drugs,
		onsaved
	}: {
		open: boolean;
		/** The stores in use. */
		stores: Schemas['Store'][];
		units: Schemas['Unit'][];
		drugs: Schemas['Drug'][];
		onsaved: (message: string) => void;
	} = $props();

	type Kind = 'issue' | 'supplier_return' | 'disposal';
	const kinds: [Kind, string, string][] = [
		['issue', 'Dipakai unit', 'Dikeluarkan'],
		['supplier_return', 'Retur ke pemasok', 'Dikembalikan'],
		['disposal', 'Rusak, kedaluwarsa atau hilang', 'Dihapus']
	];
	const facility_id = session.facilityId!;
	let failure = $state<string | null>(null);
	let busy = $state(false);
	let kind = $state<Kind>('issue');
	let form = $state({ store_id: '', unit_id: '', receipt_id: '', reason: '', note: '' });
	let lines = $state<PickLine[]>([]);

	let receipts = $state<Schemas['StockDocumentEntry'][]>([]);
	$effect(() => {
		if (!open || kind !== 'supplier_return') return;
		api
			.GET('/api/v1/facilities/{facility_id}/pharmacy/stock-documents', {
				params: { path: { facility_id }, query: { kind: 'receipt' } }
			})
			.then(({ data }) => (receipts = data?.items ?? []));
	});
	let received = $state<Schemas['StockDocumentLine'][]>([]);
	$effect(() => {
		const document_id = form.receipt_id;
		if (!document_id) {
			received = [];
			return;
		}
		api
			.GET('/api/v1/facilities/{facility_id}/pharmacy/stock-documents/{document_id}', {
				params: { path: { facility_id, document_id } }
			})
			.then(({ data }) => (received = data?.lines ?? []));
	});
	/** Only what the receipt brought can go back on it. */
	const offered = $derived(
		kind === 'supplier_return'
			? drugs.filter((d) => received.some((l) => l.drug_id === d.id))
			: drugs
	);

	function close() {
		open = false;
		failure = null;
	}

	async function save(e: SubmitEvent) {
		e.preventDefault();
		busy = true;
		const params = { path: { facility_id } };
		const shared = {
			store_id: form.store_id,
			note: given(form.note),
			items: lines.map((l) => ({ batch_id: l.lot.batch_id, quantity: l.quantity }))
		};
		const { data, error } =
			kind === 'issue'
				? await api.POST('/api/v1/facilities/{facility_id}/pharmacy/issues', {
						params,
						body: { ...shared, unit_id: form.unit_id }
					})
				: kind === 'disposal'
					? await api.POST('/api/v1/facilities/{facility_id}/pharmacy/disposals', {
							params,
							body: { ...shared, reason: form.reason }
						})
					: await api.POST('/api/v1/facilities/{facility_id}/pharmacy/supplier-returns', {
							params,
							body: { ...shared, reason: form.reason, receipt_id: form.receipt_id }
						});
		busy = false;
		if (error) failure = errorText(error);
		else {
			lines = [];
			form = { ...form, receipt_id: '', reason: '', note: '' };
			close();
			onsaved(`Stok keluar ${data.document.number} tersimpan.`);
		}
	}
</script>

<Dialog
	bind:open
	title="Stok keluar"
	description="Barang yang keluar tanpa resep. Retur memotong utang faktur yang belum dibayar."
	size="lg"
	error={failure}
	onclose={close}
>
	<form class="grid gap-4" onsubmit={save} novalidate>
		<div class="grid gap-4 sm:grid-cols-2">
			<Field label="Jenis" id="o-kind">
				<Select id="o-kind" bind:value={kind} onchange={() => (lines = [])}>
					{#each kinds as [key, label] (key)}<option value={key}>{label}</option>{/each}
				</Select>
			</Field>
			<Field label="Keluar dari" id="o-store">
				<Select id="o-store" bind:value={form.store_id} onchange={() => (lines = [])}>
					<option value="" disabled>Pilih gudang</option>
					{#each stores as s (s.id)}<option value={s.id}>{s.name}</option>{/each}
				</Select>
			</Field>
			{#if kind === 'issue'}
				<Field label="Unit yang memakai" id="o-unit">
					<Select id="o-unit" bind:value={form.unit_id}>
						<option value="" disabled>Pilih unit</option>
						{#each units as u (u.id)}<option value={u.id}>{u.name}</option>{/each}
					</Select>
				</Field>
			{:else}
				{#if kind === 'supplier_return'}
					<Field label="Penerimaan" id="o-receipt">
						<Select id="o-receipt" bind:value={form.receipt_id} onchange={() => (lines = [])}>
							<option value="" disabled>Pilih penerimaan</option>
							{#each receipts as r (r.id)}
								<option value={r.id}>
									{r.number} · {r.other_name ?? '-'} · {r.reference ?? '-'}
								</option>
							{/each}
						</Select>
					</Field>
				{/if}
				<Field label="Alasan" id="o-reason">
					<Input id="o-reason" bind:value={form.reason} />
				</Field>
			{/if}
		</div>
		<BatchLines
			bind:lines
			store_id={form.store_id}
			drugs={offered}
			label={kinds.find((k) => k[0] === kind)![2]}
			id="o-drug"
			expired={kind !== 'issue'}
		/>
		<Field label="Catatan" id="o-note"><Input id="o-note" bind:value={form.note} /></Field>
		<FormActions
			label="Simpan stok keluar"
			loading={busy}
			disabled={lines.length === 0}
			oncancel={close}
		/>
	</form>
</Dialog>
