<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Goods received from a supplier, batch by batch, as on the invoice. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText } from '@rosela/i18n';
	import { Dialog, Field, Input, Select } from '@rosela/ui';
	import { api } from '#lib/api.js';
	import FormActions from '#lib/components/form-actions.svelte';
	import { session } from '#lib/session.svelte.js';
	import { blankReceiptLine } from './batches.js';
	import ReceiptLines from './receipt-lines.svelte';

	let {
		open = $bindable(),
		stores,
		suppliers,
		drugs,
		onsaved
	}: {
		open: boolean;
		/** The stores in use. */
		stores: Schemas['Store'][];
		suppliers: Schemas['Supplier'][];
		drugs: Schemas['Drug'][];
		onsaved: (message: string) => void;
	} = $props();

	const facility_id = session.facilityId!;
	let failure = $state<string | null>(null);
	let busy = $state(false);

	function close() {
		open = false;
		failure = null;
	}

	let receipt = $state({
		store_id: '',
		supplier_id: '',
		invoice_no: '',
		invoice_date: '',
		note: '',
		items: [blankReceiptLine()]
	});
	async function saveReceipt(e: SubmitEvent) {
		e.preventDefault();
		busy = true;
		const { data, error } = await api.POST('/api/v1/facilities/{facility_id}/pharmacy/receipts', {
			params: { path: { facility_id } },
			body: { ...receipt, note: receipt.note || undefined }
		});
		busy = false;
		if (error) failure = errorText(error);
		else {
			close();
			onsaved(`Penerimaan ${data.document.number} tersimpan.`);
			receipt = { ...receipt, invoice_no: '', note: '', items: [blankReceiptLine()] };
		}
	}
</script>

<Dialog
	bind:open
	title="Penerimaan barang"
	description="Catat obat dari pemasok sesuai faktur. Setiap batch dicatat dengan tanggal kedaluwarsanya."
	size="xl"
	error={failure}
	onclose={close}
>
	<form class="grid gap-4" onsubmit={saveReceipt} novalidate>
		<div class="grid gap-4 sm:grid-cols-2">
			<Field label="Diterima di" id="r-store">
				<Select id="r-store" bind:value={receipt.store_id} required>
					<option value="" disabled>Pilih gudang</option>
					{#each stores as s (s.id)}<option value={s.id}>{s.name}</option>{/each}
				</Select>
			</Field>
			<Field label="Pemasok" id="r-supplier">
				<Select id="r-supplier" bind:value={receipt.supplier_id} required>
					<option value="" disabled>Pilih pemasok</option>
					{#each suppliers.filter((s) => s.is_active) as s (s.id)}
						<option value={s.id}>{s.name}</option>
					{/each}
				</Select>
			</Field>
			<Field label="Nomor faktur" id="r-invoice">
				<Input id="r-invoice" bind:value={receipt.invoice_no} />
			</Field>
			<Field label="Tanggal faktur" id="r-date">
				<Input id="r-date" type="date" bind:value={receipt.invoice_date} />
			</Field>
		</div>
		<ReceiptLines bind:lines={receipt.items} {drugs} />
		<Field label="Catatan" id="r-note">
			<Input id="r-note" bind:value={receipt.note} />
		</Field>
		<FormActions label="Simpan penerimaan" loading={busy} oncancel={close} />
	</form>
</Dialog>
