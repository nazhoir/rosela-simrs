<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- The antibiogram: how many isolates of each organism are susceptible to
     each antibiotic. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText } from '@rosela/i18n';
	import { Button, Card, DataTable, Field, Input, Table } from '@rosela/ui';
	import { api } from '#lib/api.js';
	import { downloadCsv, toCsv } from '#lib/browser.js';
	import FormError from '#lib/components/form-error.svelte';
	import { formatDate, today } from '#lib/format.js';
	import { session } from '#lib/session.svelte.js';

	const facility_id = session.facilityId!;
	let from = $state(`${today().slice(0, 4)}-01-01`);
	let to = $state(today());
	let specimen = $state('');
	let result = $state<Schemas['Antibiogram'] | null>(null);
	let failure = $state<string | null>(null);

	$effect(() => {
		api
			.GET('/api/v1/facilities/{facility_id}/lab/antibiogram', {
				params: { path: { facility_id }, query: { from, to, specimen: specimen || undefined } }
			})
			.then(({ data, error }) => {
				if (data) result = data;
				failure = data ? null : errorText(error);
			});
	});

	const percent = (a: Schemas['AntibiogramEntry']) => Math.round((a.susceptible / a.tested) * 100);

	function exportCsv() {
		downloadCsv(
			`antibiogram-${from}-${to}.csv`,
			toCsv([
				['Organisme', 'Isolat', 'Antibiotik', 'Diuji', 'Sensitif', 'Sensitif (%)'],
				...(result?.organisms ?? []).flatMap((o) =>
					o.antibiotics.map((a) => [
						o.organism,
						o.isolates,
						a.antibiotic,
						a.tested,
						a.susceptible,
						percent(a)
					])
				)
			])
		);
	}
</script>

<div class="flex flex-wrap items-end gap-3 print:hidden">
	<Field label="Dari" id="ab-from"><Input id="ab-from" type="date" bind:value={from} /></Field>
	<Field label="Sampai" id="ab-to"><Input id="ab-to" type="date" bind:value={to} /></Field>
	<Field label="Spesimen (opsional)" id="ab-specimen">
		<Input
			id="ab-specimen"
			value={specimen}
			onchange={(e) => (specimen = e.currentTarget.value.trim())}
			placeholder="Darah"
		/>
	</Field>
	<Button variant="outline" disabled={!result?.organisms.length} onclick={exportCsv}>
		Unduh CSV
	</Button>
	<Button variant="outline" onclick={() => window.print()}>Cetak</Button>
</div>
<FormError message={failure} />

{#if result}
	<p class="text-sm text-muted-foreground">
		{formatDate(result.from)} sampai {formatDate(result.to)}. Dihitung dari isolat pertama tiap
		pasien. Persentase dari kurang dari {result.minimum_isolates} isolat belum bisa dipakai sebagai pedoman
		terapi.
	</p>
	{#each result.organisms as o (o.organism)}
		<Card title="{o.organism} ({o.isolates} isolat)">
			<DataTable
				columns={['Antibiotik', 'Diuji', 'Sensitif', 'Sensitif (%)']}
				rows={o.antibiotics}
				empty="Tidak ada uji kepekaan."
			>
				{#snippet row(a)}
					<Table.Cell class="px-3 py-1.5">{a.antibiotic}</Table.Cell>
					<Table.Cell class="px-3 py-1.5 tabular-nums">{a.tested}</Table.Cell>
					<Table.Cell class="px-3 py-1.5 tabular-nums">{a.susceptible}</Table.Cell>
					<Table.Cell
						class="px-3 py-1.5 tabular-nums {a.tested < result!.minimum_isolates
							? 'text-muted-foreground'
							: 'font-semibold'}"
					>
						{percent(a)}%{a.tested < result!.minimum_isolates ? ' (isolat sedikit)' : ''}
					</Table.Cell>
				{/snippet}
			</DataTable>
		</Card>
	{:else}
		<Card><p class="text-sm text-muted-foreground">Belum ada isolat pada periode ini.</p></Card>
	{/each}
{/if}
