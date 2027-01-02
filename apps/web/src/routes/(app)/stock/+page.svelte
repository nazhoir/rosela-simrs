<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- The pharmacy store: stock per store, requests for stock, goods that come
     in and go out, stock counts (stok opname), the stock card, what to buy,
     and the setup of stores and suppliers. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, t } from '@rosela/i18n';
	import {
		Badge,
		Button,
		Card,
		Checkbox,
		DataTable,
		Field,
		Input,
		Select,
		Table,
		Tabs
	} from '@rosela/ui';
	import { api } from '#lib/api.js';
	import FormError from '#lib/components/form-error.svelte';
	import { formatDate, today } from '#lib/format.js';
	import { allUnits } from '#lib/reference.js';
	import { session } from '#lib/session.svelte.js';
	import { expiryTone } from './batches.js';
	import CountDialog from './count-dialog.svelte';
	import Documents from './documents.svelte';
	import GrantDialog from './grant-dialog.svelte';
	import OutDialog from './out-dialog.svelte';
	import Planning from './planning.svelte';
	import ReceiptDialog from './receipt-dialog.svelte';
	import Requests from './requests.svelte';
	import Setup from './setup.svelte';
	import StockDetails from './stock-details.svelte';
	import TransferDialog from './transfer-dialog.svelte';

	type Tab = 'stock' | 'requests' | 'documents' | 'planning' | 'setup';
	type Form = 'receipt' | 'grant' | 'transfer' | 'out' | 'count';
	const facility_id = session.facilityId!;
	const canManage = session.can('pharmacy.stock.manage');
	/** Someone who may only ask for stock sees their requests and nothing else. */
	const canRead = session.can('pharmacy.stock.read');
	const tabs: [Tab, string][] = [
		...(canRead ? ([['stock', 'Stok']] as [Tab, string][]) : []),
		['requests', 'Permintaan'],
		...(canRead
			? ([
					['documents', 'Riwayat dokumen'],
					['planning', 'Perencanaan']
				] as [Tab, string][])
			: []),
		...(canManage ? ([['setup', 'Gudang dan pemasok']] as [Tab, string][]) : [])
	];
	let tab = $state<Tab>(canRead ? 'stock' : 'requests');
	let failure = $state<string | null>(null);
	let notice = $state<string | null>(null);
	let dialog = $state<Form | null>(null);

	let stores = $state<Schemas['Store'][]>([]);
	let suppliers = $state<Schemas['Supplier'][]>([]);
	let drugs = $state<Schemas['Drug'][]>([]);
	let units = $state<Schemas['Unit'][]>([]);
	const activeStores = $derived(stores.filter((s) => s.is_active));

	async function loadSetup() {
		const [s, p, d, u] = await Promise.all([
			api.GET('/api/v1/facilities/{facility_id}/pharmacy/stores', {
				params: { path: { facility_id } }
			}),
			canRead
				? api.GET('/api/v1/facilities/{facility_id}/pharmacy/suppliers', {
						params: { path: { facility_id } }
					})
				: { data: undefined },
			api.GET('/api/v1/facilities/{facility_id}/drugs', { params: { path: { facility_id } } }),
			allUnits(facility_id)
		]);
		if (s.data) stores = s.data.items;
		if (p.data) suppliers = p.data.items;
		if (d.data) drugs = d.data.items;
		units = u;
		failure = s.error ? errorText(s.error) : null;
	}
	$effect(() => {
		loadSetup();
	});

	function openForm(form: Form) {
		notice = null;
		failure = null;
		dialog = form;
	}

	function close() {
		dialog = null;
	}

	function saved(message: string) {
		notice = message;
		failure = null;
		void loadStock();
	}

	// ----- stock ---------------------------------------------------------------
	let storeFilter = $state('');
	let q = $state('');
	let lowOnly = $state(false);
	/** An earlier day, or empty for the stock right now. */
	let on = $state('');
	let lines = $state<Schemas['StockLine'][]>([]);
	let details = $state<StockDetails>();

	async function loadStock() {
		if (!canRead) return;
		const { data, error } = await api.GET('/api/v1/facilities/{facility_id}/pharmacy/stock', {
			params: {
				path: { facility_id },
				query: {
					store_id: storeFilter || undefined,
					q: q.trim() || undefined,
					low: lowOnly,
					on: on || undefined
				}
			}
		});
		if (data) lines = data.items;
		else failure = errorText(error);
	}
	$effect(() => {
		void storeFilter;
		void q;
		void lowOnly;
		void on;
		const timer = setTimeout(loadStock, 250);
		return () => clearTimeout(timer);
	});
</script>

