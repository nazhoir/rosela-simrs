<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- The pharmacy store: stock per store, goods received, transfers between
     stores, stock counts (stok opname), the stock card and the setup of
     stores and suppliers. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { storeForm, storeKind, supplierForm } from '@rosela/forms';
	import { errorText, formatDateTime, formatRupiah, t } from '@rosela/i18n';
	import { Badge, Button, Card, DataTable, Dialog, Field, Input, Select } from '@rosela/ui';
	import { api } from '#lib/api.js';
	import FormActions from '#lib/components/form-actions.svelte';
	import FormError from '#lib/components/form-error.svelte';
	import { formatDate } from '#lib/format.js';
	import { validate } from '#lib/forms.js';
	import { session } from '#lib/session.svelte.js';

	type Tab = 'stock' | 'documents' | 'setup';
	type Form = 'receipt' | 'transfer' | 'count' | 'store' | 'supplier';
	const facility_id = session.facilityId!;
	const canManage = session.can('pharmacy.stock.manage');
	const tabs: [Tab, string][] = [
		['stock', 'Stok'],
		['documents', 'Riwayat dokumen'],
		...(canManage ? ([['setup', 'Gudang dan pemasok']] as [Tab, string][]) : [])
	];
	let tab = $state<Tab>('stock');
	let failure = $state<string | null>(null);
	let notice = $state<string | null>(null);
	let busy = $state(false);
	let dialog = $state<Form | null>(null);

	let stores = $state<Schemas['Store'][]>([]);
	let suppliers = $state<Schemas['Supplier'][]>([]);
	let drugs = $state<Schemas['Drug'][]>([]);
	const activeStores = $derived(stores.filter((s) => s.is_active));
	const storeName = (id: string) => stores.find((s) => s.id === id)?.name ?? '-';
	const drugName = (id: string) => {
		const d = drugs.find((x) => x.id === id);
		return d ? `${d.name} ${d.strength ?? ''}`.trim() : '-';
	};

	async function loadSetup() {
		const [s, p, d] = await Promise.all([
			api.GET('/api/v1/facilities/{facility_id}/pharmacy/stores', {
				params: { path: { facility_id } }
			}),
			api.GET('/api/v1/facilities/{facility_id}/pharmacy/suppliers', {
				params: { path: { facility_id } }
			}),
			api.GET('/api/v1/facilities/{facility_id}/drugs', { params: { path: { facility_id } } })
		]);
		if (s.data) stores = s.data.items;
		if (p.data) suppliers = p.data.items;
		if (d.data) drugs = d.data.items;
		failure = s.error ? errorText(s.error) : null;
	}
	$effect(() => {
		loadSetup();
	});

	function openForm(form: Form) {
		// The batches load when a drug is picked, so an empty list starts unpicked.
		if (transferLines.length === 0) transferDrug = '';
		if (countLines.length === 0) countDrug = '';
		notice = null;
		failure = null;
		dialog = form;
	}

	function done(message: string) {
		notice = message;
		failure = null;
		dialog = null;
	}

	// ----- stock ---------------------------------------------------------------
	let storeFilter = $state('');
	let q = $state('');
	let lowOnly = $state(false);
	let lines = $state<Schemas['StockLine'][]>([]);
	let selected = $state<Schemas['StockLine'] | null>(null);
	let lots = $state<Schemas['StockLot'][]>([]);
	let cardStore = $state('');
	let card = $state<Schemas['LedgerLine'][]>([]);

	async function loadStock() {
		const { data, error } = await api.GET('/api/v1/facilities/{facility_id}/pharmacy/stock', {
			params: {
				path: { facility_id },
				query: { store_id: storeFilter || undefined, q: q.trim() || undefined, low: lowOnly }
			}
		});
		if (data) lines = data.items;
		else failure = errorText(error);
	}
	$effect(() => {
		void storeFilter;
		void q;
		void lowOnly;
		const timer = setTimeout(loadStock, 250);
		return () => clearTimeout(timer);
	});

	async function open(line: Schemas['StockLine']) {
		selected = line;
		cardStore = storeFilter || activeStores[0]?.id || '';
		const { data } = await api.GET(
			'/api/v1/facilities/{facility_id}/pharmacy/stock/{drug_id}/lots',
			{ params: { path: { facility_id, drug_id: line.drug_id } } }
		);
		lots = data?.items ?? [];
	}
	$effect(() => {
		if (!selected || !cardStore) {
			card = [];
			return;
		}
		const drug_id = selected.drug_id;
		api
			.GET('/api/v1/facilities/{facility_id}/pharmacy/stock/{drug_id}/ledger', {
				params: { path: { facility_id, drug_id }, query: { store_id: cardStore } }
			})
			.then(({ data }) => (card = data?.items ?? []));
	});

	function expiryTone(day: string | null | undefined): 'neutral' | 'danger' {
		if (!day) return 'neutral';
		const days = (new Date(`${day}T00:00:00Z`).getTime() - Date.now()) / 86_400_000;
		return days < 90 ? 'danger' : 'neutral';
	}

	// ----- goods received --------------------------------------------------------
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
			done(`Penerimaan ${data.document.number} tersimpan.`);
			receipt = { ...receipt, invoice_no: '', note: '', items: [blankReceiptLine()] };
			await loadStock();
		}
	}

	// ----- batches of a store, for transfers and stock counts ------------------------
	async function lotsIn(store_id: string, drug_id: string): Promise<Schemas['StockLot'][]> {
		if (!store_id || !drug_id) return [];
		const { data } = await api.GET(
			'/api/v1/facilities/{facility_id}/pharmacy/stock/{drug_id}/lots',
			{ params: { path: { facility_id, drug_id }, query: { store_id } } }
		);
		return data?.items ?? [];
	}

	// ----- transfers -------------------------------------------------------------
	type PickLine = { drug_id: string; lot: Schemas['StockLot']; quantity: string; reason: string };
	let transfer = $state({ from_store_id: '', to_store_id: '', note: '' });
	let transferDrug = $state('');
	let transferLots = $state<Schemas['StockLot'][]>([]);
	let transferLines = $state<PickLine[]>([]);
	$effect(() => {
		const store = transfer.from_store_id;
		const drug = transferDrug;
		lotsIn(store, drug).then((l) => (transferLots = l.filter((x) => !x.expired)));
	});
	function pick(target: PickLine[], drug_id: string, lot: Schemas['StockLot']) {
		if (target.some((l) => l.lot.batch_id === lot.batch_id)) return target;
		return [...target, { drug_id, lot, quantity: '', reason: '' }];
	}

	async function saveTransfer(e: SubmitEvent) {
		e.preventDefault();
		busy = true;
		const { data, error } = await api.POST('/api/v1/facilities/{facility_id}/pharmacy/transfers', {
			params: { path: { facility_id } },
			body: {
				...transfer,
				note: transfer.note || undefined,
				items: transferLines.map((l) => ({ batch_id: l.lot.batch_id, quantity: l.quantity }))
			}
		});
		busy = false;
		if (error) failure = errorText(error);
		else {
			done(`Mutasi ${data.document.number} tersimpan.`);
			transferLines = [];
			transferDrug = '';
			await loadStock();
		}
	}

	// ----- stock counts ------------------------------------------------------------
	let count = $state({ store_id: '', note: '' });
	let countDrug = $state('');
	let countLines = $state<PickLine[]>([]);
	$effect(() => {
		const store = count.store_id;
		const drug = countDrug;
		if (!store || !drug) return;
		lotsIn(store, drug).then((found) => {
			let next = countLines;
			for (const lot of found) next = pick(next, drug, lot);
			countLines = next.map((l) =>
				l.quantity === '' && l.drug_id === drug ? { ...l, quantity: l.lot.quantity } : l
			);
		});
	});

	async function saveCount(e: SubmitEvent) {
		e.preventDefault();
		busy = true;
		const { data, error } = await api.POST(
			'/api/v1/facilities/{facility_id}/pharmacy/stock-counts',
			{
				params: { path: { facility_id } },
				body: {
					...count,
					note: count.note || undefined,
					items: countLines.map((l) => ({
						batch_id: l.lot.batch_id,
						counted_qty: l.quantity,
						reason: l.reason || undefined
					}))
				}
			}
		);
		busy = false;
		if (error) failure = errorText(error);
		else {
			done(`Stok opname ${data.document.number} tersimpan.`);
			countLines = [];
			countDrug = '';
			await loadStock();
		}
	}

	// ----- documents -------------------------------------------------------------
	let documents = $state<Schemas['StockDocumentEntry'][]>([]);
	let shown = $state<Schemas['StockDocumentDetail'] | null>(null);
	$effect(() => {
		void notice;
		if (tab !== 'documents') return;
		api
			.GET('/api/v1/facilities/{facility_id}/pharmacy/stock-documents', {
				params: { path: { facility_id } }
			})
			.then(({ data }) => (documents = data?.items ?? []));
	});
	async function showDocument(id: string) {
		const { data } = await api.GET(
			'/api/v1/facilities/{facility_id}/pharmacy/stock-documents/{document_id}',
			{ params: { path: { facility_id, document_id: id } } }
		);
		shown = data ?? null;
	}

	// ----- stores and suppliers ----------------------------------------------------
	const emptyStore = { code: '', name: '', kind: 'dispensary', serves_outpatient: false };
	let storeEdit = $state<string | null>(null);
	let store = $state({ ...emptyStore });
	let storeErrors = $state<Record<string, string>>({});
	async function saveStore(e: SubmitEvent) {
		e.preventDefault();
		const v = validate(storeForm, store);
		storeErrors = v.errors ?? {};
		if (!v.data) return;
		busy = true;
		const current = stores.find((s) => s.id === storeEdit);
		const body = { ...v.data, is_active: current?.is_active ?? true };
		const { error } = storeEdit
			? await api.PUT('/api/v1/facilities/{facility_id}/pharmacy/stores/{store_id}', {
					params: { path: { facility_id, store_id: storeEdit } },
					body
				})
			: await api.POST('/api/v1/facilities/{facility_id}/pharmacy/stores', {
					params: { path: { facility_id } },
					body
				});
		busy = false;
		if (error) failure = errorText(error);
		else {
			dialog = null;
			await loadSetup();
		}
	}
	function startStore(s?: Schemas['Store']) {
		storeErrors = {};
		storeEdit = s?.id ?? null;
		store = s
			? { code: s.code, name: s.name, kind: s.kind, serves_outpatient: s.serves_outpatient }
			: { ...emptyStore };
		openForm('store');
	}
	async function toggleStore(s: Schemas['Store']) {
		const { error } = await api.PUT('/api/v1/facilities/{facility_id}/pharmacy/stores/{store_id}', {
			params: { path: { facility_id, store_id: s.id } },
			body: {
				...s,
				is_active: !s.is_active,
				serves_outpatient: s.is_active ? false : s.serves_outpatient
			}
		});
		if (error) failure = errorText(error);
		else await loadSetup();
	}

	const emptySupplier = { code: '', name: '', phone: '', address: '' };
	let supplierEdit = $state<string | null>(null);
	let supplier = $state({ ...emptySupplier });
	let supplierErrors = $state<Record<string, string>>({});
	function startSupplier(s?: Schemas['Supplier']) {
		supplierErrors = {};
		supplierEdit = s?.id ?? null;
		supplier = s
			? { code: s.code, name: s.name, phone: s.phone ?? '', address: s.address ?? '' }
			: { ...emptySupplier };
		openForm('supplier');
	}
	async function saveSupplier(e: SubmitEvent) {
		e.preventDefault();
		const v = validate(supplierForm, supplier);
		supplierErrors = v.errors ?? {};
		if (!v.data) return;
		busy = true;
		const current = suppliers.find((s) => s.id === supplierEdit);
		const body = { ...v.data, is_active: current?.is_active ?? true };
		const { error } = supplierEdit
			? await api.PUT('/api/v1/facilities/{facility_id}/pharmacy/suppliers/{supplier_id}', {
					params: { path: { facility_id, supplier_id: supplierEdit } },
					body
				})
			: await api.POST('/api/v1/facilities/{facility_id}/pharmacy/suppliers', {
					params: { path: { facility_id } },
					body
				});
		busy = false;
		if (error) failure = errorText(error);
		else {
			dialog = null;
			await loadSetup();
		}
	}
