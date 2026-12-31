<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Claims of medicines at Apotek Online, and who comes back for the next
     round of a repeatable prescription. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, formatRupiah, t } from '@rosela/i18n';
	import { Badge, Button, Card, DataTable, Field, Input, Table } from '@rosela/ui';
	import { onMount } from 'svelte';
	import { api } from '#lib/api.js';
	import FormError from '#lib/components/form-error.svelte';
	import ViewSwitch from '#lib/components/view-switch.svelte';
	import { formatDate, today } from '#lib/format.js';
	import { session } from '#lib/session.svelte.js';

	const facility_id = session.facilityId!;
	let entries = $state<Schemas['DrugClaimEntry'][]>([]);
	let from = $state(today().slice(0, 8) + '01');
	let to = $state(today());
	let view = $state<'all' | 'repeat' | 'unsent'>('all');
	let failure = $state<string | null>(null);
	const views = [
		['all', 'Semua'],
		['repeat', 'Menunggu iterasi'],
		['unsent', 'Belum lengkap']
	] as const;
	const shown = $derived(
		entries
			.filter((e) =>
				view === 'repeat' ? e.repeatable && !e.repeated : view === 'unsent' ? e.unsent > 0 : true
			)
			.toSorted((a, b) =>
				view === 'repeat' ? (a.runs_out_on ?? '').localeCompare(b.runs_out_on ?? '') : 0
			)
	);
	const total = $derived(shown.reduce((sum, e) => sum + Number(e.amount), 0));

	async function load() {
		const { data, error } = await api.GET('/api/v1/facilities/{facility_id}/bpjs/drug-claims', {
			params: { path: { facility_id }, query: { from, to } }
		});
		entries = data?.items ?? [];
		failure = error ? errorText(error) : null;
	}
	onMount(load);
</script>

<div>
	<h1 class="text-2xl font-extrabold">{t('nav.drug_claims')}</h1>
	<p class="text-sm text-muted-foreground">
		Obat kronis, rujuk balik dan kemoterapi yang diklaim di Apotek Online. Klaimnya dibuat dari
		halaman Farmasi setelah obat diserahkan.
	</p>
</div>

<form
	class="flex flex-wrap items-end gap-3"
	onsubmit={(e) => {
		e.preventDefault();
		void load();
	}}
>
	<Field label="Diserahkan dari" id="from">
		<Input id="from" type="date" bind:value={from} />
	</Field>
	<Field label="Sampai" id="to"><Input id="to" type="date" bind:value={to} /></Field>
	<Button type="submit" variant="outline">Tampilkan</Button>
	<ViewSwitch bind:value={view} {views} label="Yang ditampilkan" />
</form>
<FormError message={failure} />

<Card contentClass="grid gap-3">
	<DataTable
		columns={['Pasien', 'No. klaim', 'Jenis', 'Diserahkan', 'Habis', 'Obat', 'Nilai']}
		rows={shown}
		empty="Belum ada klaim di rentang ini."
	>
		{#snippet row(e)}
			<Table.Cell class="px-3 py-2">
				{e.patient_name}
				<span class="block text-xs text-muted-foreground">
					{e.mrn}{e.phone ? ` · ${e.phone}` : ''}
				</span>
			</Table.Cell>
			<Table.Cell class="px-3 py-2 font-mono text-xs">
				{e.claim_number}<br />{e.sep_number}
			</Table.Cell>
			<Table.Cell class="px-3 py-2">
				{t(`bpjs.drug_claim_kind.${e.kind}`)}
				{#if e.repeatable}<Badge>Iterasi</Badge>{/if}
			</Table.Cell>
			<Table.Cell class="px-3 py-2">{formatDate(e.handed_on)}</Table.Cell>
			<Table.Cell class="px-3 py-2">{e.runs_out_on ? formatDate(e.runs_out_on) : '-'}</Table.Cell>
			<Table.Cell class="px-3 py-2">
				{e.items}
				{#if e.unsent}<Badge tone="danger">{e.unsent} belum masuk</Badge>{/if}
			</Table.Cell>
			<Table.Cell class="px-3 py-2 text-right tabular-nums">{formatRupiah(e.amount)}</Table.Cell>
		{/snippet}
	</DataTable>
	<p class="text-right text-sm">
		Jumlah menurut harga di sini <strong>{formatRupiah(total.toFixed(2))}</strong>
	</p>
</Card>
