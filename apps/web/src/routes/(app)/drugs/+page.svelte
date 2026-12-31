<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- The facility's formulary: what a doctor can prescribe, its price and
     the minimum stock below which the pharmacy store shows it as low. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { drugClass, drugForm, drugFormKind, drugKind } from '@rosela/forms';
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
	import { api } from '#lib/api.js';
	import ActiveBadge from '#lib/components/active-badge.svelte';
	import FormActions from '#lib/components/form-actions.svelte';
	import FormError from '#lib/components/form-error.svelte';
	import { validate } from '#lib/forms.js';
	import { session } from '#lib/session.svelte.js';
	import PricingDialog from './pricing-dialog.svelte';

	const facility_id = session.facilityId!;
	const empty = {
		code: '',
		name: '',
		generic_name: '',
		form: 'tablet',
		strength: '',
		unit: 'tablet',
		price: '',
		kfa_code: '',
		min_stock: '',
		kind: 'drug',
		drug_class: '',
		category: '',
		manufacturer: '',
		purchase_unit: '',
		per_purchase: '',
		high_alert: false,
		payers: [] as Schemas['Payer'][]
	};
	let items = $state<Schemas['Drug'][]>([]);
	let q = $state('');
	let all = $state(false);
	let form = $state({ ...empty });
	/** `new` for a new drug, a drug ID while changing one, null otherwise. */
	let editing = $state<string | null>(null);
	let errors = $state<Record<string, string>>({});
	let failure = $state<string | null>(null);
	let busy = $state(false);
	let pricing = $state(false);
	const canManage = session.can('pharmacy.drug.manage');

	async function load() {
		const { data, error } = await api.GET('/api/v1/facilities/{facility_id}/drugs', {
			params: { path: { facility_id }, query: { q: q.trim() || undefined, all } }
		});
		if (data) items = data.items;
		else failure = errorText(error);
	}
	$effect(() => {
		void q;
		void all;
		const timer = setTimeout(load, 250);
		return () => clearTimeout(timer);
	});

	function add() {
		failure = null;
		errors = {};
		form = { ...empty, payers: [] };
		editing = 'new';
	}

	function edit(d: Schemas['Drug']) {
		failure = null;
		errors = {};
		editing = d.id;
		form = {
			code: d.code,
			name: d.name,
			generic_name: d.generic_name ?? '',
			form: d.form,
			strength: d.strength ?? '',
			unit: d.unit,
			price: d.price,
			kfa_code: d.kfa_code ?? '',
			min_stock: d.min_stock === '0' ? '' : d.min_stock,
			kind: d.kind,
			drug_class: d.drug_class ?? '',
			category: d.category ?? '',
			manufacturer: d.manufacturer ?? '',
			purchase_unit: d.purchase_unit ?? '',
			per_purchase: Number(d.per_purchase) === 1 ? '' : String(Number(d.per_purchase)),
			high_alert: d.high_alert,
			payers: [...d.payers]
		};
	}

	async function save(e: SubmitEvent) {
		e.preventDefault();
		failure = null;
		const v = validate(drugForm, form);
		errors = v.errors ?? {};
		if (!v.data) return;
		busy = true;
		const current = items.find((d) => d.id === editing);
		const { error } =
			editing && editing !== 'new'
				? await api.PUT('/api/v1/facilities/{facility_id}/drugs/{drug_id}', {
						params: { path: { facility_id, drug_id: editing } },
						body: { ...v.data, is_active: current?.is_active ?? true }
					})
				: await api.POST('/api/v1/facilities/{facility_id}/drugs', {
						params: { path: { facility_id } },
						body: v.data
					});
		busy = false;
		if (error) failure = errorText(error);
		else {
			editing = null;
			await load();
		}
	}

	async function toggle(d: Schemas['Drug']) {
		const { error } = await api.PUT('/api/v1/facilities/{facility_id}/drugs/{drug_id}', {
			params: { path: { facility_id, drug_id: d.id } },
			body: { ...d, is_active: !d.is_active }
		});
		if (error) failure = errorText(error);
		else await load();
	}
</script>

