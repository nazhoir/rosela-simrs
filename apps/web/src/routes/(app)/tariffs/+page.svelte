<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { tariffForm } from '@rosela/forms';
	import { errorText, formatRupiah, t } from '@rosela/i18n';
	import { Badge, Button, Card, DataTable, Dialog, Field, Input, Select, Table } from '@rosela/ui';
	import { onMount } from 'svelte';
	import { api } from '#lib/api.js';
	import FormActions from '#lib/components/form-actions.svelte';
	import FormError from '#lib/components/form-error.svelte';
	import { validate } from '#lib/forms.js';
	import { session } from '#lib/session.svelte.js';
	import TariffDialog from './tariff-dialog.svelte';

	const facility_id = session.facilityId!;
	let items = $state<Schemas['Tariff'][]>([]);
	let form = $state({ code: '', name: '', amount: '' });
	let errors = $state<Record<string, string>>({});
	let failure = $state<string | null>(null);
	let busy = $state(false);
	let adding = $state(false);
	let unitTariffs = $state<Schemas['UnitTariff'][]>([]);
	/** The unit whose automatic tariffs are being changed. */
	let editing = $state<Schemas['UnitTariff'] | null>(null);
	let dialog = $state<TariffDialog>();
	const canManage = session.can('core.tariff.manage');
	const canAssign = session.can('billing.tariff.assign');

	async function load() {
		const { data, error } = await api.GET('/api/v1/facilities/{facility_id}/tariffs', {
			params: { path: { facility_id } }
		});
		if (data) items = data.items;
		else failure = errorText(error);
	}
	async function loadUnits() {
		const { data } = await api.GET('/api/v1/facilities/{facility_id}/billing/unit-tariffs', {
			params: { path: { facility_id } }
		});
		unitTariffs = data?.items ?? [];
	}
	onMount(() => {
		void load();
		void loadUnits();
	});

	const tariffText = (id: string | null | undefined) => {
		const x = items.find((i) => i.id === id);
		return x ? `${x.name} · ${formatRupiah(x.amount)}` : 'Tidak ditagih';
	};

	async function assign(e: SubmitEvent) {
		e.preventDefault();
		if (!editing) return;
		const u = editing;
		failure = null;
		busy = true;
		const { error } = await api.PUT(
			'/api/v1/facilities/{facility_id}/billing/unit-tariffs/{unit_id}',
			{
				params: { path: { facility_id, unit_id: u.unit_id } },
				body: {
					registration_tariff_id: u.registration_tariff_id || undefined,
					consultation_tariff_id: u.consultation_tariff_id || undefined
				}
			}
		);
		busy = false;
		if (error) failure = errorText(error);
		else {
			editing = null;
			await loadUnits();
		}
	}

	function start() {
		failure = null;
		errors = {};
		form = { code: '', name: '', amount: '' };
		adding = true;
	}

	async function add(e: SubmitEvent) {
		e.preventDefault();
		failure = null;
		const v = validate(tariffForm, form);
		errors = v.errors ?? {};
		if (!v.data) return;
		busy = true;
		const { error } = await api.POST('/api/v1/facilities/{facility_id}/tariffs', {
			params: { path: { facility_id } },
			body: v.data
		});
		busy = false;
		if (error) failure = errorText(error);
		else {
			adding = false;
			await load();
		}
	}
</script>

