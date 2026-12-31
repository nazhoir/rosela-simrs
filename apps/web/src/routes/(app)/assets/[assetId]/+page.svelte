<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- One piece: what is known about it, where it went, and its work. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, formatDateTime, formatRupiah, t } from '@rosela/i18n';
	import { Badge, Button, Card, DataTable, Dialog, Field, Input, Select, Table } from '@rosela/ui';
	import { page } from '$app/state';
	import { api } from '#lib/api.js';
	import FormActions from '#lib/components/form-actions.svelte';
	import FormError from '#lib/components/form-error.svelte';
	import { formatDate } from '#lib/format.js';
	import { given } from '#lib/forms.js';
	import { session } from '#lib/session.svelte.js';
	import AssetDialog from '../asset-dialog.svelte';
	import WorkDialog from '../work-dialog.svelte';
	import WorkList from '../work-list.svelte';

	const facility_id = session.facilityId!;
	const canManage = session.can('asset.asset.manage');
	const asset_id = $derived(page.params.assetId!);
	let asset = $state<Schemas['AssetDetail'] | null>(null);
	let units = $state<Schemas['Unit'][]>([]);
	let suppliers = $state<Schemas['Supplier'][]>([]);
	let editing = $state(false);
	let asking = $state(false);
	let moving = $state(false);
	const blank = { unit_id: '', place: '', borrower: '', due_back: '', note: '' };
	let kind = $state<Schemas['AssetMovementKind']>('move');
	let form = $state({ ...blank });
	let failure = $state<string | null>(null);
	let busy = $state(false);

	async function load() {
		const { data, error } = await api.GET('/api/v1/facilities/{facility_id}/assets/{asset_id}', {
			params: { path: { facility_id, asset_id } }
		});
		asset = data ?? null;
		failure = data ? null : errorText(error);
	}
	$effect(() => {
		void load();
		const params = { path: { facility_id } };
		if (session.can('core.unit.read'))
			api
				.GET('/api/v1/facilities/{facility_id}/units', { params })
				.then(({ data }) => (units = data?.items ?? []));
		if (canManage && session.can('pharmacy.stock.read'))
			api
				.GET('/api/v1/facilities/{facility_id}/pharmacy/suppliers', { params })
				.then(({ data }) => (suppliers = data?.items ?? []));
	});

	function start(k: Schemas['AssetMovementKind']) {
		kind = k;
		form = { ...blank, unit_id: asset?.unit_id ?? '', place: asset?.place ?? '' };
		failure = null;
		moving = true;
	}
	async function move(e: SubmitEvent) {
		e.preventDefault();
		busy = true;
		const placed = kind === 'move' || kind === 'return';
		const { data, error } = await api.POST(
			'/api/v1/facilities/{facility_id}/assets/{asset_id}/movements',
			{
				params: { path: { facility_id, asset_id } },
				body: {
					kind,
					unit_id: placed ? form.unit_id || undefined : undefined,
					place: placed ? given(form.place) : undefined,
					borrower: given(form.borrower),
					due_back: form.due_back || undefined,
					note: given(form.note)
				}
			}
		);
		busy = false;
		failure = data ? null : errorText(error);
		if (data) {
			asset = data;
			moving = false;
		}
	}
	const actions = $derived<Schemas['AssetMovementKind'][]>(
		!asset || asset.status === 'retired'
			? []
			: asset.status === 'lent'
				? ['return', 'retire']
				: ['move', 'lend', 'retire']
	);
	const facts = $derived.by(() => {
		if (!asset) return [];
		const day = (v?: string | null) => (v ? formatDate(v) : null);
		return [
			['Jenis', t(`asset.kind.${asset.kind}`)],
			['Kategori', asset.category],
			['Merek', asset.brand],
			['Produsen', asset.maker],
			['Tipe/model', asset.model],
			['Nomor seri', asset.serial_no],
			['Asal', t(`asset.source.${asset.source}`)],
			['Pemasok', asset.supplier_name],
			['Tanggal perolehan', day(asset.acquired_on)],
			['Harga perolehan', asset.price ? formatRupiah(asset.price) : null],
			['Garansi sampai', day(asset.warranty_until)],
			['Pemeliharaan berikutnya', day(asset.maintenance_due)],
			['Kalibrasi berikutnya', day(asset.calibration_due)],
			['Steril sampai', day(asset.sterile_until)],
			['Catatan', asset.note]
		].filter((f) => f[1]);
	});
</script>

