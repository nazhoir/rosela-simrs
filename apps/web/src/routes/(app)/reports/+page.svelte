<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Hospital reports for a period: the inpatient census and indicators per
     ward (RL 3.1), the beds as they are now (RL 1.3), morbidity of inpatients and outpatients (RL 4a and 4b)
     and outpatient visits by new and returning patients (RL 5), each
     downloadable as CSV. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, t } from '@rosela/i18n';
	import { Button, Card, DataTable, Field, Input, Table } from '@rosela/ui';
	import { api } from '#lib/api.js';
	import { downloadCsv, toCsv } from '#lib/browser.js';
	import FormError from '#lib/components/form-error.svelte';
	import { formatDate, monthStart, today } from '#lib/format.js';
	import { session } from '#lib/session.svelte.js';

	type View = 'inpatient' | 'beds' | 'morbidity_inpatient' | 'morbidity_outpatient' | 'outpatient';
	const facility_id = session.facilityId!;
	let view = $state<View>('inpatient');
	let from = $state(monthStart());
	let to = $state(today());
	let failure = $state<string | null>(null);
	let inpatient = $state<Schemas['InpatientReport'] | null>(null);
	let morbidity = $state<Schemas['MorbidityReport'] | null>(null);
	let outpatient = $state<Schemas['OutpatientReport'] | null>(null);
	let beds = $state<Schemas['BedCount'][]>([]);

	const views: { key: View; label: string }[] = [
		{ key: 'inpatient', label: 'Indikator rawat inap' },
		{ key: 'beds', label: 'Tempat tidur' },
		{ key: 'morbidity_inpatient', label: 'Morbiditas rawat inap' },
		{ key: 'morbidity_outpatient', label: 'Morbiditas rawat jalan' },
		{ key: 'outpatient', label: 'Kunjungan rawat jalan' }
	];

	async function load() {
		const path = { facility_id };
		failure = null;
		if (view === 'inpatient') {
			const { data, error } = await api.GET('/api/v1/facilities/{facility_id}/reports/inpatient', {
				params: { path, query: { from, to } }
			});
			if (data) inpatient = data;
			else failure = errorText(error);
		} else if (view === 'beds') {
			const { data, error } = await api.GET('/api/v1/facilities/{facility_id}/reports/beds', {
				params: { path }
			});
			if (data) beds = data.items;
			else failure = errorText(error);
		} else if (view === 'outpatient') {
			const { data, error } = await api.GET('/api/v1/facilities/{facility_id}/reports/outpatient', {
				params: { path, query: { from, to } }
			});
			if (data) outpatient = data;
			else failure = errorText(error);
		} else {
			const care = view === 'morbidity_inpatient' ? 'inpatient' : 'outpatient';
			const { data, error } = await api.GET('/api/v1/facilities/{facility_id}/reports/morbidity', {
				params: { path, query: { from, to, care } }
			});
			if (data) morbidity = data;
			else failure = errorText(error);
		}
	}
	$effect(() => {
		void view;
		void from;
		void to;
		void load();
	});

	const num = (v: number | null | undefined) =>
		v === null || v === undefined
			? '-'
			: v.toLocaleString('id-ID', { maximumFractionDigits: 2, minimumFractionDigits: 0 });

	const censusColumns: { key: keyof Schemas['WardCensus']; label: string }[] = [
		{ key: 'beds', label: 'Tempat tidur' },
		{ key: 'patients_at_start', label: 'Pasien awal' },
		{ key: 'admitted', label: 'Masuk' },
		{ key: 'transferred_in', label: 'Pindahan' },
		{ key: 'transferred_out', label: 'Dipindahkan' },
		{ key: 'discharged_alive', label: 'Keluar hidup' },
		{ key: 'died_before_48h', label: 'Mati < 48 jam' },
		{ key: 'died_after_48h', label: 'Mati ≥ 48 jam' },
		{ key: 'length_of_stay_days', label: 'Lama dirawat' },
		{ key: 'patient_days', label: 'Hari perawatan' },
		{ key: 'patients_at_end', label: 'Pasien akhir' },
		{ key: 'bor', label: 'BOR (%)' },
		{ key: 'alos', label: 'ALOS (hari)' },
		{ key: 'toi', label: 'TOI (hari)' },
		{ key: 'bto', label: 'BTO (kali)' },
		{ key: 'gdr', label: 'GDR (‰)' },
		{ key: 'ndr', label: 'NDR (‰)' }
	];

	const bedColumns = [
		{ key: 'beds', label: 'Tempat tidur' },
		{ key: 'occupied', label: 'Terisi' },
		{ key: 'out_of_use', label: 'Tidak dipakai' }
	] as const;

	function download(name: string, rows: Parameters<typeof toCsv>[0]) {
		downloadCsv(`${name}-${from}-${to}.csv`, toCsv(rows));
	}

	function exportCsv() {
		if (view === 'inpatient' && inpatient) {
			const rows = [...inpatient.wards, { ...inpatient.total, unit_name: 'Total' }];
			download('rl3-1', [
				['Ruang', ...censusColumns.map((c) => c.label)],
				...rows.map((w) => [w.unit_name, ...censusColumns.map((c) => w[c.key] as number | null)])
			]);
		} else if (view === 'beds') {
			download('rl1-3', [
				['Ruang', 'Kelas', ...bedColumns.map((c) => c.label)],
				...beds.map((b) => [
					b.unit_name,
					t(`care_class.${b.care_class}`),
					...bedColumns.map((c) => b[c.key])
				])
			]);
		} else if (view === 'outpatient' && outpatient) {
			download('rl5', [
				['Unit', 'Pasien baru', 'Pasien lama', 'Total'],
				...outpatient.units.map((u) => [u.unit_name, u.new_patients, u.returning, u.total]),
				['Total', outpatient.new_patients, outpatient.returning, outpatient.total]
			]);
		} else if (morbidity) {
			const m = morbidity;
			const inpatientCare = m.care === 'inpatient';
			download(m.care === 'inpatient' ? 'rl4a' : 'rl4b', [
				[
					'Kode ICD-10',
					'Diagnosis',
					...m.age_groups.map((g) => t(`report.age.${g}`)),
					'Laki-laki',
					'Perempuan',
					'Total',
					...(inpatientCare ? ['Mati'] : [])
				],
				...m.rows.map((r) => [
					r.code,
					r.display,
					...r.by_age,
					r.male,
					r.female,
					r.total,
					...(inpatientCare ? [r.died] : [])
				])
			]);
		}
	}
