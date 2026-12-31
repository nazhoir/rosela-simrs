<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Supplies other than drugs: the stock, the requests of the units,
     purchasing and what moved. Units see their own requests only. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, formatRupiah, t } from '@rosela/i18n';
	import {
		Badge,
		Button,
		Card,
		Checkbox,
		DataTable,
		Dialog,
		Field,
		Input,
		Select,
		Table
	} from '@rosela/ui';
	import { resolve } from '$app/paths';
	import { api } from '#lib/api.js';
	import { downloadCsv, toCsv } from '#lib/browser.js';
	import FormActions from '#lib/components/form-actions.svelte';
	import FormError from '#lib/components/form-error.svelte';
	import { formatDate, formatDay } from '#lib/format.js';
	import { given } from '#lib/forms.js';
	import { session } from '#lib/session.svelte.js';
	import { domains, moving, purchasing, type Domain, type Kind } from '#lib/supplies.js';

	const facility_id = session.facilityId!;
	const canRead = session.can('supply.stock.read');
	const canManage = session.can('supply.stock.manage');
	const canRequest = session.can('supply.request.create');
	type View = 'stock' | 'request' | 'purchasing' | 'moving';
	const views: { key: View; label: string }[] = [
		{ key: 'request', label: 'Permintaan unit' },
		...(canRead
			? ([
					{ key: 'stock', label: 'Stok barang' },
					{ key: 'purchasing', label: 'Pengadaan' },
					{ key: 'moving', label: 'Barang masuk dan keluar' }
				] as const)
			: [])
	];
	let view = $state<View>(canRead ? 'stock' : 'request');
	let domain = $state<Domain>('general');
	let kind = $state<Kind | ''>('');
	let status = $state<Schemas['SupplyStatus'] | ''>('');
	let items = $state<Schemas['SupplyItem'][]>([]);
	let documents = $state<Schemas['SupplyDocumentEntry'][]>([]);
	let search = $state('');
	let failure = $state<string | null>(null);

	const kinds = $derived<readonly Kind[]>(
		view === 'request' ? ['request'] : view === 'purchasing' ? purchasing : moving
	);
	const wanted = $derived(search.trim().toLowerCase());
	const shownItems = $derived(
		items.filter((i) => `${i.code} ${i.name} ${i.kind ?? ''}`.toLowerCase().includes(wanted))
	);
	const shownDocuments = $derived(
		documents.filter(
			(d) =>
				kinds.includes(d.kind) &&
				`${d.number} ${d.unit_name ?? ''} ${d.supplier_name ?? ''} ${d.reference_no ?? ''}`
					.toLowerCase()
					.includes(wanted)
		)
	);

	async function load() {
		if (view === 'stock') {
			const { data, error } = await api.GET('/api/v1/facilities/{facility_id}/supplies/items', {
				params: { path: { facility_id }, query: { domain } }
			});
			items = data?.items ?? [];
			failure = data ? null : errorText(error);
		} else {
			const { data, error } = await api.GET('/api/v1/facilities/{facility_id}/supplies/documents', {
				params: {
					path: { facility_id },
					query: { domain, kind: kind || undefined, status: status || undefined }
				}
			});
			documents = data?.items ?? [];
			failure = data ? null : errorText(error);
		}
	}
	$effect(() => {
		void [view, domain, kind, status];
		void load();
	});

	// Adding and changing items.
	const blank = { code: '', name: '', kind: '', unit: '', min_stock: '0', is_active: true };
	let editing = $state(false);
	let edited = $state<string | null>(null);
	let form = $state({ ...blank });
	let formFailure = $state<string | null>(null);
	let busy = $state(false);
	function edit(item?: Schemas['SupplyItem']) {
		edited = item?.id ?? null;
		form = item ? { ...item, kind: item.kind ?? '', min_stock: item.min_stock } : { ...blank };
		formFailure = null;
		editing = true;
	}
	async function saveItem(e: SubmitEvent) {
		e.preventDefault();
		busy = true;
		const body = {
			domain,
			code: form.code,
			name: form.name,
			kind: given(form.kind),
			unit: form.unit,
			min_stock: String(form.min_stock || 0),
			is_active: form.is_active
		};
		const { error } = edited
			? await api.PUT('/api/v1/facilities/{facility_id}/supplies/items/{item_id}', {
					params: { path: { facility_id, item_id: edited } },
					body
				})
			: await api.POST('/api/v1/facilities/{facility_id}/supplies/items', {
					params: { path: { facility_id } },
					body
				});
		busy = false;
		formFailure = error ? errorText(error) : null;
		if (!error) {
			editing = false;
			await load();
		}
	}

	// The stock card of an item.
	let card = $state<{ item: Schemas['SupplyItem']; lines: Schemas['SupplyMovement'][] } | null>(
		null
	);
	let cardOpen = $state(false);
	async function openCard(item: Schemas['SupplyItem']) {
		const { data, error } = await api.GET(
			'/api/v1/facilities/{facility_id}/supplies/items/{item_id}/movements',
			{ params: { path: { facility_id, item_id: item.id } } }
		);
		if (data) {
			card = { item, lines: data.items };
			cardOpen = true;
		} else failure = errorText(error);
	}

	const quantity = (v: string) => Number(v).toLocaleString('id-ID');
	const tone = (s: Schemas['SupplyStatus']) =>
		s === 'submitted' ? 'primary' : s === 'rejected' || s === 'cancelled' ? 'danger' : 'neutral';
	const newDocument = (k: Kind) => `${resolve('/(app)/supplies/new')}?domain=${domain}&kind=${k}`;

	function exportCsv() {
		const rows =
			view === 'stock'
				? [
						[
							'Kode',
							'Barang',
							'Jenis',
							'Satuan',
							'Stok',
							'Stok minimum',
							'Harga rata-rata',
							'Nilai'
						],
						...shownItems.map((i) => [
							i.code,
							i.name,
							i.kind,
							i.unit,
							i.quantity,
							i.min_stock,
							i.unit_cost,
							(Number(i.quantity) * Number(i.unit_cost)).toFixed(2)
						])
					]
				: [
						[
							'Tanggal',
							'Nomor',
							'Jenis',
							'Status',
							'Unit',
							'Pemasok',
							'Rujukan',
							'Nilai',
							'Petugas'
						],
						...shownDocuments.map((d) => [
							d.document_date,
							d.number,
							t(`supply.kind.${d.kind}`),
							t(`supply.status.${d.status}`),
							d.unit_name,
							d.supplier_name,
							d.reference_no,
							d.total,
							d.created_by_name
						])
					];
		downloadCsv(`${view}-${domain}.csv`, toCsv(rows));
	}
