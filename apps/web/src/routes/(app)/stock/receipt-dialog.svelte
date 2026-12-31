<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Goods received from a supplier, batch by batch, as on the invoice. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, formatRupiah } from '@rosela/i18n';
	import { Button, Dialog, Field, Input, Select, Table } from '@rosela/ui';
	import { api } from '#lib/api.js';
	import FormActions from '#lib/components/form-actions.svelte';
	import { session } from '#lib/session.svelte.js';
	import { drugName } from './batches.js';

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

	type ReceiptLine = {
		drug_id: string;
		batch_no: string;
		expiry_date: string;
		quantity: string;
		unit_cost: string;
	};
	const blankReceiptLine = (): ReceiptLine => ({
		drug_id: '',
		batch_no: '',
		expiry_date: '',
		quantity: '',
		unit_cost: ''
	});
	let receipt = $state({
		store_id: '',
		supplier_id: '',
		invoice_no: '',
		invoice_date: '',
		note: '',
		items: [blankReceiptLine()]
	});
	const receiptTotal = $derived(
		receipt.items.reduce(
			(sum, l) => sum + (Number(l.quantity) || 0) * (Number(l.unit_cost) || 0),
			0
		)
	);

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
		<div class="overflow-x-auto">
			<Table.Root class="w-full min-w-200 text-left text-sm">
				<Table.Header class="border-b text-muted-foreground">
					<Table.Row>
						<Table.Head class="px-2 py-2 font-medium">Obat</Table.Head>
						<Table.Head class="px-2 py-2 font-medium">No. batch</Table.Head>
						<Table.Head class="px-2 py-2 font-medium">Kedaluwarsa</Table.Head>
						<Table.Head class="px-2 py-2 font-medium">Jumlah</Table.Head>
						<Table.Head class="px-2 py-2 font-medium">Harga beli satuan</Table.Head>
						<Table.Head></Table.Head>
					</Table.Row>
				</Table.Header>
				<Table.Body>
					{#each receipt.items as line, i (i)}
						<Table.Row>
							<Table.Cell class="px-2 py-1.5">
								<Select bind:value={line.drug_id} aria-label="Obat baris {i + 1}">
									<option value="" disabled>Pilih obat</option>
									{#each drugs as d (d.id)}<option value={d.id}>
											{drugName(drugs, d.id)}
										</option>{/each}
								</Select>
							</Table.Cell>
							<Table.Cell class="px-2 py-1.5">
								<Input bind:value={line.batch_no} aria-label="Nomor batch baris {i + 1}" />
							</Table.Cell>
							<Table.Cell class="px-2 py-1.5">
								<Input
									type="date"
									bind:value={line.expiry_date}
									aria-label="Kedaluwarsa baris {i + 1}"
								/>
							</Table.Cell>
							<Table.Cell class="px-2 py-1.5">
								<Input
									bind:value={line.quantity}
									inputmode="decimal"
									aria-label="Jumlah baris {i + 1}"
								/>
							</Table.Cell>
							<Table.Cell class="px-2 py-1.5">
								<Input
									bind:value={line.unit_cost}
									inputmode="decimal"
									aria-label="Harga beli baris {i + 1}"
								/>
							</Table.Cell>
							<Table.Cell class="px-2 py-1.5 text-right">
								{#if receipt.items.length > 1}
									<Button
										size="sm"
										variant="ghost"
										onclick={() => (receipt.items = receipt.items.filter((_, j) => j !== i))}
									>
										Hapus
									</Button>
								{/if}
							</Table.Cell>
						</Table.Row>
					{/each}
				</Table.Body>
			</Table.Root>
		</div>
		<div class="flex flex-wrap items-center justify-between gap-3">
			<Button
				variant="outline"
				onclick={() => (receipt.items = [...receipt.items, blankReceiptLine()])}
			>
				Tambah baris
			</Button>
			<p class="text-sm">
				Nilai faktur <strong class="tabular-nums">{formatRupiah(receiptTotal.toFixed(2))}</strong>
			</p>
		</div>
		<Field label="Catatan" id="r-note">
			<Input id="r-note" bind:value={receipt.note} />
		</Field>
		<FormActions label="Simpan penerimaan" loading={busy} oncancel={close} />
	</form>
</Dialog>
