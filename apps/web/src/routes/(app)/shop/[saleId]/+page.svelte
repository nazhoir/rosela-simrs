<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- One sale of the shop: what was sold and what came back, with a
     receipt to print. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, formatDateTime, formatRupiah, t } from '@rosela/i18n';
	import { Button, Card, DataTable, Table } from '@rosela/ui';
	import { page } from '$app/state';
	import { api } from '#lib/api.js';
	import FormError from '#lib/components/form-error.svelte';
	import { session } from '#lib/session.svelte.js';
	import ReturnDialog from './return-dialog.svelte';

	const path = $derived({ facility_id: session.facilityId!, sale_id: page.params.saleId! });
	let detail = $state<Schemas['ShopSaleDetail'] | null>(null);
	let failure = $state<string | null>(null);
	let returning = $state(false);
	const s = $derived(detail?.sale);

	$effect(() => {
		void api
			.GET('/api/v1/facilities/{facility_id}/shop/sales/{sale_id}', { params: { path } })
			.then(({ data, error }) => {
				detail = data ?? null;
				failure = data ? null : errorText(error);
			});
	});

	const worth = (i: Schemas['ShopSaleLine']) =>
		formatRupiah((Number(i.quantity) * Number(i.unit_price)).toFixed(2));
	const canReturn = $derived(
		session.can('shop.sale.manage') &&
			!!detail?.lines.some((i) => Number(i.quantity) > Number(i.returned))
	);
</script>

<FormError message={failure} />
{#if detail && s}
	<div class="flex flex-wrap items-start justify-between gap-3 print:hidden">
		<div class="grid gap-1">
			<h1 class="text-2xl font-extrabold">Penjualan {s.number}</h1>
			<p class="text-sm text-muted-foreground">
				{formatDateTime(s.sold_at)} · {s.sold_by_name}
			</p>
		</div>
		<div class="flex flex-wrap gap-2">
			{#if canReturn}
				<Button variant="outline" onclick={() => (returning = true)}>Retur dari pembeli</Button>
			{/if}
			<Button onclick={() => window.print()}>Cetak nota</Button>
		</div>
	</div>

	<Card
		class="print:hidden"
		title={s.buyer_name}
		description={s.member_name ? 'Anggota' : undefined}
	>
		{#if detail.note}<p class="mb-3 text-sm">{detail.note}</p>{/if}
		<DataTable columns={['Barang', 'Jumlah', 'Diretur', 'Harga', 'Nilai']} rows={detail.lines}>
			{#snippet row(i)}
				<Table.Cell class="px-3 py-2">
					<span class="font-medium">{i.name}</span>
					<span class="block font-mono text-xs text-muted-foreground">{i.code}</span>
				</Table.Cell>
				<Table.Cell class="px-3 py-2 tabular-nums">{Number(i.quantity)} {i.unit}</Table.Cell>
				<Table.Cell class="px-3 py-2 tabular-nums">{Number(i.returned)}</Table.Cell>
				<Table.Cell class="px-3 py-2 tabular-nums">{formatRupiah(i.unit_price)}</Table.Cell>
				<Table.Cell class="px-3 py-2 tabular-nums">{worth(i)}</Table.Cell>
			{/snippet}
		</DataTable>
		<dl class="mt-3 ml-auto grid w-fit grid-cols-[auto_auto] gap-x-6 gap-y-1 text-sm">
			{#if Number(detail.discount) > 0}
				<dt>Potongan</dt>
				<dd class="text-right tabular-nums">-{formatRupiah(detail.discount)}</dd>
			{/if}
			<dt class="font-bold">Total</dt>
			<dd class="text-right font-bold tabular-nums">{formatRupiah(s.total)}</dd>
			<dt>Pembayaran</dt>
			<dd class="text-right">
				{#if detail.receivable_number}
					{detail.receivable_number}, sisa {formatRupiah(s.owed)}
				{:else}
					{t(`payment.method.${s.method ?? 'receivable'}`)}{detail.reference
						? ` ${detail.reference}`
						: ''}
				{/if}
			</dd>
		</dl>
	</Card>

	{#if detail.returns.length > 0}
		<Card class="print:hidden" title="Retur dari pembeli">
			<DataTable
				columns={['Waktu', 'Nomor', 'Alasan', 'Nilai', 'Dikembalikan', 'Petugas']}
				rows={detail.returns}
			>
				{#snippet row(r)}
					<Table.Cell class="px-3 py-2">{formatDateTime(r.created_at)}</Table.Cell>
					<Table.Cell class="px-3 py-2 font-mono text-xs">{r.number}</Table.Cell>
					<Table.Cell class="px-3 py-2">{r.reason}</Table.Cell>
					<Table.Cell class="px-3 py-2 tabular-nums">{formatRupiah(r.amount)}</Table.Cell>
					<Table.Cell class="px-3 py-2 tabular-nums">
						{r.method
							? `${formatRupiah(r.refund)} (${t(`payment.method.${r.method}`)})`
							: 'Mengurangi piutang'}
					</Table.Cell>
					<Table.Cell class="px-3 py-2">{r.created_by_name}</Table.Cell>
				{/snippet}
			</DataTable>
		</Card>
	{/if}

	<!-- On the printer only: the receipt. -->
	<div class="hidden gap-3 text-sm text-black print:grid">
		<div class="grid gap-1">
			<p class="font-bold">{session.facility?.facility.name ?? ''}</p>
			<p>{s.number} · {formatDateTime(s.sold_at)}</p>
			<p>{s.buyer_name}</p>
			{#each detail.lines as i (i.id)}
				<p class="flex justify-between gap-4">
					<span>{i.name} {Number(i.quantity)} {i.unit}</span><span>{worth(i)}</span>
				</p>
			{/each}
			{#if Number(detail.discount) > 0}
				<p class="flex justify-between gap-4">
					<span>Potongan</span><span>-{formatRupiah(detail.discount)}</span>
				</p>
			{/if}
			<p class="flex justify-between gap-4 font-bold">
				<span>Total</span><span>{formatRupiah(s.total)}</span>
			</p>
			<p>{t(`payment.method.${s.method ?? 'receivable'}`)} · {s.sold_by_name}</p>
		</div>
	</div>

	<ReturnDialog
		open={returning}
		{detail}
		onclose={() => (returning = false)}
		onsaved={(next) => {
			detail = next;
			returning = false;
		}}
	/>
{/if}