<div class="flex flex-wrap items-center justify-between gap-3">
	<h1 class="text-2xl font-extrabold">{t('nav.drugs')}</h1>
	{#if canManage}
		<div class="flex flex-wrap gap-2">
			<Button variant="outline" onclick={() => (pricing = true)}>Aturan harga dan biaya</Button>
			<Button onclick={add}>Tambah obat</Button>
		</div>
	{/if}
</div>

<Dialog
	open={!!editing}
	error={failure}
	onclose={() => {
		editing = null;
		failure = null;
	}}
	title={editing && editing !== 'new' ? 'Ubah obat' : 'Tambah obat'}
	description="Harga per satuan dalam Rupiah, tanpa titik ribuan. Kode KFA dipakai saat mengirim resep ke SATUSEHAT."
>
	<form class="grid gap-4" onsubmit={save} novalidate>
		<div class="grid gap-4 sm:grid-cols-2">
			<Field label="Kode" id="code" error={errors.code}>
				<Input id="code" bind:value={form.code} invalid={!!errors.code} />
			</Field>
			<Field label="Nama dagang" id="name" error={errors.name}>
				<Input id="name" bind:value={form.name} invalid={!!errors.name} />
			</Field>
			<Field label="Nama generik" id="generic_name" error={errors.generic_name}>
				<Input id="generic_name" bind:value={form.generic_name} />
			</Field>
			<Field label="Sediaan" id="form">
				<Select id="form" bind:value={form.form}>
					{#each drugFormKind.options as f (f)}<option value={f}>
							{t(`drug.form.${f}`)}
						</option>{/each}
				</Select>
			</Field>
			<Field label="Kekuatan" id="strength" error={errors.strength}>
				<Input id="strength" bind:value={form.strength} placeholder="500 mg" />
			</Field>
			<Field label="Satuan" id="unit" error={errors.unit}>
				<Input id="unit" bind:value={form.unit} invalid={!!errors.unit} />
			</Field>
			<Field label="Harga (Rp)" id="price" error={errors.price}>
				<Input id="price" bind:value={form.price} inputmode="decimal" invalid={!!errors.price} />
			</Field>
			<Field label="Kode KFA" id="kfa_code" error={errors.kfa_code}>
				<Input id="kfa_code" bind:value={form.kfa_code} />
			</Field>
			<Field label="Stok minimum" id="min_stock" error={errors.min_stock}>
				<Input id="min_stock" bind:value={form.min_stock} inputmode="decimal" placeholder="0" />
			</Field>
			<Field label="Jenis barang" id="kind">
				<Select id="kind" bind:value={form.kind}>
					{#each drugKind.options as k (k)}
						<option value={k}>{t(`drug.kind.${k}`)}</option>
					{/each}
				</Select>
			</Field>
			<Field label="Golongan" id="drug_class">
				<Select id="drug_class" bind:value={form.drug_class}>
					<option value="">Tidak ditentukan</option>
					{#each drugClass.options as k (k)}
						<option value={k}>{t(`drug.class.${k}`)}</option>
					{/each}
				</Select>
			</Field>
			<Field label="Kategori" id="category" error={errors.category}>
				<Input id="category" bind:value={form.category} placeholder="Antibiotik" />
			</Field>
			<Field label="Industri farmasi" id="manufacturer" error={errors.manufacturer}>
				<Input id="manufacturer" bind:value={form.manufacturer} />
			</Field>
			<Field label="Satuan pembelian" id="purchase_unit" error={errors.purchase_unit}>
				<Input id="purchase_unit" bind:value={form.purchase_unit} placeholder="dus" />
			</Field>
			<Field
				label="Isi per satuan pembelian"
				id="per_purchase"
				error={errors.per_purchase}
				hint="Misalnya 100 bila satu dus berisi 100 tablet."
			>
				<Input id="per_purchase" bind:value={form.per_purchase} inputmode="decimal" />
			</Field>
			<label class="flex min-h-11 items-center gap-2 text-sm sm:col-span-2">
				<Checkbox bind:checked={form.high_alert} /> High alert, perlu pemeriksaan ganda sebelum diberikan
			</label>
			<Field label="Hanya untuk cara bayar" id="payers" hint="Kosongkan bila untuk semua pasien.">
				<div id="payers" class="flex flex-wrap gap-4 text-sm">
					{#each ['self_pay', 'bpjs'] as const as p (p)}
						<label class="flex items-center gap-2">
							<Checkbox
								bind:checked={
									() => form.payers.includes(p),
									(on) =>
										(form.payers = on ? [...form.payers, p] : form.payers.filter((x) => x !== p))
								}
							/>
							{t(`payer.${p}`)}
						</label>
					{/each}
				</div>
			</Field>
		</div>
		<FormActions
			label={editing === 'new' ? t('action.add') : t('action.save')}
			loading={busy}
			oncancel={() => (editing = null)}
		/>
	</form>
</Dialog>

<FormError message={editing ? null : failure} />

<Card>
	<div class="mb-3 flex flex-wrap items-end gap-3">
		<Field label="Cari obat" id="q">
			<Input id="q" bind:value={q} placeholder="Nama, generik atau kode" />
		</Field>
		<label class="flex items-center gap-2 text-sm">
			<Checkbox bind:checked={all} /> Tampilkan yang nonaktif
		</label>
	</div>
	<DataTable
		columns={['Kode', 'Obat', 'Sediaan', 'Golongan', 'Satuan', 'Harga', 'Status', '']}
		rows={items}
	>
		{#snippet row(d)}
			<Table.Cell class="px-3 py-2 font-mono text-xs">{d.code}</Table.Cell>
			<Table.Cell class="px-3 py-2">
				<span class="font-medium">{d.name} {d.strength ?? ''}</span>
				{#if d.high_alert}<Badge tone="danger">High alert</Badge>{/if}
				{#each d.payers as p (p)}<Badge>{t(`payer.${p}`)}</Badge>{/each}
				{#if d.generic_name}<span class="block text-xs text-muted-foreground">
						{d.generic_name}
					</span>{/if}
			</Table.Cell>
			<Table.Cell class="px-3 py-2">{t(`drug.form.${d.form}`)}</Table.Cell>
			<Table.Cell class="px-3 py-2">
				{d.drug_class ? t(`drug.class.${d.drug_class}`) : t(`drug.kind.${d.kind}`)}
			</Table.Cell>
			<Table.Cell class="px-3 py-2">{d.unit}</Table.Cell>
			<Table.Cell class="px-3 py-2 tabular-nums">{formatRupiah(d.price)}</Table.Cell>
			<Table.Cell class="px-3 py-2">
				<ActiveBadge active={d.is_active} />
			</Table.Cell>
			<Table.Cell class="px-3 py-2 text-right">
				{#if canManage}
					<Button size="sm" variant="ghost" onclick={() => edit(d)}>Ubah</Button>
					<Button size="sm" variant="ghost" onclick={() => toggle(d)}>
						{d.is_active ? 'Nonaktifkan' : 'Aktifkan'}
					</Button>
				{/if}
			</Table.Cell>
		{/snippet}
	</DataTable>
</Card>

{#if canManage}
	<PricingDialog bind:open={pricing} />
{/if}
