<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Which parts of the electronic record each visit has. Only whether they are
     there; what they say stays in the record. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, formatDateTime, t } from '@rosela/i18n';
	import { Button, Card, Checkbox, DataTable, Field, Input, Select, Table } from '@rosela/ui';
	import { onMount } from 'svelte';
	import { api } from '#lib/api.js';
	import { downloadCsv, toCsv } from '#lib/browser.js';
	import FormError from '#lib/components/form-error.svelte';
	import { today } from '#lib/format.js';
	import { allUnits } from '#lib/reference.js';
	import { session } from '#lib/session.svelte.js';

	type Row = Schemas['RecordCompleteness'];
	const facility_id = session.facilityId!;
	const parts = [
		['triage', 'Triase'],
		['note', 'CPPT'],
		['nursing', 'Asesmen keperawatan'],
		['medical', 'Asesmen medis'],
		['diagnosis', 'Diagnosis'],
		['procedure', 'Prosedur'],
		['discharge_summary', 'Resume pulang']
	] as const;
	let from = $state(today());
	let to = $state(today());
	let unit_id = $state('');
	let payer = $state<Schemas['Payer'] | ''>('');
	let incomplete = $state(false);
	let units = $state<Schemas['Unit'][]>([]);
	let rows = $state<Row[]>([]);
	let failure = $state<string | null>(null);

	$effect(() => {
		api
			.GET('/api/v1/facilities/{facility_id}/paper-records/completeness', {
				params: {
					path: { facility_id },
					query: {
						from,
						to,
						unit_id: unit_id || undefined,
						payer: payer || undefined,
						incomplete
					}
				}
			})
			.then(({ data, error }) => {
				rows = data?.items ?? [];
				failure = data ? null : errorText(error);
			});
	});
	onMount(() => {
		allUnits(facility_id).then((all) => (units = all));
	});

	const word = (v: boolean | null | undefined) => (v == null ? '-' : v ? 'Ada' : 'Belum');

	function save() {
		const head = ['No. RM', 'Pasien', 'Unit', 'Dokter', 'Daftar', ...parts.map((p) => p[1])];
		const body = rows.map((r) => [
			r.mrn,
			r.full_name,
			r.unit,
			r.doctor ?? '',
			formatDateTime(r.registered_at),
			...parts.map(([key]) => word(r[key]))
		]);
		downloadCsv(`kelengkapan-rm-${from}-${to}.csv`, toCsv([head, ...body]));
	}
</script>

<FormError message={failure} />
<Card>
	<div class="mb-3 flex flex-wrap items-end gap-3">
		<Field label="Kunjungan dari" id="from">
			<Input id="from" type="date" required bind:value={from} />
		</Field>
		<Field label="Sampai" id="to"><Input id="to" type="date" required bind:value={to} /></Field>
		<Field label="Unit" id="unit">
			<Select id="unit" bind:value={unit_id}>
				<option value="">Semua unit</option>
				{#each units as u (u.id)}<option value={u.id}>{u.name}</option>{/each}
			</Select>
		</Field>
		<Field label="Penjamin" id="payer">
			<Select id="payer" bind:value={payer}>
				<option value="">Semua</option>
				<option value="self_pay">{t('payer.self_pay')}</option>
				<option value="bpjs">{t('payer.bpjs')}</option>
			</Select>
		</Field>
		<label class="flex items-center gap-2 pb-2 text-sm">
			<Checkbox bind:checked={incomplete} /> Hanya yang belum lengkap
		</label>
		<Button variant="outline" disabled={!rows.length} onclick={save}>Unduh CSV</Button>
	</div>
	<p class="mb-3 text-sm text-muted-foreground">
		Lengkap berarti ada CPPT, asesmen keperawatan dan diagnosis, ditambah triase untuk IGD dan resume
		pulang untuk rawat inap. Asesmen medis dan prosedur ditampilkan tanpa ikut dinilai.
		{#if rows.length === 1000}Hanya 1.000 kunjungan pertama yang ditampilkan.{/if}
	</p>
	<DataTable
		columns={['Pasien', 'Unit', ...parts.map((p) => p[1])]}
		{rows}
		empty="Tidak ada kunjungan yang cocok."
	>
		{#snippet row(r)}
			<Table.Cell class="px-3 py-2">
				<p class="font-medium">{r.full_name}</p>
				<p class="text-xs text-muted-foreground">{r.mrn}, {formatDateTime(r.registered_at)}</p>
			</Table.Cell>
			<Table.Cell class="px-3 py-2">
				{r.unit}
				{#if r.doctor}<p class="text-xs text-muted-foreground">{r.doctor}</p>{/if}
			</Table.Cell>
			{#each parts as [key] (key)}
				<Table.Cell class="px-3 py-2 {r[key] === false ? 'font-medium text-destructive' : ''}">
					{word(r[key])}
				</Table.Cell>
			{/each}
		{/snippet}
	</DataTable>
</Card>
