<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- The registers of births and of deaths for a period. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, formatDateTime, t } from '@rosela/i18n';
	import { Button, Card, DataTable, Field, Input, Table } from '@rosela/ui';
	import { resolve } from '$app/paths';
	import { api } from '#lib/api.js';
	import FormError from '#lib/components/form-error.svelte';
	import { formatDate, monthStart, today } from '#lib/format.js';
	import { session } from '#lib/session.svelte.js';

	const facility_id = session.facilityId!;
	let view = $state<'births' | 'deaths'>('births');
	let from = $state(monthStart());
	let to = $state(today());
	let births = $state<Schemas['Birth'][]>([]);
	let deaths = $state<Schemas['Death'][]>([]);
	let failure = $state<string | null>(null);
	const link = 'font-medium text-primary underline';

	async function load() {
		const params = { path: { facility_id }, query: { from, to } };
		failure = null;
		if (view === 'births') {
			const { data, error } = await api.GET('/api/v1/facilities/{facility_id}/births', { params });
			if (data) births = data.items;
			else failure = errorText(error);
		} else {
			const { data, error } = await api.GET('/api/v1/facilities/{facility_id}/deaths', { params });
			if (data) deaths = data.items;
			else failure = errorText(error);
		}
	}
	$effect(() => {
		void [view, from, to];
		void load();
	});
</script>

<div class="flex flex-wrap items-end justify-between gap-3">
	<div>
		<h1 class="text-2xl font-extrabold">{t('nav.life_events')}</h1>
		<p class="text-sm text-muted-foreground">
			Kelahiran dicatat di pemeriksaan ibunya. Kematian dicatat saat pasien pulang, di IGD, atau di
			halaman pasien.
		</p>
	</div>
	<div class="flex gap-1.5">
		<Button
			size="sm"
			variant={view === 'births' ? 'default' : 'outline'}
			onclick={() => (view = 'births')}
		>
			Kelahiran
		</Button>
		<Button
			size="sm"
			variant={view === 'deaths' ? 'default' : 'outline'}
			onclick={() => (view = 'deaths')}
		>
			Kematian
		</Button>
	</div>
</div>

<FormError message={failure} />

<Card>
	<div class="mb-3 grid gap-3 sm:grid-cols-3">
		<Field label="Dari" id="from"><Input id="from" type="date" bind:value={from} /></Field>
		<Field label="Sampai" id="to"><Input id="to" type="date" bind:value={to} /></Field>
	</div>
	{#if view === 'births'}
		<DataTable
			columns={['Waktu', 'Bayi', 'Ibu', 'Cara lahir', 'Ukuran', 'Penolong']}
			rows={births}
			empty="Belum ada kelahiran pada tanggal ini."
		>
			{#snippet row(b)}
				<Table.Cell class="px-3 py-2">{formatDateTime(b.born_at)}</Table.Cell>
				<Table.Cell class="px-3 py-2">
					{#if b.child_id}
						<a class={link} href={resolve('/(app)/patients/[id]', { id: b.child_id })}>
							{b.child_name}
						</a>
					{:else}
						{t(`birth.outcome.${b.outcome}`)}
					{/if}
					<span class="block text-xs text-muted-foreground">
						{[b.child_mrn, t(`sex.${b.sex}`)].filter(Boolean).join(' · ')}
					</span>
				</Table.Cell>
				<Table.Cell class="px-3 py-2">
					<a class={link} href={resolve('/(app)/patients/[id]', { id: b.mother_id })}>
						{b.mother_name}
					</a>
					<span class="block text-xs text-muted-foreground">{b.mother_mrn}</span>
				</Table.Cell>
				<Table.Cell class="px-3 py-2">
					{t(`birth.delivery.${b.delivery}`)}
					{#if b.complication}
						<span class="block text-xs text-muted-foreground">{b.complication}</span>
					{/if}
				</Table.Cell>
				<Table.Cell class="px-3 py-2">
					{[b.weight_g ? `${b.weight_g} g` : null, b.length_cm ? `${b.length_cm} cm` : null]
						.filter(Boolean)
						.join(' · ') || '-'}
				</Table.Cell>
				<Table.Cell class="px-3 py-2">{b.attendant_name ?? '-'}</Table.Cell>
			{/snippet}
		</DataTable>
	{:else}
		<DataTable
			columns={['Waktu', 'Pasien', 'Tempat', 'Penyebab dasar', 'Penyebab langsung']}
			rows={deaths}
			empty="Belum ada kematian pada tanggal ini."
		>
			{#snippet row(d)}
				<Table.Cell class="px-3 py-2">{formatDateTime(d.died_at)}</Table.Cell>
				<Table.Cell class="px-3 py-2">
					<a class={link} href={resolve('/(app)/patients/[id]', { id: d.patient_id })}>
						{d.patient_name}
					</a>
					<span class="block text-xs text-muted-foreground">
						{d.mrn} · {t(`sex.${d.sex}`)} · lahir {formatDate(d.birth_date)}
					</span>
				</Table.Cell>
				<Table.Cell class="px-3 py-2">
					{t(`death.place.${d.place}`)}
					{#if d.unit_name}
						<span class="block text-xs text-muted-foreground">{d.unit_name}</span>
					{/if}
				</Table.Cell>
				<Table.Cell class="px-3 py-2">
					{[d.underlying_code, d.underlying_cause].filter(Boolean).join(' ') || 'Belum diisi'}
				</Table.Cell>
				<Table.Cell class="px-3 py-2">{d.immediate_cause ?? '-'}</Table.Cell>
			{/snippet}
		</DataTable>
	{/if}
</Card>
