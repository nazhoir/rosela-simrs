<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { tariffForm } from '@rosela/forms';
	import { errorText, formatRupiah, t } from '@rosela/i18n';
	import { Button, Card, DataTable, Field, Input, Select } from '@rosela/ui';
	import { onMount } from 'svelte';
	import { api } from '#lib/api.js';
	import FormError from '#lib/components/form-error.svelte';
	import { validate } from '#lib/forms.js';
	import { session } from '#lib/session.svelte.js';

	const facility_id = session.facilityId!;
	let items = $state<Schemas['Tariff'][]>([]);
	let form = $state({ code: '', name: '', amount: '' });
	let errors = $state<Record<string, string>>({});
	let failure = $state<string | null>(null);
	let busy = $state(false);
	let unitTariffs = $state<Schemas['UnitTariff'][]>([]);
	let saved = $state<string | null>(null);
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

	async function assign(u: Schemas['UnitTariff']) {
		failure = null;
		saved = null;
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
		if (error) failure = errorText(error);
		else saved = u.unit_id;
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
			form = { code: '', name: '', amount: '' };
			await load();
		}
	}
</script>

<h1 class="text-2xl font-extrabold">{t('nav.tariffs')}</h1>

{#if session.can('core.tariff.manage')}
	<Card
		title="Tambah tarif"
		description="Nominal dalam Rupiah, tanpa titik ribuan. Contoh: 75000 atau 75000.50"
	>
		<form
			class="grid gap-4 sm:grid-cols-[10rem_1fr_12rem_auto] sm:items-end"
			onsubmit={add}
			novalidate
		>
			<Field label="Kode" id="code" error={errors.code}>
				<Input id="code" bind:value={form.code} invalid={!!errors.code} />
			</Field>
			<Field label="Nama layanan" id="name" error={errors.name}>
				<Input id="name" bind:value={form.name} invalid={!!errors.name} />
			</Field>
			<Field label="Nominal (Rp)" id="amount" error={errors.amount}>
				<Input id="amount" bind:value={form.amount} inputmode="decimal" invalid={!!errors.amount} />
			</Field>
			<Button type="submit" loading={busy}>{t('action.add')}</Button>
		</form>
	</Card>
{/if}

<FormError message={failure} />

<Card>
	<DataTable columns={['Kode', 'Layanan', 'Nominal']} rows={items}>
		{#snippet row(x)}
			<td class="px-3 py-2 font-mono text-xs">{x.code}</td>
			<td class="px-3 py-2">{x.name}</td>
			<td class="px-3 py-2 tabular-nums">{formatRupiah(x.amount)}</td>
		{/snippet}
	</DataTable>
</Card>

{#if unitTariffs.length}
	<Card
		title="Tarif otomatis per poli"
		description="Ditagihkan kasir untuk setiap kunjungan: pendaftaran sejak terdaftar, jasa medis setelah pemeriksaan dimulai. Tindakan dan obat ditagih dari pemeriksaan dan farmasi."
	>
		<div class="grid gap-3">
			{#each unitTariffs as u (u.unit_id)}
				<div class="grid gap-3 sm:grid-cols-[12rem_1fr_1fr_auto] sm:items-end">
					<p class="font-medium">{u.unit_name}</p>
					<Field label="Pendaftaran" id="reg_{u.unit_id}">
						<Select
							id="reg_{u.unit_id}"
							bind:value={u.registration_tariff_id}
							disabled={!canAssign}
						>
							<option value={null}>Tidak ditagih</option>
							{#each items.filter((x) => x.is_active) as x (x.id)}
								<option value={x.id}>{x.name} · {formatRupiah(x.amount)}</option>
							{/each}
						</Select>
					</Field>
					<Field label="Jasa medis" id="kons_{u.unit_id}">
						<Select
							id="kons_{u.unit_id}"
							bind:value={u.consultation_tariff_id}
							disabled={!canAssign}
						>
							<option value={null}>Tidak ditagih</option>
							{#each items.filter((x) => x.is_active) as x (x.id)}
								<option value={x.id}>{x.name} · {formatRupiah(x.amount)}</option>
							{/each}
						</Select>
					</Field>
					{#if canAssign}
						<Button variant="outline" onclick={() => assign(u)}>
							{saved === u.unit_id ? 'Tersimpan' : t('action.save')}
						</Button>
					{/if}
				</div>
			{/each}
		</div>
	</Card>
{/if}
