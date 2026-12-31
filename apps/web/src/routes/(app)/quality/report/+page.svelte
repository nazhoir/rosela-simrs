<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Counts, sums and rates of one quality or safety form per day, month or
     year, split by unit, result or the answers to a question. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, t } from '@rosela/i18n';
	import { Button, Card, DataTable, Field, Input, Select, Table } from '@rosela/ui';
	import { api } from '#lib/api.js';
	import { downloadCsv, toCsv } from '#lib/browser.js';
	import { qualityCategories, showNumber } from '#lib/clinical-forms.js';
	import FormError from '#lib/components/form-error.svelte';
	import { formatDate, monthStart, today } from '#lib/format.js';
	import { session } from '#lib/session.svelte.js';

	const facility_id = session.facilityId!;
	let from = $state(monthStart());
	let to = $state(today());
	let period = $state<'day' | 'month' | 'year'>('month');
	let form = $state('patient_safety_incident');
	let by = $state('');
	let show = $state('records');
	let forms = $state<Schemas['FormSummary'][]>([]);
	let definition = $state<Schemas['FormDefinition'] | null>(null);
	let summary = $state<Schemas['QualitySummary'] | null>(null);
	let failure = $state<string | null>(null);

	$effect(() => {
		api
			.GET('/api/v1/clinical-forms')
			.then(({ data }) => (forms = (data?.items ?? []).filter((f) => f.scope === 'facility')));
	});
	$effect(() => {
		api
			.GET('/api/v1/clinical-forms/{code}', { params: { path: { code: form } } })
			.then(({ data }) => {
				definition = data ?? null;
				// The rate is what a form with rates is read for.
				show = data?.measures?.[0]?.id ? `rate:${data.measures[0].id}` : 'records';
			});
	});
	$effect(() => {
		api
			.GET('/api/v1/facilities/{facility_id}/quality/summary', {
				params: {
					path: { facility_id },
					query: { form, from, to, period, by: by || undefined }
				}
			})
			.then(({ data, error }) => {
				summary = data ?? null;
				failure = data ? null : errorText(error);
			});
	});

	const items = $derived(definition?.sections.flatMap((s) => s.items) ?? []);
	const splits = $derived(items.filter((i) => ['choice', 'multi', 'yes_no'].includes(i.kind)));
	const numbers = $derived(items.filter((i) => i.kind === 'number' || i.kind === 'calculated'));
	const measure = $derived(definition?.measures?.find((m) => `rate:${m.id}` === show));
	const shownAs = $derived(
		measure
			? `${measure.label} (${measure.unit})`
			: (numbers.find((n) => `sum:${n.id}` === show)?.label ?? 'Jumlah catatan')
	);

	function cell(tally: Schemas['QualityTally']): string {
		if (show === 'records') return tally.records ? String(tally.records) : '';
		const value = show.startsWith('sum:')
			? tally.totals[show.slice(4)]
			: tally.rates[show.slice(5)];
		return value === undefined ? '' : showNumber(value);
	}
	const columns = $derived([
		by ? 'Kelompok' : 'Periode',
		...(summary?.periods ?? []).map((p) => (p.length === 10 ? formatDate(p) : p)),
		'Seluruhnya'
	]);
	const rows = $derived([
		...(by ? (summary?.rows ?? []) : []).map((r) => [
			r.label ?? 'Tidak diisi',
			...r.cells.map(cell),
			cell(r.total)
		]),
		...(!by && summary?.rows[0]
			? [[shownAs, ...summary.rows[0].cells.map(cell), cell(summary.total)]]
			: [])
	]);
</script>

<div>
	<h1 class="text-2xl font-extrabold">Rekap mutu dan keselamatan</h1>
	<p class="text-sm text-muted-foreground">Catatan yang dibatalkan tidak dihitung.</p>
</div>

<div class="flex flex-wrap items-end gap-3 print:hidden">
	<Field label="Formulir" id="form">
		<Select id="form" bind:value={form} onchange={() => (by = '')}>
			{#each qualityCategories as c (c)}
				<optgroup label={t(`form.category.${c}`)}>
					{#each forms.filter((f) => f.category === c) as f (f.code)}
						<option value={f.code}>{f.title}</option>
					{/each}
				</optgroup>
			{/each}
		</Select>
	</Field>
	<Field label="Dari" id="from"><Input id="from" type="date" bind:value={from} /></Field>
	<Field label="Sampai" id="to"><Input id="to" type="date" bind:value={to} /></Field>
	<Field label="Per" id="period">
		<Select id="period" bind:value={period}>
			<option value="day">Hari</option>
			<option value="month">Bulan</option>
			<option value="year">Tahun</option>
		</Select>
	</Field>
	<Field label="Kelompokkan" id="by">
		<Select id="by" bind:value={by}>
			<option value="">Tidak dikelompokkan</option>
			<option value="unit">Unit</option>
			<option value="level">Hasil</option>
			{#each splits as i (i.id)}<option value={i.id}>{i.label}</option>{/each}
		</Select>
	</Field>
	<Field label="Tampilkan" id="show">
		<Select id="show" bind:value={show}>
			<option value="records">Jumlah catatan</option>
			{#each definition?.measures ?? [] as m (m.id)}
				<option value="rate:{m.id}">{m.label} ({m.unit})</option>
			{/each}
			{#each numbers as n (n.id)}<option value="sum:{n.id}">Jumlah {n.label}</option>{/each}
		</Select>
	</Field>
	<Button
		variant="outline"
		disabled={!rows.length}
		onclick={() => downloadCsv(`rekap-${form}-${from}-${to}.csv`, toCsv([columns, ...rows]))}
	>
		Unduh CSV
	</Button>
	<Button variant="outline" onclick={() => window.print()}>Cetak</Button>
</div>

<FormError message={failure} />
{#if summary}
	<Card
		title={definition?.title ?? ''}
		description="{shownAs}, {formatDate(summary.from)} sampai {formatDate(summary.to)}"
	>
		<div class="overflow-x-auto">
			<DataTable {columns} {rows} empty="Belum ada catatan pada periode ini.">
				{#snippet row(r)}
					{#each r as value, n (n)}
						<Table.Cell class="px-3 py-2 {n ? 'tabular-nums' : 'font-semibold'}">
							{value}
						</Table.Cell>
					{/each}
				{/snippet}
			</DataTable>
		</div>
	</Card>
{/if}
