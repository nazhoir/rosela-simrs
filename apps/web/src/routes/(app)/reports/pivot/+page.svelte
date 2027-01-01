<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Reports that the user puts together: pick a ready-made one or choose
     what to count, by what, over which period, and print or download it. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, t } from '@rosela/i18n';
	import {
		Badge,
		Button,
		Card,
		Checkbox,
		Dialog,
		Field,
		FieldLegend,
		FieldSet,
		Input,
		Select,
		Table
	} from '@rosela/ui';
	import { api } from '#lib/api.js';
	import { downloadCsv, toCsv } from '#lib/browser.js';
	import FormError from '#lib/components/form-error.svelte';
	import { formatDate, monthStart, today } from '#lib/format.js';
	import { toggle } from '#lib/forms.js';
	import {
		measureText,
		numberText,
		presets,
		valueText,
		type Filter,
		type Preset
	} from '#lib/pivot.js';
	import { session } from '#lib/session.svelte.js';

	const facility_id = session.facilityId!;
	let datasets = $state<Schemas['ReportDataset'][]>([]);
	let title = $state('');
	let dataset = $state('');
	let rows = $state<string[]>([]);
	let column = $state('');
	let measures = $state<string[]>([]);
	let filters = $state<Filter[]>([]);
	let top = $state('');
	let from = $state(monthStart());
	let to = $state(today());
	let report = $state<Schemas['PivotReport'] | null>(null);
	let failure = $state<string | null>(null);
	let loading = $state(false);
	let picking = $state(false);
	let search = $state('');
	/** The dimension whose values are being picked, and what there is. */
	let filtering = $state('');
	let choosing = $state(false);
	let options = $state<(string | null)[]>([]);
	let chosen = $state<(string | null)[]>([]);
	let latest = 0;

	const set = $derived(datasets.find((d) => d.code === dataset));
	const dimension = (code: string) => set?.dimensions.find((d) => d.code === code);
	const measure = (code: string) => set?.measures.find((m) => m.code === code);
	const offered = $derived.by(() => {
		const known = new Map(datasets.map((d) => [d.code, d]));
		const wanted = search.trim().toLowerCase();
		const found = presets.filter((p) => {
			const d = known.get(p.dataset);
			const dims = [...(p.rows ?? []), ...(p.column ? [p.column] : [])];
			return (
				d &&
				dims.every((x) => d.dimensions.some((y) => y.code === x)) &&
				p.measures.every((x) => d.measures.some((y) => y.code === x)) &&
				`${p.group} ${p.title}`.toLowerCase().includes(wanted)
			);
		});
		return [...new Set(found.map((p) => p.group))].map((name) => ({
			name,
			items: found.filter((p) => p.group === name)
		}));
	});

	$effect(() => {
		api
			.GET('/api/v1/facilities/{facility_id}/reports/datasets', {
				params: { path: { facility_id } }
			})
			.then(({ data, error }) => {
				datasets = data?.items ?? [];
				failure = data ? null : errorText(error);
				const first = presets.find((p) => p.dataset === datasets[0]?.code);
				if (first) use(first);
			});
	});

	function use(p: Preset) {
		title = p.title;
		dataset = p.dataset;
		rows = [...(p.rows ?? [])];
		column = p.column ?? '';
		measures = [...p.measures];
		filters = (p.filters ?? []).map((f) => ({ ...f, values: [...f.values] }));
		top = p.top ? String(p.top) : '';
		picking = false;
	}

	/** Another dataset has other properties: start over. */
	function changeDataset() {
		const first = set?.measures[0]?.code;
		title = '';
		rows = ['month'];
		column = '';
		measures = first ? [first] : [];
		filters = [];
		top = '';
	}

	async function ask(q: Omit<Schemas['PivotQuery'], 'dataset' | 'from' | 'to'>) {
		return api.POST('/api/v1/facilities/{facility_id}/reports/pivot', {
			params: { path: { facility_id } },
			body: { dataset, from, to, ...q }
		});
	}

	$effect(() => {
		if (!dataset || !from || !to || measures.length === 0) return;
		const call = ++latest;
		loading = true;
		ask({
			rows,
			column: column || undefined,
			// One across leaves room for one number.
			measures: column ? measures.slice(0, 1) : measures,
			filters,
			top: Number(top) || undefined
		}).then(({ data, error }) => {
			if (call !== latest) return;
			loading = false;
			report = data ?? null;
			failure = data ? null : errorText(error);
		});
	});

	function changeRow(n: number, code: string) {
		rows = code ? rows.with(n, code) : rows.filter((_, i) => i !== n);
	}

	async function openFilter(code: string) {
		const known = dimension(code)?.values ?? [];
		chosen = [...(filters.find((f) => f.dimension === code)?.values ?? [])];
		options = known.length ? [...known, null] : [];
		filtering = code;
		choosing = true;
		if (known.length === 0) {
			const { data, error } = await ask({ rows: [code], measures: [set!.measures[0]!.code] });
			options = data?.rows.map((r) => r.labels[0] ?? null) ?? [];
			failure = data ? null : errorText(error);
		}
	}
	function saveFilter() {
		const others = filters.filter((f) => f.dimension !== filtering);
		filters = chosen.length ? [...others, { dimension: filtering, values: [...chosen] }] : others;
		choosing = false;
	}

	const shown = $derived(column ? measure(measures[0] ?? '') : undefined);
	/** Above the numbers: values of the column, or the measures. */
	const heads = $derived(
		(report?.columns ?? []).map((c) =>
			column ? valueText(dimension(column), c) : measureText(measure(c ?? ''))
		)
	);
	const unitOf = (n: number) => (column ? shown : measure(report?.columns[n] ?? ''))?.unit;
	/** The longest bar beside one row of a single measure. */
	const largest = $derived(
		rows.length === 1 && (column || measures.length === 1)
			? Math.max(0, ...(report?.rows ?? []).map((r) => r.total ?? 0))
			: 0
	);
	const name = $derived(title || (set ? t(`pivot.dataset.${set.code}`) : ''));
	const filterText = (f: Filter) =>
		`${t(`pivot.dimension.${f.dimension}`)}: ${f.values.map((v) => valueText(dimension(f.dimension), v)).join(', ')}`;

	function exportCsv() {
		if (!report) return;
		const head = [
			...rows.map((r) => t(`pivot.dimension.${r}`)),
			...heads,
			...(column ? ['Seluruhnya'] : [])
		];
		downloadCsv(
			`${name.toLowerCase().replaceAll(/[^a-z0-9]+/g, '-')}-${from}-${to}.csv`,
			toCsv([
				head,
				...report.rows.map((r) => [
					...r.labels.map((v, n) => valueText(dimension(rows[n]!), v)),
					...r.values,
					...(column ? [r.total] : [])
				]),
				[
					...rows.map((_, n) => (n === 0 ? 'Seluruhnya' : '')),
					...report.totals,
					...(column ? [report.total] : [])
				]
			])
		);
	}
