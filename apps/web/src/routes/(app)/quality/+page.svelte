<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Incidents, accidents at work, audits, surveillance of infections, and
     water and waste. Staff see what they recorded; the quality team sees
     everything. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, t } from '@rosela/i18n';
	import { Badge, Button, Card, DataTable, Dialog, Field, Input, Select, Table } from '@rosela/ui';
	import { resolve } from '$app/paths';
	import { api } from '#lib/api.js';
	import { downloadCsv, toCsv } from '#lib/browser.js';
	import { answerText, levelTone, qualityCategories } from '#lib/clinical-forms.js';
	import FormError from '#lib/components/form-error.svelte';
	import { formatDate, monthStart, today } from '#lib/format.js';
	import { session } from '#lib/session.svelte.js';

	const facility_id = session.facilityId!;
	const everyone = session.can('quality.record.read');
	let from = $state(monthStart());
	let to = $state(today());
	let category = $state<(typeof qualityCategories)[number]>('incident');
	let form = $state('');
	let unit = $state('');
	let forms = $state<Schemas['FormSummary'][]>([]);
	let units = $state<Schemas['Unit'][]>([]);
	let records = $state<Schemas['QualityEntry'][] | null>(null);
	let picking = $state(false);
	let search = $state('');
	let failure = $state<string | null>(null);

	$effect(() => {
		api
			.GET('/api/v1/clinical-forms')
			.then(({ data }) => (forms = (data?.items ?? []).filter((f) => f.scope === 'facility')));
		if (session.can('core.unit.read'))
			api
				.GET('/api/v1/facilities/{facility_id}/units', { params: { path: { facility_id } } })
				.then(({ data }) => (units = data?.items ?? []));
	});
	$effect(() => {
		const query = {
			category,
			from,
			to,
			form: form || undefined,
			unit_id: unit || undefined
		};
		api
			.GET('/api/v1/facilities/{facility_id}/quality/records', {
				params: { path: { facility_id }, query }
			})
			.then(({ data, error }) => {
				if (data) records = data.items;
				failure = data ? null : errorText(error);
			});
	});

	const groups = $derived.by(() => {
		const found = forms.filter((f) =>
			`${f.title} ${f.group}`.toLowerCase().includes(search.trim().toLowerCase())
		);
		return [...new Set(found.map((f) => f.group))].map((name) => ({
			name,
			items: found.filter((f) => f.group === name)
		}));
	});

	/** With one form chosen, its answers get their own columns. */
	async function exportCsv() {
		const list = records ?? [];
		let items: Schemas['FormItem'][] = [];
		if (form) {
			const { data } = await api.GET('/api/v1/clinical-forms/{code}', {
				params: { path: { code: form } }
			});
			items = data?.sections.flatMap((s) => s.items) ?? [];
		}
		downloadCsv(
			`${form || category}-${from}-${to}.csv`,
			toCsv([
				[
					'Tanggal',
					'Unit',
					'Formulir',
					'Hasil',
					'Status',
					'Pelapor',
					'No. RM',
					'Pasien',
					'Proyek',
					...items.map((i) => i.label)
				],
				...list.map((r) => [
					r.occurred_on,
					r.unit_name ?? '',
					r.title,
					r.outcome ?? '',
					t(`quality.status.${r.status}`),
					r.author_name,
					r.mrn ?? '',
					r.patient_name ?? '',
					r.project_name ?? '',
					...items.map((i) => answerText(i, r.answers[i.id]))
				])
			])
		);
	}
</script>

