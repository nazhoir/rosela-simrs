<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- The shop of the facility: what was sold, the prices and the members.
     Its goods are received and counted on the page of the supplies. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, formatDateTime, formatRupiah, t } from '@rosela/i18n';
	import { Badge, Button, Card, DataTable, Field, Input, Table } from '@rosela/ui';
	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { api } from '#lib/api.js';
	import FormError from '#lib/components/form-error.svelte';
	import ViewSwitch from '#lib/components/view-switch.svelte';
	import { today } from '#lib/format.js';
	import { session } from '#lib/session.svelte.js';
	import Members from './members.svelte';
	import NewSale from './new-sale.svelte';
	import Prices from './prices.svelte';

	const facility_id = session.facilityId!;
	const canSell = session.can('shop.sale.manage');
	let view = $state<'sales' | 'prices' | 'members'>('sales');
	let items = $state<Schemas['ShopSale'][]>([]);
	let from = $state(today());
	let to = $state(today());
	let failure = $state<string | null>(null);
	let selling = $state(false);

	const total = $derived(items.reduce((s, x) => s + Number(x.total) - Number(x.returned), 0));

	async function load() {
		const { data, error } = await api.GET('/api/v1/facilities/{facility_id}/shop/sales', {
			params: { path: { facility_id }, query: { from, to } }
		});
		failure = error ? errorText(error) : null;
		if (data) items = data.items;
	}
	$effect(() => {
		void [from, to];
		void load();
	});

	const page = (saleId: string) => resolve('/(app)/shop/[saleId]', { saleId });
</script>

<div class="flex flex-wrap items-end justify-between gap-3">
	<div>
		<h1 class="text-2xl font-extrabold">{t('nav.shop')}</h1>
		<p class="text-sm text-muted-foreground">
			Barang diterima dan dihitung di menu Logistik, lalu dijual di sini.
		</p>
	</div>
	{#if canSell}
		<Button onclick={() => (selling = true)}>Penjualan baru</Button>
	{/if}
</div>

<ViewSwitch
	views={[
		['sales', 'Penjualan'],
		['prices', 'Barang dan harga'],
		['members', 'Anggota']
	]}
	bind:value={view}
	label="Bagian toko"
/>

{#if view === 'prices'}
	<Prices />
{:else if view === 'members'}
	<Members />
{:else}
	<FormError message={failure} />
	<Card>
		<div class="mb-3 grid gap-3 sm:grid-cols-4">
			<Field label="Dari" id="from"><Input id="from" type="date" bind:value={from} /></Field>
			<Field label="Sampai" id="to"><Input id="to" type="date" bind:value={to} /></Field>
		</div>
		<DataTable
			columns={['Waktu', 'Nomor', 'Pembeli', 'Total', 'Pembayaran', 'Petugas', '']}
			rows={items}
			empty="Belum ada penjualan pada tanggal ini."
		>
			{#snippet row(s)}
				<Table.Cell class="px-3 py-2">{formatDateTime(s.sold_at)}</Table.Cell>
				<Table.Cell class="px-3 py-2 font-mono text-xs">{s.number}</Table.Cell>
				<Table.Cell class="px-3 py-2">
					{s.buyer_name}
					{#if s.member_name}<Badge>Anggota</Badge>{/if}
				</Table.Cell>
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
				<Table.Cell class="px-3 py-2">{s.sold_by_name}</Table.Cell>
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
{/if}

{#if canSell && selling}
	<NewSale onclose={() => (selling = false)} onsold={(d) => goto(page(d.sale.id))} />
{/if}
