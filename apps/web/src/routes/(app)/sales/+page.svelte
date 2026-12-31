<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Drugs sold to someone without a visit: over the counter or on a
     prescription written elsewhere. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, formatDateTime, formatRupiah, t } from '@rosela/i18n';
	import { Badge, Button, Card, DataTable, Field, Input, Select, Table } from '@rosela/ui';
	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { api } from '#lib/api.js';
	import FormError from '#lib/components/form-error.svelte';
	import { today } from '#lib/format.js';
	import { session } from '#lib/session.svelte.js';
	import NewSale from './new-sale.svelte';

	const facility_id = session.facilityId!;
	const canSell = session.can('pharmacy.sale.manage');
	let items = $state<Schemas['Sale'][]>([]);
	let from = $state(today());
	let to = $state(today());
	let kind = $state<Schemas['SaleKind'] | ''>('');
	let q = $state('');
	let failure = $state<string | null>(null);
	let selling = $state(false);

	const total = $derived(items.reduce((s, x) => s + Number(x.total) - Number(x.returned), 0));

	async function load() {
		const { data, error } = await api.GET('/api/v1/facilities/{facility_id}/pharmacy/sales', {
			params: {
				path: { facility_id },
				query: { from, to, kind: kind || undefined, q: q.trim() || undefined }
			}
		});
		failure = error ? errorText(error) : null;
		if (data) items = data.items;
	}
	$effect(() => {
		void [from, to, kind, q];
		const timer = setTimeout(load, 250);
		return () => clearTimeout(timer);
	});

	const page = (saleId: string) => resolve('/(app)/sales/[saleId]', { saleId });
</script>

<div class="flex flex-wrap items-end justify-between gap-3">
	<div>
		<h1 class="text-2xl font-extrabold">{t('nav.sales')}</h1>
		<p class="text-sm text-muted-foreground">
			Untuk pembeli tanpa kunjungan: penjualan bebas dan resep dari luar.
		</p>
	</div>
	{#if canSell}
		<Button onclick={() => (selling = true)}>Penjualan baru</Button>
	{/if}
</div>

<FormError message={failure} />

<Card>
	<div class="mb-3 grid gap-3 sm:grid-cols-4">
		<Field label="Dari" id="from"><Input id="from" type="date" bind:value={from} /></Field>
		<Field label="Sampai" id="to"><Input id="to" type="date" bind:value={to} /></Field>
		<Field label="Jenis" id="kind">
			<Select id="kind" bind:value={kind}>
				<option value="">Semua</option>
				<option value="otc">{t('sale.kind.otc')}</option>
				<option value="outside_prescription">{t('sale.kind.outside_prescription')}</option>
			</Select>
		</Field>
		<Field label="Cari" id="q">
			<Input id="q" bind:value={q} placeholder="Nomor, pembeli atau dokter" />
		</Field>
	</div>
	<DataTable
		columns={['Waktu', 'Nomor', 'Pembeli', 'Jenis', 'Total', 'Pembayaran', '']}
		rows={items}
		empty="Belum ada penjualan pada tanggal ini."
	>
		{#snippet row(s)}
			<Table.Cell class="px-3 py-2">{formatDateTime(s.sold_at)}</Table.Cell>
			<Table.Cell class="px-3 py-2 font-mono text-xs">{s.number}</Table.Cell>
			<Table.Cell class="px-3 py-2">
				{s.buyer_name}
				{#if s.prescriber}
					<span class="block text-xs text-muted-foreground">Resep {s.prescriber}</span>
				{/if}
			</Table.Cell>
			<Table.Cell class="px-3 py-2">{t(`sale.kind.${s.kind}`)}</Table.Cell>
			<Table.Cell class="px-3 py-2 tabular-nums">
				{formatRupiah(s.total)}
				{#if Number(s.returned) > 0}
					<span class="block text-xs text-muted-foreground">
						diretur {formatRupiah(s.returned)}
					</span>
				{/if}
			</Table.Cell>
			<Table.Cell class="px-3 py-2">
				{#if Number(s.owed) > 0}
					<Badge tone="danger">Belum dibayar {formatRupiah(s.owed)}</Badge>
				{:else}
					{t(`payment.method.${s.method ?? 'receivable'}`)}
				{/if}
			</Table.Cell>
			<Table.Cell class="px-3 py-2 text-right">
				<Button size="sm" variant="ghost" href={page(s.id)}>Buka</Button>
			</Table.Cell>
		{/snippet}
	</DataTable>
	<p class="mt-3 text-right text-sm">
		Jumlah setelah retur
		<strong class="tabular-nums">{formatRupiah(total.toFixed(2))}</strong>
	</p>
</Card>

{#if canSell}
	<NewSale open={selling} onclose={() => (selling = false)} onsold={(d) => goto(page(d.sale.id))} />
{/if}
