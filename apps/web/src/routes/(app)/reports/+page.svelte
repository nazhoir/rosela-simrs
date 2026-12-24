<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Hospital reports for a period: the inpatient census and indicators per
     ward (RL 3.1), morbidity of inpatients and outpatients (RL 4a and 4b)
     and outpatient visits by new and returning patients (RL 5), each
     downloadable as CSV. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, t } from '@rosela/i18n';
	import { Button, Card, Field, Input } from '@rosela/ui';
	import { api } from '#lib/api.js';
	import FormError from '#lib/components/form-error.svelte';
	import { formatDate } from '#lib/format.js';
	import { session } from '#lib/session.svelte.js';

	type View = 'inpatient' | 'morbidity_inpatient' | 'morbidity_outpatient' | 'outpatient';
	const facility_id = session.facilityId!;
	const today = () => new Date().toLocaleDateString('sv-SE', { timeZone: 'Asia/Jakarta' });
	let view = $state<View>('inpatient');
	let from = $state(today().slice(0, 8) + '01');
	let to = $state(today());
	let failure = $state<string | null>(null);
	let inpatient = $state<Schemas['InpatientReport'] | null>(null);
	let morbidity = $state<Schemas['MorbidityReport'] | null>(null);
	let outpatient = $state<Schemas['OutpatientReport'] | null>(null);

	const views: { key: View; label: string }[] = [
		{ key: 'inpatient', label: 'Indikator rawat inap' },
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

	function download(name: string, rows: (string | number | null | undefined)[][]) {
		const cell = (v: string | number | null | undefined) => {
			const s = v === null || v === undefined ? '' : String(v);
			return /[",;\n]/.test(s) ? `"${s.replaceAll('"', '""')}"` : s;
		};
		const text = rows.map((r) => r.map(cell).join(',')).join('\n');
		const url = URL.createObjectURL(new Blob([text], { type: 'text/csv;charset=utf-8' }));
		const a = document.createElement('a');
		a.href = url;
		a.download = `${name}-${from}-${to}.csv`;
		a.click();
		URL.revokeObjectURL(url);
	}

	function exportCsv() {
		if (view === 'inpatient' && inpatient) {
			const rows = [...inpatient.wards, { ...inpatient.total, unit_name: 'Total' }];
			download('rl3-1', [
				['Ruang', ...censusColumns.map((c) => c.label)],
				...rows.map((w) => [w.unit_name, ...censusColumns.map((c) => w[c.key] as number | null)])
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
			<table class="w-full text-sm">
				<thead class="text-left text-xs text-muted-foreground">
					<tr>
						<th class="px-2 py-1">Ruang</th>
						{#each censusColumns as c (c.key)}
							<th class="px-2 py-1 text-right">{c.label}</th>
						{/each}
					</tr>
				</thead>
				<tbody>
					{#each [...inpatient.wards, { ...inpatient.total, unit_name: 'Total' }] as w, i (i)}
						<tr class="border-t {w.unit_id ? '' : 'font-semibold'}">
							<td class="px-2 py-1">{w.unit_name}</td>
							{#each censusColumns as c (c.key)}
								<td class="px-2 py-1 text-right tabular-nums">{num(w[c.key] as number | null)}</td>
							{/each}
						</tr>
					{/each}
				</tbody>
			</table>
		</div>
	</Card>
{:else if view === 'outpatient' && outpatient}
	<Card title="Kunjungan rawat jalan dan IGD">
		<table class="w-full text-sm">
			<thead class="text-left text-xs text-muted-foreground">
				<tr>
					<th class="px-2 py-1">Unit</th>
					<th class="px-2 py-1 text-right">Pasien baru</th>
					<th class="px-2 py-1 text-right">Pasien lama</th>
					<th class="px-2 py-1 text-right">Total</th>
				</tr>
			</thead>
			<tbody>
				{#each outpatient.units as u (u.unit_id)}
					<tr class="border-t">
						<td class="px-2 py-1">{u.unit_name}</td>
						<td class="px-2 py-1 text-right tabular-nums">{num(u.new_patients)}</td>
						<td class="px-2 py-1 text-right tabular-nums">{num(u.returning)}</td>
						<td class="px-2 py-1 text-right tabular-nums">{num(u.total)}</td>
					</tr>
				{/each}
				<tr class="border-t font-semibold">
					<td class="px-2 py-1">Total</td>
					<td class="px-2 py-1 text-right tabular-nums">{num(outpatient.new_patients)}</td>
					<td class="px-2 py-1 text-right tabular-nums">{num(outpatient.returning)}</td>
					<td class="px-2 py-1 text-right tabular-nums">{num(outpatient.total)}</td>
				</tr>
			</tbody>
		</table>
	</Card>
{:else if (view === 'morbidity_inpatient' || view === 'morbidity_outpatient') && morbidity}
	<Card
		title={morbidity.care === 'inpatient'
			? 'Pasien rawat inap yang keluar, menurut diagnosis utama'
			: 'Kasus baru rawat jalan dan IGD'}
	>
		<div class="overflow-x-auto">
			<table class="w-full text-sm">
				<thead class="text-left text-xs text-muted-foreground">
					<tr>
						<th class="px-2 py-1">ICD-10</th>
						<th class="px-2 py-1">Diagnosis</th>
						{#each morbidity.age_groups as g (g)}
							<th class="px-2 py-1 text-right">{t(`report.age.${g}`)}</th>
						{/each}
						<th class="px-2 py-1 text-right">L</th>
						<th class="px-2 py-1 text-right">P</th>
						<th class="px-2 py-1 text-right">Total</th>
						{#if morbidity.care === 'inpatient'}<th class="px-2 py-1 text-right">Mati</th>{/if}
					</tr>
				</thead>
				<tbody>
					{#each morbidity.rows as r (r.code)}
						<tr class="border-t">
							<td class="px-2 py-1 font-mono">{r.code}</td>
							<td class="px-2 py-1">{r.display}</td>
							{#each r.by_age as n, i (i)}
								<td class="px-2 py-1 text-right tabular-nums">{n || ''}</td>
							{/each}
							<td class="px-2 py-1 text-right tabular-nums">{r.male}</td>
							<td class="px-2 py-1 text-right tabular-nums">{r.female}</td>
							<td class="px-2 py-1 text-right font-semibold tabular-nums">{r.total}</td>
							{#if morbidity.care === 'inpatient'}
								<td class="px-2 py-1 text-right tabular-nums">{r.died}</td>
							{/if}
						</tr>
					{:else}
						<tr><td class="px-2 py-2 text-muted-foreground" colspan="14">Tidak ada kasus.</td></tr>
					{/each}
				</tbody>
			</table>
		</div>
	</Card>
{/if}