</script>

<div>
	<h1 class="text-2xl font-extrabold">{t('nav.supplies')}</h1>
	<p class="text-sm text-muted-foreground">
		Barang nonmedis dan dapur, dari permintaan unit sampai pengadaan. Pengajuan dan pesanan obat
		juga dibuat di sini.
	</p>
</div>

<div class="flex flex-wrap gap-2 print:hidden">
	{#each views as v (v.key)}
		<Button
			size="sm"
			variant={view === v.key ? 'default' : 'outline'}
			aria-pressed={view === v.key}
			onclick={() => {
				view = v.key;
				kind = '';
				status = '';
			}}
		>
			{v.label}
		</Button>
	{/each}
</div>

<div class="flex flex-wrap items-end gap-3 print:hidden">
	<Field label="Logistik" id="domain">
		<Select id="domain" bind:value={domain}>
			{#each domains.filter((d) => d !== 'pharmacy' || view === 'purchasing') as d (d)}
				<option value={d}>{t(`supply.domain.${d}`)}</option>
			{/each}
		</Select>
	</Field>
	{#if view !== 'stock'}
		{#if kinds.length > 1}
			<Field label="Jenis" id="kind">
				<Select id="kind" bind:value={kind}>
					<option value="">Semua</option>
					{#each kinds as k (k)}<option value={k}>{t(`supply.kind.${k}`)}</option>{/each}
				</Select>
			</Field>
		{/if}
		{#if view !== 'moving'}
			<Field label="Status" id="status">
				<Select id="status" bind:value={status}>
					<option value="">Semua</option>
					{#each ['submitted', 'approved', 'open', 'done', 'rejected', 'cancelled'] as const as s (s)}
						<option value={s}>{t(`supply.status.${s}`)}</option>
					{/each}
				</Select>
			</Field>
		{/if}
	{/if}
	<Field label="Cari" id="search"><Input id="search" bind:value={search} /></Field>
	<Button variant="outline" onclick={exportCsv}>Unduh CSV</Button>
	{#if view === 'stock' && canManage}
		<Button onclick={() => edit()}>Tambah barang</Button>
	{:else if view === 'request' && canRequest}
		<Button href={newDocument('request')}>Minta barang</Button>
	{:else if view !== 'stock' && view !== 'request' && canManage}
		{#each domain === 'pharmacy' ? purchasing : kinds as k (k)}
			<Button variant="outline" href={newDocument(k)}>{t(`supply.kind.${k}`)}</Button>
		{/each}
	{/if}
</div>

<FormError message={failure} />

{#if view === 'stock'}
	<Card>
		<DataTable
			columns={['Kode', 'Barang', 'Stok', 'Minimum', 'Harga rata-rata', 'Nilai', '']}
			rows={shownItems}
			empty="Belum ada barang."
		>
			{#snippet row(i)}
				<Table.Cell class="px-3 py-2 font-mono text-xs">{i.code}</Table.Cell>
				<Table.Cell class="px-3 py-2">
					<span class={i.is_active ? 'font-semibold' : 'text-muted-foreground line-through'}>
						{i.name}
					</span>
					<span class="block text-xs text-muted-foreground">{i.kind ?? ''}</span>
				</Table.Cell>
				<Table.Cell class="px-3 py-2 tabular-nums">
					{quantity(i.quantity)}
					{i.unit}
					{#if i.is_active && Number(i.quantity) <= Number(i.min_stock)}
						<Badge tone="danger">Perlu dibeli</Badge>
					{/if}
				</Table.Cell>
				<Table.Cell class="px-3 py-2 tabular-nums">{quantity(i.min_stock)}</Table.Cell>
				<Table.Cell class="px-3 py-2 tabular-nums">{formatRupiah(i.unit_cost)}</Table.Cell>
				<Table.Cell class="px-3 py-2 tabular-nums">
					{formatRupiah(String(Number(i.quantity) * Number(i.unit_cost)))}
				</Table.Cell>
				<Table.Cell class="px-3 py-2">
					<div class="flex gap-1">
						<Button size="sm" variant="ghost" onclick={() => openCard(i)}>Kartu stok</Button>
						{#if canManage}
							<Button size="sm" variant="ghost" onclick={() => edit(i)}>Ubah</Button>
						{/if}
					</div>
				</Table.Cell>
			{/snippet}
		</DataTable>
	</Card>
{:else}
	<Card>
		<DataTable
			columns={['Tanggal', 'Nomor', 'Unit atau pemasok', 'Status', 'Nilai', 'Petugas']}
			rows={shownDocuments}
			empty="Belum ada dokumen."
		>
			{#snippet row(d)}
				<Table.Cell class="px-3 py-2 whitespace-nowrap">{formatDay(d.document_date)}</Table.Cell>
				<Table.Cell class="px-3 py-2">
					<a
						class="font-semibold text-primary underline"
						href={resolve('/(app)/supplies/[documentId]', { documentId: d.id })}
					>
						{d.number}
					</a>
					<span class="block text-xs text-muted-foreground">{t(`supply.kind.${d.kind}`)}</span>
				</Table.Cell>
				<Table.Cell class="px-3 py-2">{d.supplier_name ?? d.unit_name ?? '-'}</Table.Cell>
				<Table.Cell class="px-3 py-2">
					<Badge tone={tone(d.status)}>{t(`supply.status.${d.status}`)}</Badge>
					{#if d.urgent}<Badge tone="danger">Segera</Badge>{/if}
				</Table.Cell>
				<Table.Cell class="px-3 py-2 tabular-nums">
					{Number(d.total) ? formatRupiah(d.total) : ''}
				</Table.Cell>
				<Table.Cell class="px-3 py-2">{d.created_by_name}</Table.Cell>
			{/snippet}
		</DataTable>
	</Card>
{/if}

<Dialog
	bind:open={editing}
	title={edited ? 'Ubah barang' : 'Tambah barang'}
	error={formFailure}
	size="sm"
>
	<form class="grid gap-4" onsubmit={saveItem}>
		<Field label="Kode" id="code"><Input id="code" bind:value={form.code} required /></Field>
		<Field label="Nama barang" id="name"><Input id="name" bind:value={form.name} required /></Field>
		<Field label="Jenis (opsional)" id="item-kind">
			<Input id="item-kind" bind:value={form.kind} placeholder="ATK, linen, bahan kering" />
		</Field>
		<Field label="Satuan" id="item-unit">
			<Input id="item-unit" bind:value={form.unit} required placeholder="rim, buah, kg" />
		</Field>
		<Field label="Stok minimum" id="min-stock">
			<Input id="min-stock" type="number" min="0" step="0.01" bind:value={form.min_stock} />
		</Field>
		<label class="flex items-center gap-2 text-sm">
			<Checkbox bind:checked={form.is_active} />
			Masih dipakai
		</label>
		<FormActions loading={busy} oncancel={() => (editing = false)} />
	</form>
</Dialog>

<Dialog bind:open={cardOpen} title="Kartu stok: {card?.item.name ?? ''}" size="lg">
	<div class="max-h-[65vh] overflow-y-auto">
		<DataTable
			columns={['Tanggal', 'Dokumen', 'Unit atau pemasok', 'Jumlah', 'Sisa']}
			rows={card?.lines ?? []}
			empty="Belum ada mutasi."
		>
			{#snippet row(m)}
				<Table.Cell class="px-3 py-2 whitespace-nowrap">{formatDate(m.created_at)}</Table.Cell>
				<Table.Cell class="px-3 py-2">
					{m.number}
					<span class="block text-xs text-muted-foreground">
						{t(`supply.kind.${m.document_kind}`)}
					</span>
				</Table.Cell>
				<Table.Cell class="px-3 py-2">{m.supplier_name ?? m.unit_name ?? '-'}</Table.Cell>
				<Table.Cell class="px-3 py-2 tabular-nums">
					{Number(m.quantity) > 0 ? '+' : ''}{quantity(m.quantity)}
				</Table.Cell>
				<Table.Cell class="px-3 py-2 tabular-nums">{quantity(m.balance_after)}</Table.Cell>
			{/snippet}
		</DataTable>
	</div>
</Dialog>
