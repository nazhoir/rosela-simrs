<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { tariffForm } from '@rosela/forms';
	import { errorText, formatRupiah, t } from '@rosela/i18n';
	import { Button, Card, DataTable, Field, Input } from '@rosela/ui';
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

	async function load() {
		const { data, error } = await api.GET('/api/v1/facilities/{facility_id}/tariffs', {
			params: { path: { facility_id } }
		});
		if (data) items = data.items;
		else failure = errorText(error);
	}
	onMount(load);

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
