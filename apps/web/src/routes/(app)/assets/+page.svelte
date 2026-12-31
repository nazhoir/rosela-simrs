<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Equipment, furniture and buildings: the register, and repairs,
     maintenance, calibration and sterilization. Units see the work they
     asked for. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, t } from '@rosela/i18n';
	import { Badge, Button, Card, DataTable, Field, Input, Select, Table } from '@rosela/ui';
	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { api } from '#lib/api.js';
	import { downloadCsv, toCsv } from '#lib/browser.js';
	import FormError from '#lib/components/form-error.svelte';
	import { formatDate, today } from '#lib/format.js';
	import { session } from '#lib/session.svelte.js';
	import AssetDialog from './asset-dialog.svelte';
	import { assetKinds, assetStatuses } from './kinds.js';
	import WorkDialog from './work-dialog.svelte';
	import WorkList from './work-list.svelte';

	const facility_id = session.facilityId!;
	const canRead = session.can('asset.asset.read');
	const canManage = session.can('asset.asset.manage');
	let view = $state<'assets' | 'work'>(
		canRead && !session.can('asset.work.manage') ? 'assets' : 'work'
	);
	let assets = $state<Schemas['Asset'][]>([]);
	let work = $state<Schemas['AssetWork'][]>([]);
	let units = $state<Schemas['Unit'][]>([]);
	let suppliers = $state<Schemas['Supplier'][]>([]);
	let search = $state('');
	let kind = $state('');
	let status = $state('');
	let unit = $state('');
	let work_kind = $state<Schemas['AssetWorkKind'] | ''>('');
	let work_status = $state<Schemas['AssetWorkStatus'] | ''>('');
	let adding = $state(false);
	let asking = $state(false);
	let failure = $state<string | null>(null);

	async function loadAssets() {
		const { data, error } = await api.GET('/api/v1/facilities/{facility_id}/assets', {
			params: { path: { facility_id } }
		});
		assets = data?.items ?? [];
		failure = data ? null : errorText(error);
	}
	async function loadWork() {
		const { data, error } = await api.GET('/api/v1/facilities/{facility_id}/asset-work', {
			params: {
				path: { facility_id },
				query: { kind: work_kind || undefined, status: work_status || undefined }
			}
		});
		work = data?.items ?? [];
		failure = data ? null : errorText(error);
	}
	$effect(() => {
		void loadAssets();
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
	$effect(() => {
		void [work_kind, work_status];
		void loadWork();
	});

	const shown = $derived(
		assets.filter(
			(a) =>
				(!kind || a.kind === kind) &&
				(status ? a.status === status : a.status !== 'retired') &&
				(!unit || a.unit_id === unit) &&
				[a.number, a.name, a.brand, a.category, a.serial_no, a.place]
					.join(' ')
					.toLowerCase()
					.includes(search.trim().toLowerCase())
		)
	);
	/** What needs attention: overdue rounds and sets that are not sterile. */
	function due(a: Schemas['Asset']): string[] {
		const day = today();
		return [
			a.maintenance_due && a.maintenance_due <= day ? 'Perlu pemeliharaan' : '',
			a.calibration_due && a.calibration_due <= day ? 'Perlu kalibrasi' : '',
			a.sterile_days && (!a.sterile_until || a.sterile_until < day) ? 'Tidak steril' : ''
		].filter(Boolean);
	}

	function exportCsv() {
		downloadCsv(
			'aset.csv',
			toCsv([
				[
					'Nomor',
					'Nama',
					'Jenis',
					'Kategori',
					'Merek',
					'Produsen',
					'Tipe',
					'Nomor seri',
					'Unit',
					'Tempat',
					'Status',
					'Kondisi',
					'Tanggal perolehan',
					'Harga',
					'Asal'
				],
				...shown.map((a) => [
					a.number,
					a.name,
					t(`asset.kind.${a.kind}`),
					a.category,
					a.brand,
					a.maker,
					a.model,
					a.serial_no,
					a.unit_name,
					a.place,
					t(`asset.status.${a.status}`),
					t(`asset.condition.${a.condition}`),
					a.acquired_on,
					a.price,
					t(`asset.source.${a.source}`)
				])
			])
		);
	}
</script>

<div>
	<h1 class="text-2xl font-extrabold">{t('nav.assets')}</h1>
	<p class="text-sm text-muted-foreground">
		Daftar inventaris, perbaikan, pemeliharaan, kalibrasi dan sterilisasi alat (CSSD).
	</p>
</div>
{#if canRead}
	<div class="flex flex-wrap gap-2 print:hidden">
		{#each [['assets', 'Daftar aset'], ['work', 'Pekerjaan']] as const as [key, label] (key)}
			<Button
				size="sm"
				variant={view === key ? 'default' : 'outline'}
				aria-pressed={view === key}
				onclick={() => (view = key)}
			>
				{label}
			</Button>
		{/each}
	</div>
{/if}
<FormError message={failure} />

{#if view === 'assets'}
	<div class="flex flex-wrap items-end gap-3 print:hidden">
		<Field label="Cari" id="search"><Input id="search" bind:value={search} /></Field>
		<Field label="Jenis" id="kind">
			<Select id="kind" bind:value={kind}>
				<option value="">Semua</option>
				{#each assetKinds as k (k)}<option value={k}>{t(`asset.kind.${k}`)}</option>{/each}
			</Select>
		</Field>
		<Field label="Unit" id="unit">
			<Select id="unit" bind:value={unit}>
				<option value="">Semua</option>
				{#each units as u (u.id)}<option value={u.id}>{u.name}</option>{/each}
			</Select>
		</Field>
		<Field label="Status" id="status">
			<Select id="status" bind:value={status}>
				<option value="">Masih dimiliki</option>
				{#each assetStatuses as s (s)}<option value={s}>{t(`asset.status.${s}`)}</option>{/each}
			</Select>
		</Field>
		<Button variant="outline" disabled={!shown.length} onclick={exportCsv}>Unduh CSV</Button>
		{#if canManage}<Button onclick={() => (adding = true)}>Daftarkan aset</Button>{/if}
	</div>
	<Card>
		<DataTable
			columns={['Nomor', 'Nama', 'Tempat', 'Status', 'Perhatian']}
			rows={shown}
			empty="Belum ada aset."
		>
			{#snippet row(a)}
				<Table.Cell class="px-3 py-2 font-mono text-xs">{a.number}</Table.Cell>
				<Table.Cell class="px-3 py-2">
					<a
						class="font-semibold text-primary underline"
						href={resolve('/(app)/assets/[assetId]', { assetId: a.id })}
					>
						{a.name}
					</a>
					<span class="block text-xs text-muted-foreground">
						{[t(`asset.kind.${a.kind}`), a.brand, a.model].filter(Boolean).join(' · ')}
					</span>
				</Table.Cell>
				<Table.Cell class="px-3 py-2">
					{[a.unit_name, a.place].filter(Boolean).join(', ') || '-'}
				</Table.Cell>
				<Table.Cell class="px-3 py-2">
					{t(`asset.status.${a.status}`)}
					{#if a.condition !== 'good'}
						<Badge tone="danger">{t(`asset.condition.${a.condition}`)}</Badge>
					{/if}
				</Table.Cell>
				<Table.Cell class="px-3 py-2">
					{#each due(a) as d (d)}<Badge tone="primary">{d}</Badge>{/each}
					{#if a.sterile_until && a.sterile_until >= today()}
						<span class="text-xs">Steril sampai {formatDate(a.sterile_until)}</span>
					{/if}
				</Table.Cell>
			{/snippet}
		</DataTable>
	</Card>
{:else}
	<div class="flex flex-wrap items-end gap-3 print:hidden">
		<Field label="Pekerjaan" id="work-kind-filter">
			<Select id="work-kind-filter" bind:value={work_kind}>
				<option value="">Semua</option>
				{#each ['repair', 'maintenance', 'calibration', 'sterilization'] as const as k (k)}
					<option value={k}>{t(`asset.work_kind.${k}`)}</option>
				{/each}
			</Select>
		</Field>
		<Field label="Status" id="work-status-filter">
			<Select id="work-status-filter" bind:value={work_status}>
				<option value="">Semua</option>
				{#each ['requested', 'in_progress', 'done', 'not_possible', 'cancelled'] as const as s (s)}
					<option value={s}>{t(`asset.work_status.${s}`)}</option>
				{/each}
			</Select>
		</Field>
		{#if session.can('asset.work.request')}
			<Button onclick={() => (asking = true)}>Minta pekerjaan</Button>
		{/if}
	</div>
	<Card>
		<WorkList {work} onchange={loadWork} />
	</Card>
{/if}

<WorkDialog bind:open={asking} {assets} {units} onsaved={loadWork} />
<AssetDialog
	bind:open={adding}
	{units}
	{suppliers}
	onsaved={(a) => goto(resolve('/(app)/assets/[assetId]', { assetId: a.id }))}
/>
