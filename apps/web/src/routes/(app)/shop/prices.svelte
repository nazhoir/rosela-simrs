<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- What the goods of the shop sell for. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, formatRupiah } from '@rosela/i18n';
	import { Badge, Button, Card, DataTable, Dialog, Field, Input, Table } from '@rosela/ui';
	import { api } from '#lib/api.js';
	import FormActions from '#lib/components/form-actions.svelte';
	import FormError from '#lib/components/form-error.svelte';
	import { session } from '#lib/session.svelte.js';
	import { rupiahInput } from '../cashier/money.js';

	const facility_id = session.facilityId!;
	const canPrice = session.can('shop.price.manage');
	let shelf = $state<Schemas['ShopPrices'] | null>(null);
	let q = $state('');
	let markup = $state('');
	let failure = $state<string | null>(null);
	let editing = $state<Schemas['ShopItem'] | null>(null);
	let price = $state('');
	let dialogFailure = $state<string | null>(null);
	let busy = $state(false);

	const shown = $derived(
		(shelf?.items ?? []).filter((i) =>
			`${i.code} ${i.name} ${i.kind ?? ''}`.toLowerCase().includes(q.trim().toLowerCase())
		)
	);

	function take(data: Schemas['ShopPrices']) {
		shelf = data;
		markup = String(Number(data.markup_percent)).replace('.', ',');
	}
	$effect(() => {
		void api
			.GET('/api/v1/facilities/{facility_id}/shop/items', { params: { path: { facility_id } } })
			.then(({ data, error }) => {
				failure = error ? errorText(error) : null;
				if (data) take(data);
			});
	});

	async function saveMarkup(e: SubmitEvent) {
		e.preventDefault();
		busy = true;
		const { data, error } = await api.PUT('/api/v1/facilities/{facility_id}/shop/markup', {
			params: { path: { facility_id } },
			body: { markup_percent: markup.trim().replace(',', '.') }
		});
		busy = false;
		failure = error ? errorText(error) : null;
		if (data) take(data);
	}

	async function savePrice(e: SubmitEvent) {
		e.preventDefault();
		busy = true;
		const { data, error } = await api.PUT(
			'/api/v1/facilities/{facility_id}/shop/items/{item_id}/price',
			{
				params: { path: { facility_id, item_id: editing!.id } },
				body: { sell_price: rupiahInput(price) || undefined }
			}
		);
		busy = false;
		if (!data) {
			dialogFailure = errorText(error);
			return;
		}
		take(data);
		editing = null;
	}
</script>

<FormError message={failure} />
<Card>
	<div class="mb-3 flex flex-wrap items-end gap-3">
		<div class="min-w-56 flex-1">
			<Field label="Cari" id="shop-q">
				<Input id="shop-q" bind:value={q} placeholder="Kode, nama atau jenis" />
			</Field>
		</div>
		{#if canPrice}
			<form class="flex items-end gap-2" onsubmit={saveMarkup}>
				<Field label="Margin otomatis (%)" id="shop-markup">
					<Input id="shop-markup" class="w-32" bind:value={markup} inputmode="decimal" required />
				</Field>
				<Button type="submit" variant="outline" loading={busy}>Simpan margin</Button>
			</form>
		{/if}
	</div>
	<p class="mb-3 text-sm text-muted-foreground">
		Barang tanpa harga sendiri dijual seharga beli ditambah margin, dibulatkan ke atas ke rupiah.
	</p>
	<DataTable
		columns={['Barang', 'Jenis', 'Stok', 'Harga beli', 'Harga jual', '']}
		rows={shown}
		empty="Belum ada barang toko. Tambahkan di menu Logistik, bagian Toko."
	>
		{#snippet row(i)}
			<Table.Cell class="px-3 py-2">
				<span class="font-medium">{i.name}</span>
				{#if !i.is_active}<Badge>Tidak dijual</Badge>{/if}
				<span class="block font-mono text-xs text-muted-foreground">{i.code}</span>
			</Table.Cell>
			<Table.Cell class="px-3 py-2">{i.kind ?? '-'}</Table.Cell>
			<Table.Cell class="px-3 py-2 tabular-nums">{Number(i.quantity)} {i.unit}</Table.Cell>
			<Table.Cell class="px-3 py-2 tabular-nums">{formatRupiah(i.unit_cost)}</Table.Cell>
			<Table.Cell class="px-3 py-2 tabular-nums">
				{formatRupiah(i.price)}
				{#if i.sell_price === null || i.sell_price === undefined}
					<span class="block text-xs text-muted-foreground">dari margin</span>
				{/if}
			</Table.Cell>
			<Table.Cell class="px-3 py-2 text-right">
				{#if canPrice}
					<Button
						size="sm"
						variant="ghost"
						onclick={() => {
							editing = i;
							price = i.sell_price ? String(Number(i.sell_price)).replace('.', ',') : '';
							dialogFailure = null;
						}}
					>
						Ubah harga
					</Button>
				{/if}
			</Table.Cell>
		{/snippet}
	</DataTable>
</Card>

<Dialog
	open={editing !== null}
	title="Harga {editing?.name ?? ''}"
	description="Kosongkan untuk memakai margin otomatis lagi."
	error={dialogFailure}
	onclose={() => (editing = null)}
>
	<form class="grid gap-4" onsubmit={savePrice}>
		<Field label="Harga jual (Rp)" id="shop-price">
			<Input id="shop-price" bind:value={price} inputmode="decimal" />
		</Field>
		<FormActions label="Simpan harga" loading={busy} oncancel={() => (editing = null)} />
	</form>
</Dialog>