<div class="flex flex-wrap items-start justify-between gap-3">
	<div>
		<h1 class="text-2xl font-extrabold">{t('nav.quality')}</h1>
		<p class="text-sm text-muted-foreground">
			{everyone
				? 'Insiden, kecelakaan kerja, audit, surveilans infeksi dan sanitasi.'
				: 'Laporan yang Anda buat. Laporan insiden dibaca oleh tim mutu.'}
		</p>
	</div>
	<div class="flex flex-wrap gap-2 print:hidden">
		{#if session.can('quality.record.create')}
			<Button onclick={() => (picking = true)}>Buat catatan</Button>
		{/if}
		<Button variant="outline" href={resolve('/(app)/quality/projects')}>Proyek bangunan</Button>
		{#if everyone}
			<Button variant="outline" href={resolve('/(app)/quality/report')}>Rekap dan laju</Button>
		{/if}
	</div>
</div>

<div class="flex flex-wrap items-end gap-3 print:hidden">
	<Field label="Dari" id="from"><Input id="from" type="date" bind:value={from} /></Field>
	<Field label="Sampai" id="to"><Input id="to" type="date" bind:value={to} /></Field>
	<Field label="Jenis" id="category">
		<Select id="category" bind:value={category} onchange={() => (form = '')}>
			{#each qualityCategories as c (c)}<option value={c}>{t(`form.category.${c}`)}</option>{/each}
		</Select>
	</Field>
	<Field label="Formulir" id="form">
		<Select id="form" bind:value={form}>
			<option value="">Semua</option>
			{#each forms.filter((f) => f.category === category) as f (f.code)}
				<option value={f.code}>{f.title}</option>
			{/each}
		</Select>
	</Field>
	{#if units.length}
		<Field label="Unit" id="unit">
			<Select id="unit" bind:value={unit}>
				<option value="">Semua</option>
				{#each units as u (u.id)}<option value={u.id}>{u.name}</option>{/each}
			</Select>
		</Field>
	{/if}
	<Button variant="outline" disabled={!records?.length} onclick={exportCsv}>Unduh CSV</Button>
	<Button variant="outline" onclick={() => window.print()}>Cetak</Button>
</div>

<FormError message={failure} />

<Card title={t(`form.category.${category}`)}>
	<DataTable
		columns={['Tanggal', 'Unit', 'Formulir', 'Hasil', 'Status', 'Petugas']}
		rows={records ?? []}
		empty="Belum ada catatan pada periode ini."
	>
		{#snippet row(r)}
			<Table.Cell class="px-3 py-2 whitespace-nowrap">{formatDate(r.occurred_on)}</Table.Cell>
			<Table.Cell class="px-3 py-2">{r.unit_name ?? '-'}</Table.Cell>
			<Table.Cell class="px-3 py-2">
				<a
					class="text-primary underline"
					href={resolve('/(app)/quality/[recordId]', { recordId: r.id })}
				>
					{r.title}
				</a>
				{#if r.project_name}
					<span class="block text-xs text-muted-foreground">{r.project_name}</span>
				{/if}
				{#if r.patient_name}
					<span class="block text-xs text-muted-foreground">{r.patient_name} · {r.mrn}</span>
				{/if}
			</Table.Cell>
			<Table.Cell class="px-3 py-2">
				{#if r.level}<Badge tone={levelTone(r.level)}>{r.outcome}</Badge>{/if}
			</Table.Cell>
			<Table.Cell class="px-3 py-2">{t(`quality.status.${r.status}`)}</Table.Cell>
			<Table.Cell class="px-3 py-2">{r.author_name}</Table.Cell>
		{/snippet}
	</DataTable>
</Card>

<Dialog bind:open={picking} title="Buat catatan" description="Pilih formulirnya.">
	<div class="grid max-h-[60vh] gap-4 overflow-y-auto">
		<Field label="Cari" id="search"><Input id="search" bind:value={search} /></Field>
		{#each groups as g (g.name)}
			<div class="grid gap-1">
				<h3 class="text-sm font-semibold">{g.name}</h3>
				{#each g.items as f (f.code)}
					<a
						class="rounded-lg border p-3 text-sm hover:bg-muted"
						href={resolve('/(app)/quality/new/[code]', { code: f.code })}
					>
						<span class="font-semibold">{f.title}</span>
						<span class="block text-xs text-muted-foreground">{f.description}</span>
					</a>
				{/each}
			</div>
		{:else}
			<p class="text-sm text-muted-foreground">Tidak ada formulir yang cocok.</p>
		{/each}
	</div>
</Dialog>