<div class="flex flex-wrap items-end justify-between gap-4">
	<div>
		<h1 class="text-2xl font-extrabold">{t('nav.stock')}</h1>
		<p class="text-sm text-muted-foreground">
			Stok per gudang dan batch. Resep mengambil stok dari depo yang melayani unitnya, batch yang
			kedaluwarsa paling awal lebih dulu.
		</p>
	</div>
	<Tabs.Root bind:value={() => tab, (v) => (tab = v as Tab)} onValueChange={() => (notice = null)}>
		<Tabs.List
			aria-label="Bagian gudang farmasi"
			class="flex-wrap group-data-horizontal/tabs:h-auto"
		>
			{#each tabs as [key, label] (key)}
				<Tabs.Trigger value={key} class="px-3">{label}</Tabs.Trigger>
			{/each}
		</Tabs.List>
	</Tabs.Root>
</div>

{#if canManage && activeStores.length > 0}
	<div class="flex flex-wrap gap-2">
		<Button onclick={() => openForm('receipt')}>Penerimaan barang</Button>
		<Button variant="outline" onclick={() => openForm('grant')}>Hibah masuk</Button>
		<Button variant="outline" onclick={() => openForm('transfer')}>Mutasi antar gudang</Button>
		<Button variant="outline" onclick={() => openForm('out')}>Stok keluar</Button>
		<Button variant="outline" onclick={() => openForm('count')}>Stok opname</Button>
	</div>
{/if}

<FormError message={dialog ? null : failure} />
{#if notice}
	<p class="rounded-md bg-accent px-4 py-3 text-sm text-accent-foreground" role="status">
		{notice}
	</p>
{/if}
{#if stores.length === 0 && canManage && tab !== 'setup'}
	<p class="rounded-md border border-dashed px-4 py-3 text-sm text-muted-foreground">
		Belum ada gudang. Buat gudang dan depo di bagian
		<Button
			variant="link"
			class="h-auto p-0 font-semibold text-primary underline"
			onclick={() => (tab = 'setup')}
		>
			Gudang dan pemasok
		</Button>. Selama belum ada depo rawat jalan, penyerahan resep tidak mengurangi stok.
	</p>
{/if}

{#if tab === 'stock'}
	<Card>
		<div class="mb-3 flex flex-wrap items-end gap-3">
			<Field label="Gudang" id="store-filter">
				<Select id="store-filter" bind:value={storeFilter}>
					<option value="">Semua gudang</option>
					{#each stores as s (s.id)}<option value={s.id}>{s.name}</option>{/each}
				</Select>
			</Field>
			<Field label="Cari obat" id="q">
				<Input id="q" bind:value={q} placeholder="Nama, generik atau kode" />
			</Field>
			<Field label="Stok akhir tanggal" id="stock-on">
				<Input id="stock-on" type="date" max={today()} bind:value={on} />
			</Field>
			<label class="flex min-h-11 items-center gap-2 text-sm">
				<Checkbox bind:checked={lowOnly} /> Hanya stok menipis
			</label>
		</div>
		<DataTable
			columns={['Kode', 'Obat', 'Stok', 'Minimum', 'Kedaluwarsa terdekat', 'Status', '']}
			rows={lines}
			empty="Belum ada obat aktif."
		>
			{#snippet row(l)}
				<Table.Cell class="px-3 py-2 font-mono text-xs">{l.code}</Table.Cell>
				<Table.Cell class="px-3 py-2 font-medium">{l.name} {l.strength ?? ''}</Table.Cell>
				<Table.Cell class="px-3 py-2 tabular-nums">{Number(l.quantity)} {l.unit}</Table.Cell>
				<Table.Cell class="px-3 py-2 text-muted-foreground tabular-nums">
					{Number(l.min_stock)}
				</Table.Cell>
				<Table.Cell class="px-3 py-2">
					{#if l.nearest_expiry}
						<Badge tone={expiryTone(l.nearest_expiry)}>{formatDate(l.nearest_expiry)}</Badge>
					{:else}-{/if}
				</Table.Cell>
				<Table.Cell class="px-3 py-2">
					<span class="flex flex-wrap gap-1">
						<Badge tone={l.low ? 'danger' : 'success'}>{l.low ? 'Menipis' : 'Cukup'}</Badge>
						{#if Number(l.expired) > 0}
							<Badge tone="danger">Kedaluwarsa {Number(l.expired)}</Badge>
						{/if}
					</span>
				</Table.Cell>
				<Table.Cell class="px-3 py-2 text-right">
					<Button size="sm" variant="ghost" onclick={() => details?.show(l, storeFilter)}>
						Rincian
					</Button>
				</Table.Cell>
			{/snippet}
		</DataTable>
	</Card>
{:else if tab === 'requests'}
	<Requests stores={activeStores} {units} {drugs} onsaved={saved} />
{:else if tab === 'documents'}
	<Documents saved={notice} />
{:else if tab === 'planning'}
	<Planning />
{:else if tab === 'setup'}
	<Setup {stores} {suppliers} {units} onchange={loadSetup} />
{/if}

{#if canManage}
	<ReceiptDialog
		bind:open={() => dialog === 'receipt', close}
		stores={activeStores}
		{suppliers}
		{drugs}
		onsaved={saved}
	/>
	<GrantDialog
		bind:open={() => dialog === 'grant', close}
		stores={activeStores}
		{drugs}
		onsaved={saved}
	/>
	<OutDialog
		bind:open={() => dialog === 'out', close}
		stores={activeStores}
		{units}
		{drugs}
		onsaved={saved}
	/>
	<TransferDialog
		bind:open={() => dialog === 'transfer', close}
		stores={activeStores}
		{drugs}
		onsaved={saved}
	/>
	<CountDialog
		bind:open={() => dialog === 'count', close}
		stores={activeStores}
		{drugs}
		onsaved={saved}
	/>
{/if}
<StockDetails bind:this={details} {stores} />
