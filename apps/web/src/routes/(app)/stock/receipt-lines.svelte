<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Batches that come into a store: drug, batch, expiry, quantity and price. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { formatRupiah } from '@rosela/i18n';
	import { Button, Input, Select, Table } from '@rosela/ui';
	import { blankReceiptLine, drugName, type ReceiptLine } from './batches.js';

	let {
		lines = $bindable(),
		drugs,
		priceLabel = 'Harga beli satuan',
		totalLabel = 'Nilai faktur'
	}: {
		lines: ReceiptLine[];
		drugs: Schemas['Drug'][];
		priceLabel?: string;
		totalLabel?: string;
	} = $props();

	const total = $derived(
		lines.reduce((sum, l) => sum + (Number(l.quantity) || 0) * (Number(l.unit_cost) || 0), 0)
	);
</script>

<div class="overflow-x-auto">
	<Table.Root class="w-full min-w-200 text-left text-sm">
		<Table.Header class="border-b text-muted-foreground">
			<Table.Row>
				<Table.Head class="px-2 py-2 font-medium">Obat</Table.Head>
				<Table.Head class="px-2 py-2 font-medium">No. batch</Table.Head>
				<Table.Head class="px-2 py-2 font-medium">Kedaluwarsa</Table.Head>
				<Table.Head class="px-2 py-2 font-medium">Jumlah</Table.Head>
				<Table.Head class="px-2 py-2 font-medium">{priceLabel}</Table.Head>
				<Table.Head></Table.Head>
			</Table.Row>
		</Table.Header>
		<Table.Body>
			{#each lines as line, i (i)}
				<Table.Row>
					<Table.Cell class="px-2 py-1.5">
						<Select bind:value={line.drug_id} aria-label="Obat baris {i + 1}">
							<option value="" disabled>Pilih obat</option>
							{#each drugs as d (d.id)}<option value={d.id}>{drugName(drugs, d.id)}</option>{/each}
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
						{#if lines.length > 1}
							<Button
								size="sm"
								variant="ghost"
								onclick={() => (lines = lines.filter((_, j) => j !== i))}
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
	<Button variant="outline" onclick={() => (lines = [...lines, blankReceiptLine()])}>
		Tambah baris
	</Button>
	<p class="text-sm">
		{totalLabel} <strong class="tabular-nums">{formatRupiah(total.toFixed(2))}</strong>
	</p>
</div>
