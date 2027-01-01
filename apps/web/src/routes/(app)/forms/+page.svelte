<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Register of signed screenings in a period: how many at each level, and
     the patients behind them, for follow-up and programme reports. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, t } from '@rosela/i18n';
	import { Badge, Button, Card, DataTable, Field, Input, Select, Table } from '@rosela/ui';
	import { resolve } from '$app/paths';
	import { api } from '#lib/api.js';
	import { downloadCsv, toCsv } from '#lib/browser.js';
	import { categories, levelTone, placeOf } from '#lib/clinical-forms.js';
	import FormError from '#lib/components/form-error.svelte';
	import { formatDate, monthStart, sexShort, today } from '#lib/format.js';
	import { session } from '#lib/session.svelte.js';

	const facility_id = session.facilityId!;
	const levels = ['normal', 'low', 'moderate', 'high', 'critical'] as const;
	let from = $state(monthStart());
	let to = $state(today());
	let category = $state<(typeof categories)[number]>('screening');
	let form = $state('');
	let level = $state('');
	let forms = $state<Schemas['FormSummary'][]>([]);
	let register = $state<Schemas['FormRegister'] | null>(null);
	let failure = $state<string | null>(null);

	$effect(() => {
		api.GET('/api/v1/clinical-forms').then(({ data }) => (forms = data?.items ?? []));
	});
	$effect(() => {
		api
			.GET('/api/v1/facilities/{facility_id}/forms', {
				params: {
					path: { facility_id },
					query: {
						category,
						from,
						to,
						form: form || undefined,
						level: (level || undefined) as Schemas['FormLevel'] | undefined
					}
				}
			})
			.then(({ data, error }) => {
				if (data) register = data;
				failure = data ? null : errorText(error);
			});
	});

	const recap = $derived.by(() => {
		const rows = register?.recap ?? [];
		return [...new Set(rows.map((r) => r.form))].map((code) => {
			const mine = rows.filter((r) => r.form === code);
			const counts = levels.map((l) => mine.find((r) => r.level === l)?.records ?? 0);
			const none = mine.find((r) => !r.level)?.records ?? 0;
			counts.push(none);
			return { title: mine[0]!.title, counts, total: counts.reduce((a, b) => a + b, 0) };
		});
	});

	function exportCsv() {
		downloadCsv(
			`${category}-${from}-${to}.csv`,
			toCsv([
				[
					'Tanggal',
					'No. RM',
					'Pasien',
					'L/P',
					'Umur',
					'Unit',
					'Formulir',
					'Hasil',
					'Tingkat',
					'Petugas'
				],
				...(register?.items ?? []).map((i) => [
					i.visit_date,
					i.mrn,
					i.patient_name,
					sexShort(i.sex),
					i.age_years,
					placeOf(i),
					i.title,
					i.outcome,
					i.level ? t(`form.level.${i.level}`) : '',
					i.author_name
				])
			])
		);
	}
</script>

<div>
	<h1 class="text-2xl font-extrabold">{t('nav.screening')}</h1>
	<p class="text-sm text-muted-foreground">
		Skrining, pengkajian dan formulir lain yang sudah ditandatangani. Isi formulir dari antrean poli
		atau rekam medis pasien.
	</p>
</div>

<div class="flex flex-wrap items-end gap-3 print:hidden">
	<Field label="Dari" id="from"><Input id="from" type="date" bind:value={from} /></Field>
	<Field label="Sampai" id="to"><Input id="to" type="date" bind:value={to} /></Field>
	<Field label="Jenis" id="category">
		<Select id="category" bind:value={category} onchange={() => (form = '')}>
			{#each categories as c (c)}<option value={c}>{t(`form.category.${c}`)}</option>{/each}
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
	<Field label="Tingkat" id="level">
		<Select id="level" bind:value={level}>
			<option value="">Semua</option>
			{#each levels as l (l)}<option value={l}>{t(`form.level.${l}`)}</option>{/each}
		</Select>
	</Field>
	<Button variant="outline" disabled={!register?.items.length} onclick={exportCsv}>
		Unduh CSV
	</Button>
	<Button variant="outline" onclick={() => window.print()}>Cetak</Button>
</div>

<FormError message={failure} />

{#if register}
	<Card title="Rekap {formatDate(register.from)} sampai {formatDate(register.to)}">
		<DataTable
			columns={['Formulir', ...levels.map((l) => t(`form.level.${l}`)), 'Tanpa tingkat', 'Total']}
			rows={recap}
			empty="Belum ada formulir pada periode ini."
		>
			{#snippet row(r)}
				<Table.Cell class="px-3 py-2">{r.title}</Table.Cell>
				{#each r.counts as n, i (i)}
					<Table.Cell class="px-3 py-2 tabular-nums">{n || ''}</Table.Cell>
				{/each}
				<Table.Cell class="px-3 py-2 font-semibold tabular-nums">{r.total}</Table.Cell>
			{/snippet}
		</DataTable>
	</Card>
	<Card
		title="Pasien"
		description={register.total > register.items.length
			? `Menampilkan ${register.items.length} terbaru dari ${register.total}. Persempit periodenya untuk melihat sisanya.`
			: undefined}
	>
		<DataTable
			columns={['Tanggal', 'Pasien', 'Unit', 'Formulir', 'Hasil', 'Petugas']}
			rows={register.items}
		>
			{#snippet row(i)}
				<Table.Cell class="px-3 py-2 whitespace-nowrap">{formatDate(i.visit_date)}</Table.Cell>
				<Table.Cell class="px-3 py-2">
					<span class="font-semibold">{i.patient_name}</span>
					<span class="block text-xs text-muted-foreground">
						{i.mrn} · {sexShort(i.sex)} · {i.age_years} th
					</span>
				</Table.Cell>
				<Table.Cell class="px-3 py-2">{placeOf(i)}</Table.Cell>
				<Table.Cell class="px-3 py-2">
					<a
						class="text-primary underline"
						href={resolve('/(app)/forms/[formId]', { formId: i.id })}
					>
						{i.title}
					</a>
				</Table.Cell>
				<Table.Cell class="px-3 py-2">
					{#if i.level}<Badge tone={levelTone(i.level)}>{i.outcome}</Badge>{/if}
				</Table.Cell>
				<Table.Cell class="px-3 py-2">{i.author_name}</Table.Cell>
			{/snippet}
		</DataTable>
	</Card>
{/if}
