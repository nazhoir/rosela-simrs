<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Folder movements of a period by clinic, with how long they took. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText } from '@rosela/i18n';
	import { Button, Card, DataTable, Field, Input, Table } from '@rosela/ui';
	import { api } from '#lib/api.js';
	import { downloadCsv, toCsv } from '#lib/browser.js';
	import FormError from '#lib/components/form-error.svelte';
	import { monthStart, today } from '#lib/format.js';
	import { session } from '#lib/session.svelte.js';

	const facility_id = session.facilityId!;
	const columns = [
		'Unit',
		'Kunjungan',
		'Dikirim',
		'Diterima',
		'Ke rawat inap',
		'Kembali',
		'Masih di luar',
		'Tidak ditemukan',
		'Rata-rata penyiapan',
		'Median penyiapan',
		'Rata-rata di luar'
	];
	let from = $state(monthStart());
	let to = $state(today());
	let rows = $state<Schemas['FolderSummary'][]>([]);
	let failure = $state<string | null>(null);

	$effect(() => {
		api
			.GET('/api/v1/facilities/{facility_id}/paper-records/summary', {
				params: { path: { facility_id }, query: { from, to } }
			})
			.then(({ data, error }) => {
				rows = data?.items ?? [];
				failure = data ? null : errorText(error);
			});
	});

	const counts = (r: Schemas['FolderSummary']) => [
		r.visits,
		r.sent,
		r.received,
		r.to_ward,
		r.returned,
		r.out,
		r.missing
	];
	const times = (r: Schemas['FolderSummary']) => [
		r.prepare_average,
		r.prepare_median,
		r.away_average
	];
	/** Minutes as 9 menit or 3 jam 5 menit. */
	function duration(minutes: number | null | undefined): string {
		if (minutes == null) return '-';
		const all = Math.round(minutes);
		const hours = Math.floor(all / 60);
		return hours ? `${hours} jam ${all % 60} menit` : `${all} menit`;
	}

	function save() {
		const head = columns.map((c, i) => (i > 7 ? `${c} (menit)` : c));
		const body = rows.map((r) => [
			r.unit,
			...counts(r),
			...times(r).map((m) => (m == null ? '' : Math.round(m)))
		]);
		downloadCsv(`rekap-berkas-${from}-${to}.csv`, toCsv([head, ...body]));
	}
</script>

<FormError message={failure} />
<Card>
	<div class="mb-3 flex flex-wrap items-end gap-3">
		<Field label="Kunjungan dari" id="from">
			<Input id="from" type="date" required bind:value={from} />
		</Field>
		<Field label="Sampai" id="to"><Input id="to" type="date" required bind:value={to} /></Field>
		<Button variant="outline" disabled={!rows.length} onclick={save}>Unduh CSV</Button>
	</div>
	<p class="mb-3 text-sm text-muted-foreground">
		Waktu penyiapan dihitung dari pendaftaran sampai berkas dikirim.
	</p>
	<DataTable {columns} {rows} empty="Belum ada kunjungan pada periode ini.">
		{#snippet row(r)}
			<Table.Cell class="px-3 py-2 font-medium">{r.unit}</Table.Cell>
			{#each counts(r) as n, i (i)}
				<Table.Cell class="px-3 py-2 tabular-nums">{n}</Table.Cell>
			{/each}
			{#each times(r) as m, i (i)}
				<Table.Cell class="px-3 py-2">{duration(m)}</Table.Cell>
			{/each}
		{/snippet}
	</DataTable>
</Card>