</script>

{#snippet dimensionOptions(skip: string[])}
	{#each set?.dimensions.filter((d) => !skip.includes(d.code)) ?? [] as d (d.code)}
		<option value={d.code}>{t(`pivot.dimension.${d.code}`)}</option>
	{/each}
{/snippet}

<div class="flex flex-wrap items-start justify-between gap-3">
	<div>
		<h1 class="text-2xl font-extrabold">{t('nav.pivot')}</h1>
		<p class="text-sm text-muted-foreground print:hidden">
			Pilih laporan siap pakai, lalu ubah pengelompokan, angka dan saringannya bila perlu.
		</p>
	</div>
	<Button class="print:hidden" onclick={() => (picking = true)}>Laporan siap pakai</Button>
</div>

<FormError message={failure} />

{#if set}
	<Card title="Isi laporan" class="print:hidden" contentClass="grid gap-4">
		<div class="flex flex-wrap items-end gap-3">
			<Field label="Data" id="dataset">
				<Select id="dataset" bind:value={dataset} onchange={changeDataset}>
					{#each datasets as d (d.code)}
						<option value={d.code}>{t(`pivot.dataset.${d.code}`)}</option>
					{/each}
				</Select>
			</Field>
			<Field label="Dari" id="from"><Input id="from" type="date" bind:value={from} /></Field>
			<Field label="Sampai" id="to"><Input id="to" type="date" bind:value={to} /></Field>
			<Field label="Paling banyak (baris)" id="top">
				<Input id="top" type="number" min="1" max="1000" placeholder="Semua" bind:value={top} />
			</Field>
		</div>
		<div class="flex flex-wrap items-end gap-3">
			{#each rows as code, n (code)}
				<Field label="Baris {n + 1}" id="row-{n}">
					<Select
						id="row-{n}"
						value={code}
						onchange={(e: Event) => changeRow(n, (e.currentTarget as HTMLSelectElement).value)}
					>
						<option value="">Hapus kelompok ini</option>
						{@render dimensionOptions([...rows.filter((r) => r !== code), column])}
					</Select>
				</Field>
			{/each}
			{#if rows.length < 8}
				<Field label="Tambah baris" id="row-add">
					<Select
						id="row-add"
						value=""
						onchange={(e: Event) => {
							const select = e.currentTarget as HTMLSelectElement;
							if (select.value) rows = [...rows, select.value];
							select.value = '';
						}}
					>
						<option value="">Pilih kelompok</option>
						{@render dimensionOptions([...rows, column])}
					</Select>
				</Field>
			{/if}
			<Field label="Kolom" id="column">
				<Select id="column" bind:value={column}>
					<option value="">Angka yang dipilih</option>
					{@render dimensionOptions(rows)}
				</Select>
			</Field>
		</div>
		{#if column}
			<Field label="Angka" id="measure">
				<Select
					id="measure"
					value={measures[0]}
					onchange={(e: Event) => (measures = [(e.currentTarget as HTMLSelectElement).value])}
				>
					{#each set.measures as m (m.code)}<option value={m.code}>{measureText(m)}</option>{/each}
				</Select>
			</Field>
		{:else}
			<FieldSet class="grid gap-1.5 sm:grid-cols-2 lg:grid-cols-3">
				<FieldLegend class="mb-1 text-sm font-medium">Angka</FieldLegend>
				{#each set.measures as m (m.code)}
					<label class="flex items-center gap-2 text-sm">
						<Checkbox
							checked={measures.includes(m.code)}
							disabled={!measures.includes(m.code) && measures.length >= 8}
							onCheckedChange={(on) => (measures = toggle(measures, m.code, on))}
						/>
						{measureText(m)}
					</label>
				{/each}
			</FieldSet>
		{/if}
		<div class="flex flex-wrap items-center gap-2">
			{#each filters as f (f.dimension)}
				<Button size="sm" variant="outline" onclick={() => openFilter(f.dimension)}>
					{filterText(f)}
				</Button>
			{/each}
			<Field label="Tambah saringan" id="filter-add">
				<Select
					id="filter-add"
					value=""
					onchange={(e: Event) => {
						const select = e.currentTarget as HTMLSelectElement;
						if (select.value) void openFilter(select.value);
						select.value = '';
					}}
				>
					<option value="">Pilih kelompok</option>
					{@render dimensionOptions(filters.map((f) => f.dimension))}
				</Select>
			</Field>
		</div>
	</Card>
{/if}

{#if report && set}
	<Card
		title={name}
		description="{formatDate(from)} sampai {formatDate(to)}{shown
			? ` · ${measureText(shown)}`
			: ''}{filters.length ? ` · ${filters.map(filterText).join('; ')}` : ''}"
	>
		{#snippet actions()}
			<div class="flex flex-wrap gap-2 print:hidden">
				<Button size="sm" variant="outline" onclick={exportCsv}>Unduh CSV</Button>
				<Button size="sm" variant="outline" onclick={() => window.print()}>Cetak</Button>
			</div>
		{/snippet}
		<div class="overflow-x-auto {loading ? 'opacity-60' : ''}">
			<Table.Root>
				<Table.Header>
					<Table.Row class="hover:bg-transparent">
						{#each rows as r (r)}
							<Table.Head class="px-3 text-muted-foreground">
								{t(`pivot.dimension.${r}`)}
							</Table.Head>
						{/each}
						{#each heads as h, n (n)}
							<Table.Head class="px-3 text-right text-muted-foreground">{h}</Table.Head>
						{/each}
						{#if column}
							<Table.Head class="px-3 text-right text-muted-foreground">Seluruhnya</Table.Head>
						{/if}
						{#if largest > 0}<Table.Head class="w-40 print:hidden"></Table.Head>{/if}
					</Table.Row>
				</Table.Header>
				<Table.Body>
					{#each report.rows as r, i (i)}
						<Table.Row>
							{#each r.labels as v, n (n)}
								<Table.Cell class="px-3 py-1.5">{valueText(dimension(rows[n]!), v)}</Table.Cell>
							{/each}
							{#each r.values as v, n (n)}
								<Table.Cell class="px-3 py-1.5 text-right tabular-nums">
									{numberText(v, unitOf(n))}
								</Table.Cell>
							{/each}
							{#if column}
								<Table.Cell class="px-3 py-1.5 text-right font-semibold tabular-nums">
									{numberText(r.total, shown?.unit)}
								</Table.Cell>
							{/if}
							{#if largest > 0}
								<Table.Cell class="px-3 py-1.5 print:hidden" aria-hidden="true">
									<div
										class="h-2 rounded-full bg-primary"
										style:width="{Math.max(0, ((r.total ?? 0) / largest) * 100)}%"
									></div>
								</Table.Cell>
							{/if}
						</Table.Row>
					{:else}
						{#if rows.length}
							<Table.Row class="hover:bg-transparent">
								<Table.Cell
									class="px-3 py-6 text-center text-muted-foreground"
									colspan={rows.length + heads.length + 2}
								>
									Belum ada data pada periode ini.
								</Table.Cell>
							</Table.Row>
						{/if}
					{/each}
					{#if report.rows.length || !rows.length}
						<Table.Row class="border-t-2 font-semibold">
							{#if rows.length}
								<Table.Cell class="px-3 py-1.5" colspan={rows.length}>Seluruhnya</Table.Cell>
							{/if}
							{#each report.totals as v, n (n)}
								<Table.Cell class="px-3 py-1.5 text-right tabular-nums">
									{numberText(v, unitOf(n))}
								</Table.Cell>
							{/each}
							{#if column}
								<Table.Cell class="px-3 py-1.5 text-right tabular-nums">
									{numberText(report.total, shown?.unit)}
								</Table.Cell>
							{/if}
							{#if largest > 0}<Table.Cell class="print:hidden"></Table.Cell>{/if}
						</Table.Row>
					{/if}
				</Table.Body>
			</Table.Root>
		</div>
		{#if report.row_count > report.rows.length}
			<p class="mt-2 text-xs text-muted-foreground">
				Menampilkan {report.rows.length} dari {report.row_count} baris. Baris Seluruhnya menghitung semuanya.
			</p>
		{/if}
	</Card>
{/if}

<Dialog bind:open={picking} title="Laporan siap pakai">
	<div class="grid max-h-[65vh] gap-4 overflow-y-auto">
		<Field label="Cari laporan" id="search"><Input id="search" bind:value={search} /></Field>
		{#each offered as g (g.name)}
			<div class="grid gap-1">
				<h3 class="text-sm font-semibold">{g.name}</h3>
				{#each g.items as p (p.title)}
					<Button
						variant="ghost"
						class="h-auto justify-start text-left font-normal whitespace-normal"
						onclick={() => use(p)}
					>
						{p.title}
					</Button>
				{/each}
			</div>
		{:else}
			<p class="text-sm text-muted-foreground">Tidak ada laporan yang cocok.</p>
		{/each}
	</div>
</Dialog>

<Dialog
	bind:open={choosing}
	title="Saring {t(`pivot.dimension.${filtering}`).toLowerCase()}"
	description="Hanya catatan dengan nilai yang dicentang yang dihitung."
	size="sm"
>
	<div class="grid max-h-[50vh] gap-1.5 overflow-y-auto">
		{#each options as v (v)}
			<label class="flex items-center gap-2 text-sm">
				<Checkbox
					checked={chosen.includes(v)}
					onCheckedChange={(on) => (chosen = toggle(chosen, v, on))}
				/>
				{valueText(dimension(filtering), v)}
			</label>
		{:else}
			<p class="text-sm text-muted-foreground">Belum ada data pada periode ini.</p>
		{/each}
	</div>
	<div class="mt-4 flex gap-2">
		<Button onclick={saveFilter}>Pakai</Button>
		{#if chosen.length}<Badge>{chosen.length} dipilih</Badge>{/if}
	</div>
</Dialog>