<div class="flex flex-wrap items-center justify-between gap-3">
	<h1 class="text-2xl font-extrabold">{t('nav.tariffs')}</h1>
	{#if canManage}
		<Button onclick={start}>Tambah tarif</Button>
	{/if}
</div>

<Dialog
	bind:open={adding}
	error={failure}
	onclose={() => (failure = null)}
	title="Tambah tarif"
	description="Nominal dalam Rupiah, tanpa titik ribuan. Contoh: 75000 atau 75000.50"
>
	<form class="grid gap-4" onsubmit={add} novalidate>
		<Field label="Kode" id="code" error={errors.code}>
			<Input id="code" bind:value={form.code} invalid={!!errors.code} />
		</Field>
		<Field label="Nama layanan" id="name" error={errors.name}>
			<Input id="name" bind:value={form.name} invalid={!!errors.name} />
		</Field>
		<Field label="Nominal (Rp)" id="amount" error={errors.amount}>
			<Input id="amount" bind:value={form.amount} inputmode="decimal" invalid={!!errors.amount} />
		</Field>
		<FormActions label={t('action.add')} loading={busy} oncancel={() => (adding = false)} />
	</form>
</Dialog>

<FormError message={adding || editing ? null : failure} />

<Card>
	<DataTable columns={['Kode', 'Layanan', 'Nominal', '']} rows={items}>
		{#snippet row(x)}
			<Table.Cell class="px-3 py-2 font-mono text-xs">{x.code}</Table.Cell>
			<Table.Cell class="px-3 py-2">
				{x.name}
				{#if !x.is_active}<Badge>Tidak dipakai</Badge>{/if}
			</Table.Cell>
			<Table.Cell class="px-3 py-2 tabular-nums">{formatRupiah(x.amount)}</Table.Cell>
			<Table.Cell class="px-3 py-2 text-right">
				{#if canManage}
					<Button size="sm" variant="ghost" onclick={() => dialog?.start(x)}>
						Ubah dan bagi hasil
					</Button>
				{/if}
			</Table.Cell>
		{/snippet}
	</DataTable>
</Card>

<TariffDialog bind:this={dialog} onsaved={load} />

{#if unitTariffs.length}
	<Card
		title="Tarif otomatis per poli"
		description="Ditagihkan kasir untuk setiap kunjungan: pendaftaran sejak terdaftar, jasa medis setelah pemeriksaan dimulai. Tindakan dan obat ditagih dari pemeriksaan dan farmasi."
	>
		<DataTable columns={['Unit', 'Pendaftaran', 'Jasa medis', '']} rows={unitTariffs}>
			{#snippet row(u)}
				<Table.Cell class="px-3 py-2 font-medium">{u.unit_name}</Table.Cell>
				<Table.Cell class="px-3 py-2">{tariffText(u.registration_tariff_id)}</Table.Cell>
				<Table.Cell class="px-3 py-2">{tariffText(u.consultation_tariff_id)}</Table.Cell>
				<Table.Cell class="px-3 py-2 text-right">
					{#if canAssign}
						<Button
							size="sm"
							variant="ghost"
							onclick={() => {
								failure = null;
								editing = { ...u };
							}}
						>
							Ubah
						</Button>
					{/if}
				</Table.Cell>
			{/snippet}
		</DataTable>
	</Card>
{/if}

<Dialog
	open={!!editing}
	title="Tarif otomatis {editing?.unit_name ?? ''}"
	size="sm"
	error={failure}
	onclose={() => {
		editing = null;
		failure = null;
	}}
>
	{#if editing}
		<form class="grid gap-4" onsubmit={assign}>
			<Field label="Pendaftaran" id="unit-registration">
				<Select id="unit-registration" bind:value={editing.registration_tariff_id}>
					<option value={null}>Tidak ditagih</option>
					{#each items.filter((x) => x.is_active) as x (x.id)}
						<option value={x.id}>{x.name} · {formatRupiah(x.amount)}</option>
					{/each}
				</Select>
			</Field>
			<Field label="Jasa medis" id="unit-consultation">
				<Select id="unit-consultation" bind:value={editing.consultation_tariff_id}>
					<option value={null}>Tidak ditagih</option>
					{#each items.filter((x) => x.is_active) as x (x.id)}
						<option value={x.id}>{x.name} · {formatRupiah(x.amount)}</option>
					{/each}
				</Select>
			</Field>
			<FormActions loading={busy} oncancel={() => (editing = null)} />
		</form>
	{/if}
</Dialog>