<FormError message={moving ? null : failure} />
{#if asset}
	<div class="flex flex-wrap items-start justify-between gap-3">
		<div class="grid gap-1">
			<h1 class="text-2xl font-extrabold">{asset.name}</h1>
			<p class="text-sm">
				<strong>{asset.number}</strong> ·
				{[asset.unit_name, asset.place].filter(Boolean).join(', ') || 'Belum ditempatkan'}
			</p>
			<p class="flex gap-2">
				<Badge>{t(`asset.status.${asset.status}`)}</Badge>
				<Badge tone={asset.condition === 'good' ? 'success' : 'danger'}>
					{t(`asset.condition.${asset.condition}`)}
				</Badge>
			</p>
		</div>
		<div class="flex flex-wrap gap-2 print:hidden">
			{#if canManage}
				{#each actions as k (k)}
					<Button variant="outline" onclick={() => start(k)}>{t(`asset.movement.${k}`)}</Button>
				{/each}
				<Button variant="outline" onclick={() => (editing = true)}>Ubah</Button>
			{/if}
			{#if session.can('asset.work.request') && asset.status !== 'retired'}
				<Button onclick={() => (asking = true)}>Minta pekerjaan</Button>
			{/if}
			<Button variant="outline" onclick={() => window.print()}>Cetak</Button>
		</div>
	</div>
	<Card title="Data aset">
		<dl class="grid gap-x-6 gap-y-2 text-sm sm:grid-cols-2 lg:grid-cols-3">
			{#each facts as [label, value] (label)}
				<div>
					<dt class="text-muted-foreground">{label}</dt>
					<dd class="font-medium">{value}</dd>
				</div>
			{/each}
		</dl>
	</Card>
	<Card title="Pekerjaan"><WorkList work={asset.work} onchange={load} /></Card>
	<Card title="Perpindahan">
		<DataTable
			columns={['Waktu', 'Kejadian', 'Tempat', 'Catatan', 'Petugas']}
			rows={asset.movements}
			empty="Belum pernah dipindahkan."
		>
			{#snippet row(m)}
				<Table.Cell class="px-3 py-2">{formatDateTime(m.created_at)}</Table.Cell>
				<Table.Cell class="px-3 py-2">{t(`asset.movement.${m.kind}`)}</Table.Cell>
				<Table.Cell class="px-3 py-2">
					{m.borrower ?? ([m.unit_name, m.place].filter(Boolean).join(', ') || '-')}
					{#if m.due_back}
						<span class="block text-xs text-muted-foreground">
							Kembali {formatDate(m.due_back)}
						</span>
					{/if}
				</Table.Cell>
				<Table.Cell class="px-3 py-2">{m.note ?? ''}</Table.Cell>
				<Table.Cell class="px-3 py-2">{m.recorded_by}</Table.Cell>
			{/snippet}
		</DataTable>
	</Card>

	<AssetDialog
		bind:open={editing}
		{asset}
		{units}
		{suppliers}
		onsaved={(saved) => (asset = saved)}
	/>
	<WorkDialog bind:open={asking} assets={[asset]} {asset_id} {units} onsaved={load} />
	<Dialog bind:open={moving} title={t(`asset.movement.${kind}`)} error={failure} size="sm">
		<form class="grid gap-4" onsubmit={move}>
			{#if kind === 'move' || kind === 'return'}
				<Field label="Unit" id="move-unit">
					<Select id="move-unit" bind:value={form.unit_id}>
						<option value="">Gudang</option>
						{#each units as u (u.id)}<option value={u.id}>{u.name}</option>{/each}
					</Select>
				</Field>
				<Field label="Ruang atau tempat" id="move-place">
					<Input id="move-place" bind:value={form.place} />
				</Field>
			{:else if kind === 'lend'}
				<Field label="Peminjam" id="move-borrower">
					<Input id="move-borrower" bind:value={form.borrower} required />
				</Field>
				<Field label="Kembali paling lambat (opsional)" id="move-due">
					<Input id="move-due" type="date" bind:value={form.due_back} />
				</Field>
			{/if}
			<Field label={kind === 'retire' ? 'Alasan' : 'Catatan (opsional)'} id="move-note">
				<Input id="move-note" bind:value={form.note} required={kind === 'retire'} />
			</Field>
			<FormActions loading={busy} oncancel={() => (moving = false)} />
		</form>
	</Dialog>
{:else if !failure}
	<p class="text-muted-foreground">Memuat…</p>
{/if}