</script>

<div class="flex flex-wrap items-end justify-between gap-4">
	<div>
		<h1 class="text-2xl font-extrabold">{t('nav.stock')}</h1>
		<p class="text-sm text-muted-foreground">
			Stok per gudang dan batch. Resep rawat jalan mengambil stok dari depo yang melayani rawat
			jalan, batch yang kedaluwarsa paling awal lebih dulu.
		</p>
	</div>
	<div class="flex flex-wrap gap-1.5" role="tablist" aria-label="Bagian gudang farmasi">
		{#each tabs as [key, label] (key)}
			<Button
				size="sm"
				role="tab"
				aria-selected={tab === key}
				variant={tab === key ? 'default' : 'outline'}
				onclick={() => {
					tab = key;
					notice = null;
				}}
			>
				{label}
			</Button>
		{/each}
	</div>
</div>

{#if canManage && activeStores.length > 0}
	<div class="flex flex-wrap gap-2">
		<Button onclick={() => openForm('receipt')}>Penerimaan barang</Button>
		<Button variant="outline" onclick={() => openForm('transfer')}>Mutasi antar gudang</Button>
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
		<button class="font-semibold text-primary underline" onclick={() => (tab = 'setup')}>
			Gudang dan pemasok
		</button>. Selama belum ada depo rawat jalan, penyerahan resep tidak mengurangi stok.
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
			<label class="flex min-h-11 items-center gap-2 text-sm">
				<input type="checkbox" bind:checked={lowOnly} /> Hanya stok menipis
			</label>
		</div>
		<DataTable
			columns={['Kode', 'Obat', 'Stok', 'Minimum', 'Kedaluwarsa terdekat', 'Status', '']}
			rows={lines}
			empty="Belum ada obat aktif."
		>
			{#snippet row(l)}
				<td class="px-3 py-2 font-mono text-xs">{l.code}</td>
				<td class="px-3 py-2 font-medium">{l.name} {l.strength ?? ''}</td>
				<td class="px-3 py-2 tabular-nums">{Number(l.quantity)} {l.unit}</td>
				<td class="px-3 py-2 text-muted-foreground tabular-nums">{Number(l.min_stock)}</td>
				<td class="px-3 py-2">
					{#if l.nearest_expiry}
						<Badge tone={expiryTone(l.nearest_expiry)}>{formatDate(l.nearest_expiry)}</Badge>
					{:else}-{/if}
				</td>
				<td class="px-3 py-2">
					<span class="flex flex-wrap gap-1">
						<Badge tone={l.low ? 'danger' : 'success'}>{l.low ? 'Menipis' : 'Cukup'}</Badge>
						{#if Number(l.expired) > 0}
							<Badge tone="danger">Kedaluwarsa {Number(l.expired)}</Badge>
						{/if}
					</span>
				</td>
				<td class="px-3 py-2 text-right">
					<Button size="sm" variant="ghost" onclick={() => open(l)}>Rincian</Button>
				</td>
			{/snippet}
		</DataTable>
	</Card>
{:else if tab === 'documents'}
	<Card>
		<DataTable
			columns={['Waktu', 'Nomor', 'Jenis', 'Gudang', 'Pemasok / tujuan', 'Baris', 'Petugas', '']}
			rows={documents}
			empty="Belum ada penerimaan, mutasi atau stok opname."
		>
			{#snippet row(d)}
				<td class="px-3 py-2 text-xs">{formatDateTime(d.created_at)}</td>
				<td class="px-3 py-2 font-mono text-xs">{d.number}</td>
				<td class="px-3 py-2">{t(`stock_document.${d.kind}`)}</td>
				<td class="px-3 py-2">{d.store_name}</td>
				<td class="px-3 py-2">{d.other_name ?? '-'}{d.reference ? ` · ${d.reference}` : ''}</td>
				<td class="px-3 py-2 tabular-nums">{d.item_count}</td>
				<td class="px-3 py-2">{d.user_name}</td>
				<td class="px-3 py-2 text-right">
					<Button size="sm" variant="ghost" onclick={() => showDocument(d.id)}>Lihat</Button>
				</td>
			{/snippet}
		</DataTable>
	</Card>
{:else if tab === 'setup'}
	<div class="grid gap-4 lg:grid-cols-2">
		<Card
			title="Gudang dan depo"
			description="Gudang menerima barang dari pemasok. Depo melayani pasien; satu depo bisa ditandai melayani rawat jalan."
		>
			{#snippet actions()}
				<Button size="sm" onclick={() => startStore()}>Tambah gudang</Button>
			{/snippet}
			<div>
				<DataTable columns={['Kode', 'Nama', 'Jenis', 'Status', '']} rows={stores}>
					{#snippet row(s)}
						<td class="px-3 py-2 font-mono text-xs">{s.code}</td>
						<td class="px-3 py-2">
							{s.name}
							{#if s.serves_outpatient}<Badge tone="primary">Rawat jalan</Badge>{/if}
						</td>
						<td class="px-3 py-2">{t(`store.kind.${s.kind}`)}</td>
						<td class="px-3 py-2">
							<Badge tone={s.is_active ? 'success' : 'neutral'}>
								{s.is_active ? 'Aktif' : 'Nonaktif'}
							</Badge>
						</td>
						<td class="px-3 py-2 text-right">
							<Button size="sm" variant="ghost" onclick={() => startStore(s)}>Ubah</Button>
							<Button size="sm" variant="ghost" onclick={() => toggleStore(s)}>
								{s.is_active ? 'Nonaktifkan' : 'Aktifkan'}
							</Button>
						</td>
					{/snippet}
				</DataTable>
			</div>
		</Card>
		<Card title="Pemasok" description="Pedagang besar farmasi (PBF) atau distributor.">
			{#snippet actions()}
				<Button size="sm" onclick={() => startSupplier()}>Tambah pemasok</Button>
			{/snippet}
			<div>
				<DataTable columns={['Kode', 'Nama', 'Telepon', '']} rows={suppliers}>
					{#snippet row(s)}
						<td class="px-3 py-2 font-mono text-xs">{s.code}</td>
						<td class="px-3 py-2">{s.name}</td>
						<td class="px-3 py-2">{s.phone ?? '-'}</td>
						<td class="px-3 py-2 text-right">
							<Button size="sm" variant="ghost" onclick={() => startSupplier(s)}>Ubah</Button>
						</td>
					{/snippet}
				</DataTable>
			</div>
		</Card>
	</div>
{/if}

<Dialog
	open={dialog === 'receipt'}
	title="Penerimaan barang"
	description="Catat obat dari pemasok sesuai faktur. Setiap batch dicatat dengan tanggal kedaluwarsanya."
	size="xl"
	error={failure}
	onclose={() => {
		dialog = null;
		failure = null;
	}}
>
	<form class="grid gap-4" onsubmit={saveReceipt} novalidate>
		<div class="grid gap-4 sm:grid-cols-2">
			<Field label="Diterima di" id="r-store">
				<Select id="r-store" bind:value={receipt.store_id} required>
					<option value="" disabled>Pilih gudang</option>
					{#each activeStores as s (s.id)}<option value={s.id}>{s.name}</option>{/each}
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
			<table class="w-full min-w-200 text-left text-sm">
				<thead class="border-b text-muted-foreground">
					<tr>
						<th class="px-2 py-2 font-medium">Obat</th>
						<th class="px-2 py-2 font-medium">No. batch</th>
						<th class="px-2 py-2 font-medium">Kedaluwarsa</th>
						<th class="px-2 py-2 font-medium">Jumlah</th>
						<th class="px-2 py-2 font-medium">Harga beli satuan</th>
						<th></th>
					</tr>
				</thead>
				<tbody>
					{#each receipt.items as line, i (i)}
						<tr>
							<td class="px-2 py-1.5">
								<Select bind:value={line.drug_id} aria-label="Obat baris {i + 1}">
									<option value="" disabled>Pilih obat</option>
									{#each drugs as d (d.id)}<option value={d.id}>{drugName(d.id)}</option>{/each}
								</Select>
							</td>
							<td class="px-2 py-1.5">
								<Input bind:value={line.batch_no} aria-label="Nomor batch baris {i + 1}" />
							</td>
							<td class="px-2 py-1.5">
								<Input
									type="date"
									bind:value={line.expiry_date}
									aria-label="Kedaluwarsa baris {i + 1}"
								/>
							</td>
							<td class="px-2 py-1.5">
								<Input
									bind:value={line.quantity}
									inputmode="decimal"
									aria-label="Jumlah baris {i + 1}"
								/>
							</td>
							<td class="px-2 py-1.5">
								<Input
									bind:value={line.unit_cost}
									inputmode="decimal"
									aria-label="Harga beli baris {i + 1}"
								/>
							</td>
							<td class="px-2 py-1.5 text-right">
								{#if receipt.items.length > 1}
									<Button
										size="sm"
										variant="ghost"
										onclick={() => (receipt.items = receipt.items.filter((_, j) => j !== i))}
									>
										Hapus
									</Button>
								{/if}
							</td>
						</tr>
					{/each}
				</tbody>
			</table>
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
		<FormActions label="Simpan penerimaan" loading={busy} oncancel={() => (dialog = null)} />
	</form>
</Dialog>

<Dialog
	open={dialog === 'transfer'}
	title="Mutasi antar gudang"
	description="Pindahkan batch dari gudang ke depo. Stok langsung berkurang di asal dan bertambah di tujuan."
	size="lg"
	error={failure}
	onclose={() => {
		dialog = null;
		failure = null;
	}}
>
	<form class="grid gap-4" onsubmit={saveTransfer} novalidate>
		<div class="grid gap-4 sm:grid-cols-3">
			<Field label="Dari" id="t-from">
				<Select
					id="t-from"
					bind:value={transfer.from_store_id}
					onchange={() => (transferLines = [])}
				>
					<option value="" disabled>Pilih gudang asal</option>
					{#each activeStores as s (s.id)}<option value={s.id}>{s.name}</option>{/each}
				</Select>
			</Field>
			<Field label="Ke" id="t-to">
				<Select id="t-to" bind:value={transfer.to_store_id}>
					<option value="" disabled>Pilih gudang tujuan</option>
					{#each activeStores.filter((s) => s.id !== transfer.from_store_id) as s (s.id)}
						<option value={s.id}>{s.name}</option>
					{/each}
				</Select>
			</Field>
			<Field label="Obat" id="t-drug">
				<Select id="t-drug" bind:value={transferDrug} disabled={!transfer.from_store_id}>
					<option value="">Pilih obat untuk melihat batch</option>
					{#each drugs as d (d.id)}<option value={d.id}>{drugName(d.id)}</option>{/each}
				</Select>
			</Field>
		</div>
		{#if transferDrug}
			<div class="flex flex-wrap gap-2">
				{#each transferLots as lot (lot.batch_id)}
					<Button
						size="sm"
						variant="outline"
						onclick={() => (transferLines = pick(transferLines, transferDrug, lot))}
					>
						{lot.batch_no} · {formatDate(lot.expiry_date)} · {Number(lot.quantity)}
					</Button>
				{:else}
					<p class="text-sm text-muted-foreground">Tidak ada stok obat ini di gudang asal.</p>
				{/each}
			</div>
		{/if}
		<DataTable
			columns={['Obat', 'Batch', 'Tersedia', 'Dipindahkan', '']}
			rows={transferLines}
			empty="Pilih obat lalu klik batch yang akan dipindahkan."
		>
			{#snippet row(l)}
				<td class="px-3 py-2">{drugName(l.drug_id)}</td>
				<td class="px-3 py-2 font-mono text-xs">{l.lot.batch_no}</td>
				<td class="px-3 py-2 tabular-nums">{Number(l.lot.quantity)}</td>
				<td class="px-3 py-2">
					<Input bind:value={l.quantity} inputmode="decimal" aria-label="Jumlah dipindahkan" />
				</td>
				<td class="px-3 py-2 text-right">
					<Button
						size="sm"
						variant="ghost"
						onclick={() => (transferLines = transferLines.filter((x) => x !== l))}
					>
						Hapus
					</Button>
				</td>
			{/snippet}
		</DataTable>
		<Field label="Catatan" id="t-note"><Input id="t-note" bind:value={transfer.note} /></Field>
		<FormActions
			label="Simpan mutasi"
			loading={busy}
			disabled={transferLines.length === 0}
			oncancel={() => (dialog = null)}
		/>
	</form>
</Dialog>

<Dialog
	open={dialog === 'count'}
	title="Stok opname"
	description="Hitung fisik per batch. Selisih dengan stok sistem dicatat sebagai penyesuaian dan wajib diberi alasan, misalnya rusak atau kedaluwarsa."
	size="xl"
	error={failure}
	onclose={() => {
		dialog = null;
		failure = null;
	}}
>
	<form class="grid gap-4" onsubmit={saveCount} novalidate>
		<div class="grid gap-4 sm:grid-cols-2">
			<Field label="Gudang" id="c-store">
				<Select id="c-store" bind:value={count.store_id} onchange={() => (countLines = [])}>
					<option value="" disabled>Pilih gudang</option>
					{#each activeStores as s (s.id)}<option value={s.id}>{s.name}</option>{/each}
				</Select>
			</Field>
			<Field label="Tambah obat" id="c-drug">
				<Select id="c-drug" bind:value={countDrug} disabled={!count.store_id}>
					<option value="">Pilih obat yang dihitung</option>
					{#each drugs as d (d.id)}<option value={d.id}>{drugName(d.id)}</option>{/each}
				</Select>
			</Field>
		</div>
		<DataTable
			columns={['Obat', 'Batch', 'Kedaluwarsa', 'Stok sistem', 'Hasil hitung', 'Alasan selisih']}
			rows={countLines}
			empty="Pilih obat; semua batch yang ada di gudang ini akan tampil."
		>
			{#snippet row(l)}
				<td class="px-3 py-2">{drugName(l.drug_id)}</td>
				<td class="px-3 py-2 font-mono text-xs">{l.lot.batch_no}</td>
				<td class="px-3 py-2">
					<Badge tone={l.lot.expired ? 'danger' : 'neutral'}>
						{formatDate(l.lot.expiry_date)}
					</Badge>
				</td>
				<td class="px-3 py-2 tabular-nums">{Number(l.lot.quantity)}</td>
				<td class="px-3 py-2">
					<Input bind:value={l.quantity} inputmode="decimal" aria-label="Hasil hitung" />
				</td>
				<td class="px-3 py-2">
					<Input
						bind:value={l.reason}
						aria-label="Alasan selisih"
						placeholder={Number(l.quantity) === Number(l.lot.quantity) ? '' : 'Wajib diisi'}
					/>
				</td>
			{/snippet}
		</DataTable>
		<Field label="Catatan" id="c-note"><Input id="c-note" bind:value={count.note} /></Field>
		<FormActions
			label="Posting stok opname"
			loading={busy}
			disabled={countLines.length === 0}
			oncancel={() => (dialog = null)}
		/>
	</form>
</Dialog>

<Dialog
	open={dialog === 'store'}
	title={storeEdit ? 'Ubah gudang' : 'Tambah gudang atau depo'}
	error={failure}
	onclose={() => {
		dialog = null;
		failure = null;
	}}
>
	<form class="grid gap-4" onsubmit={saveStore} novalidate>
		<div class="grid gap-4 sm:grid-cols-2">
			<Field label="Kode" id="s-code" error={storeErrors.code}>
				<Input id="s-code" bind:value={store.code} disabled={!!storeEdit} />
			</Field>
			<Field label="Nama" id="s-name" error={storeErrors.name}>
				<Input id="s-name" bind:value={store.name} />
			</Field>
			<Field label="Jenis" id="s-kind">
				<Select id="s-kind" bind:value={store.kind}>
					{#each storeKind.options as k (k)}<option value={k}>
							{t(`store.kind.${k}`)}
						</option>{/each}
				</Select>
			</Field>
			<label class="flex min-h-11 items-center gap-2 self-end text-sm">
				<input type="checkbox" bind:checked={store.serves_outpatient} /> Melayani resep rawat jalan
			</label>
		</div>
		<FormActions
			label={storeEdit ? t('action.save') : t('action.add')}
			loading={busy}
			oncancel={() => (dialog = null)}
		/>
	</form>
</Dialog>

<Dialog
	open={dialog === 'supplier'}
	title={supplierEdit ? 'Ubah pemasok' : 'Tambah pemasok'}
	error={failure}
	onclose={() => {
		dialog = null;
		failure = null;
	}}
>
	<form class="grid gap-4" onsubmit={saveSupplier} novalidate>
		<div class="grid gap-4 sm:grid-cols-2">
			<Field label="Kode" id="p-code" error={supplierErrors.code}>
				<Input id="p-code" bind:value={supplier.code} disabled={!!supplierEdit} />
			</Field>
			<Field label="Nama" id="p-name" error={supplierErrors.name}>
				<Input id="p-name" bind:value={supplier.name} />
			</Field>
			<Field label="Telepon" id="p-phone" error={supplierErrors.phone}>
				<Input id="p-phone" bind:value={supplier.phone} />
			</Field>
			<Field label="Alamat" id="p-address" error={supplierErrors.address}>
				<Input id="p-address" bind:value={supplier.address} />
			</Field>
		</div>
		<FormActions
			label={supplierEdit ? t('action.save') : t('action.add')}
			loading={busy}
			oncancel={() => (dialog = null)}
		/>
	</form>
</Dialog>

<Dialog
	open={!!selected}
	title="{selected?.name ?? ''} {selected?.strength ?? ''}"
	size="xl"
	onclose={() => (selected = null)}
>
	<div class="grid gap-4 lg:grid-cols-2">
		<Card title="Batch" description="Stok per gudang, urut kedaluwarsa.">
			<DataTable columns={['Gudang', 'Batch', 'Kedaluwarsa', 'Jumlah']} rows={lots}>
				{#snippet row(l)}
					<td class="px-3 py-2">{storeName(l.store_id)}</td>
					<td class="px-3 py-2 font-mono text-xs">{l.batch_no}</td>
					<td class="px-3 py-2">
						<Badge tone={l.expired ? 'danger' : expiryTone(l.expiry_date)}>
							{formatDate(l.expiry_date)}
						</Badge>
					</td>
					<td class="px-3 py-2 tabular-nums">{Number(l.quantity)}</td>
				{/snippet}
			</DataTable>
		</Card>
		<Card title="Kartu stok" description="Setiap keluar masuk tercatat dan tidak bisa diubah.">
			<Field label="Gudang" id="card-store">
				<Select id="card-store" bind:value={cardStore}>
					{#each stores as s (s.id)}<option value={s.id}>{s.name}</option>{/each}
				</Select>
			</Field>
			<div class="mt-3">
				<DataTable
					columns={['Waktu', 'Jenis', 'Dokumen', 'Batch', 'Jumlah', 'Saldo']}
					rows={card}
					empty="Belum ada mutasi di gudang ini."
				>
					{#snippet row(m)}
						<td class="px-3 py-2 text-xs">{formatDateTime(m.created_at)}</td>
						<td class="px-3 py-2">{t(`movement.kind.${m.kind}`)}</td>
						<td class="px-3 py-2 font-mono text-xs">{m.reference_no}</td>
						<td class="px-3 py-2 font-mono text-xs">{m.batch_no}</td>
						<td
							class="px-3 py-2 tabular-nums {Number(m.quantity) < 0
								? 'text-destructive'
								: 'text-foreground'}"
						>
							{Number(m.quantity) > 0 ? '+' : ''}{Number(m.quantity)}
						</td>
						<td class="px-3 py-2 tabular-nums">{Number(m.balance_after)}</td>
					{/snippet}
				</DataTable>
			</div>
		</Card>
	</div>
</Dialog>

<Dialog
	open={!!shown}
	title={shown ? `${t(`stock_document.${shown.document.kind}`)} ${shown.document.number}` : ''}
	description={shown?.document.note ?? undefined}
	size="lg"
	onclose={() => (shown = null)}
>
	{#if shown}
		<DataTable
			columns={['Obat', 'Batch', 'Kedaluwarsa', 'Jumlah', 'Stok sistem', 'Harga beli', 'Alasan']}
			rows={shown.lines}
		>
			{#snippet row(l)}
				<td class="px-3 py-2">{l.drug_name}</td>
				<td class="px-3 py-2 font-mono text-xs">{l.batch_no}</td>
				<td class="px-3 py-2">{formatDate(l.expiry_date)}</td>
				<td class="px-3 py-2 tabular-nums">{Number(l.quantity)} {l.unit}</td>
				<td class="px-3 py-2 tabular-nums">{l.system_qty ? Number(l.system_qty) : '-'}</td>
				<td class="px-3 py-2 tabular-nums">{l.unit_cost ? formatRupiah(l.unit_cost) : '-'}</td>
				<td class="px-3 py-2">{l.reason ?? '-'}</td>
			{/snippet}
		</DataTable>
	{/if}
</Dialog>