</script>

<div class="flex flex-wrap items-end justify-between gap-4">
	<div>
		<h1 class="text-2xl font-extrabold">{t('nav.reports')}</h1>
		<p class="text-sm text-muted-foreground">
			Indikator pelayanan dan laporan RL dihitung dari rekam medis pada periode yang dipilih.
		</p>
	</div>
	<div class="flex flex-wrap gap-1.5">
		{#each views as v (v.key)}
			<Button
				size="sm"
				variant={view === v.key ? 'default' : 'outline'}
				onclick={() => (view = v.key)}
			>
				{v.label}
			</Button>
		{/each}
	</div>
</div>

<div class="flex flex-wrap items-end gap-3">
	<Field label="Dari" id="from"><Input id="from" type="date" bind:value={from} /></Field>
	<Field label="Sampai" id="to"><Input id="to" type="date" bind:value={to} /></Field>
	<Button variant="outline" onclick={exportCsv}>Unduh CSV</Button>
</div>

<FormError message={failure} />

{#if view === 'inpatient' && inpatient}
	<div class="grid gap-3 sm:grid-cols-3 lg:grid-cols-6">
		{#each [{ k: 'bor', l: 'BOR', u: '%' }, { k: 'alos', l: 'ALOS', u: 'hari' }, { k: 'toi', l: 'TOI', u: 'hari' }, { k: 'bto', l: 'BTO', u: 'kali' }, { k: 'gdr', l: 'GDR', u: '‰' }, { k: 'ndr', l: 'NDR', u: '‰' }] as i (i.k)}
			<Card title={i.l}>
				<p class="font-heading text-2xl tabular-nums">
					{num(inpatient.total[i.k as keyof Schemas['WardCensus']] as number | null)}
					<span class="text-sm text-muted-foreground">{i.u}</span>
				</p>
			</Card>
		{/each}
	</div>
	<Card
		title="Kegiatan rawat inap {formatDate(inpatient.from)} sampai {formatDate(
			inpatient.to
		)} ({inpatient.days} hari)"
	>
		<div class="overflow-x-auto">
			<Table.Root class="w-full text-sm">
				<Table.Header class="text-left text-xs text-muted-foreground">
					<Table.Row>
						<Table.Head class="px-2 py-1">Ruang</Table.Head>
						{#each censusColumns as c (c.key)}
							<Table.Head class="px-2 py-1 text-right">{c.label}</Table.Head>
						{/each}
					</Table.Row>
				</Table.Header>
				<Table.Body>
					{#each [...inpatient.wards, { ...inpatient.total, unit_name: 'Total' }] as w, i (i)}
						<Table.Row class="border-t {w.unit_id ? '' : 'font-semibold'}">
							<Table.Cell class="px-2 py-1">{w.unit_name}</Table.Cell>
							{#each censusColumns as c (c.key)}
								<Table.Cell class="px-2 py-1 text-right tabular-nums">
									{num(w[c.key] as number | null)}
								</Table.Cell>
							{/each}
						</Table.Row>
					{/each}
				</Table.Body>
			</Table.Root>
		</div>
	</Card>
{:else if view === 'beds'}
	<Card
		title="Tempat tidur per ruang dan kelas"
		description="Keadaan sekarang, tidak mengikuti tanggal di atas."
	>
		<DataTable
			columns={['Ruang', 'Kelas', ...bedColumns.map((c) => c.label)]}
			rows={beds}
			empty="Belum ada tempat tidur yang didaftarkan."
		>
			{#snippet row(b)}
				<Table.Cell class="px-3 py-2">{b.unit_name}</Table.Cell>
				<Table.Cell class="px-3 py-2">{t(`care_class.${b.care_class}`)}</Table.Cell>
				{#each bedColumns as c (c.key)}
					<Table.Cell class="px-3 py-2 tabular-nums">{num(b[c.key])}</Table.Cell>
				{/each}
			{/snippet}
		</DataTable>
		<p class="mt-3 text-sm font-semibold">
			Jumlah {num(beds.reduce((n, b) => n + b.beds, 0))} tempat tidur, {num(
				beds.reduce((n, b) => n + b.occupied, 0)
			)} terisi.
		</p>
	</Card>
{:else if view === 'outpatient' && outpatient}
	<Card title="Kunjungan rawat jalan dan IGD">
		<Table.Root class="w-full text-sm">
			<Table.Header class="text-left text-xs text-muted-foreground">
				<Table.Row>
					<Table.Head class="px-2 py-1">Unit</Table.Head>
					<Table.Head class="px-2 py-1 text-right">Pasien baru</Table.Head>
					<Table.Head class="px-2 py-1 text-right">Pasien lama</Table.Head>
					<Table.Head class="px-2 py-1 text-right">Total</Table.Head>
				</Table.Row>
			</Table.Header>
			<Table.Body>
				{#each outpatient.units as u (u.unit_id)}
					<Table.Row class="border-t">
						<Table.Cell class="px-2 py-1">{u.unit_name}</Table.Cell>
						<Table.Cell class="px-2 py-1 text-right tabular-nums">{num(u.new_patients)}</Table.Cell>
						<Table.Cell class="px-2 py-1 text-right tabular-nums">{num(u.returning)}</Table.Cell>
						<Table.Cell class="px-2 py-1 text-right tabular-nums">{num(u.total)}</Table.Cell>
					</Table.Row>
				{/each}
				<Table.Row class="border-t font-semibold">
					<Table.Cell class="px-2 py-1">Total</Table.Cell>
					<Table.Cell class="px-2 py-1 text-right tabular-nums">
						{num(outpatient.new_patients)}
					</Table.Cell>
					<Table.Cell class="px-2 py-1 text-right tabular-nums">
						{num(outpatient.returning)}
					</Table.Cell>
					<Table.Cell class="px-2 py-1 text-right tabular-nums">{num(outpatient.total)}</Table.Cell>
				</Table.Row>
			</Table.Body>
		</Table.Root>
	</Card>
{:else if (view === 'morbidity_inpatient' || view === 'morbidity_outpatient') && morbidity}
	<Card
		title={morbidity.care === 'inpatient'
			? 'Pasien rawat inap yang keluar, menurut diagnosis utama'
			: 'Kasus baru rawat jalan dan IGD'}
	>
		<div class="overflow-x-auto">
			<Table.Root class="w-full text-sm">
				<Table.Header class="text-left text-xs text-muted-foreground">
					<Table.Row>
						<Table.Head class="px-2 py-1">ICD-10</Table.Head>
						<Table.Head class="px-2 py-1">Diagnosis</Table.Head>
						{#each morbidity.age_groups as g (g)}
							<Table.Head class="px-2 py-1 text-right">{t(`report.age.${g}`)}</Table.Head>
						{/each}
						<Table.Head class="px-2 py-1 text-right">L</Table.Head>
						<Table.Head class="px-2 py-1 text-right">P</Table.Head>
						<Table.Head class="px-2 py-1 text-right">Total</Table.Head>
						{#if morbidity.care === 'inpatient'}<Table.Head class="px-2 py-1 text-right">
								Mati
							</Table.Head>{/if}
					</Table.Row>
				</Table.Header>
				<Table.Body>
					{#each morbidity.rows as r (r.code)}
						<Table.Row class="border-t">
							<Table.Cell class="px-2 py-1 font-mono">{r.code}</Table.Cell>
							<Table.Cell class="px-2 py-1">{r.display}</Table.Cell>
							{#each r.by_age as n, i (i)}
								<Table.Cell class="px-2 py-1 text-right tabular-nums">{n || ''}</Table.Cell>
							{/each}
							<Table.Cell class="px-2 py-1 text-right tabular-nums">{r.male}</Table.Cell>
							<Table.Cell class="px-2 py-1 text-right tabular-nums">{r.female}</Table.Cell>
							<Table.Cell class="px-2 py-1 text-right font-semibold tabular-nums">
								{r.total}
							</Table.Cell>
							{#if morbidity.care === 'inpatient'}
								<Table.Cell class="px-2 py-1 text-right tabular-nums">{r.died}</Table.Cell>
							{/if}
						</Table.Row>
					{:else}
						<Table.Row>
							<Table.Cell class="px-2 py-2 text-muted-foreground" colspan={14}>
								Tidak ada kasus.
							</Table.Cell>
						</Table.Row>
					{/each}
				</Table.Body>
			</Table.Root>
		</div>
	</Card>
{/if}
