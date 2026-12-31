<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Vehicles that left in a period, and what they paid. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, formatDateTime, formatRupiah, t } from '@rosela/i18n';
	import { Card, DataTable, Field, Input, Table } from '@rosela/ui';
	import { api } from '#lib/api.js';
	import FormError from '#lib/components/form-error.svelte';
	import { today } from '#lib/format.js';
	import { session } from '#lib/session.svelte.js';

	const facility_id = session.facilityId!;
	let from = $state(today());
	let to = $state(today());
	let rows = $state<Schemas['ParkingStay'][]>([]);
	let failure = $state<string | null>(null);
	const total = $derived(rows.reduce((s, r) => s + Number(r.amount), 0));

	$effect(() => {
		api
			.GET('/api/v1/facilities/{facility_id}/parking/stays', {
				params: { path: { facility_id }, query: { from, to } }
			})
			.then(({ data, error }) => {
				rows = data?.items ?? [];
				failure = data ? null : errorText(error);
			});
	});
</script>

<FormError message={failure} />
<Card>
	<div class="mb-3 flex flex-wrap items-end gap-3">
		<Field label="Keluar dari" id="from"><Input id="from" type="date" bind:value={from} /></Field>
		<Field label="Sampai" id="to"><Input id="to" type="date" bind:value={to} /></Field>
		<p class="pb-2 text-sm">
			{rows.length} kendaraan, <strong>{formatRupiah(String(total))}</strong>. Setorannya dicatat di
			Kas harian.
		</p>
	</div>
	<DataTable
		columns={['Kendaraan', 'Tarif', 'Masuk', 'Keluar', 'Lama', 'Biaya', 'Petugas']}
		{rows}
		empty="Belum ada kendaraan keluar pada periode ini."
	>
		{#snippet row(s)}
			<Table.Cell class="px-3 py-2">
				<p class="font-medium">{s.plate}</p>
				<p class="text-xs text-muted-foreground">{s.number}</p>
			</Table.Cell>
			<Table.Cell class="px-3 py-2">{s.rate}</Table.Cell>
			<Table.Cell class="px-3 py-2">{formatDateTime(s.entered_at)}</Table.Cell>
			<Table.Cell class="px-3 py-2">{s.left_at ? formatDateTime(s.left_at) : '-'}</Table.Cell>
			<Table.Cell class="px-3 py-2">{s.units} {t(`office.unit.${s.unit}`)}</Table.Cell>
			<Table.Cell class="px-3 py-2 tabular-nums">{formatRupiah(s.amount)}</Table.Cell>
			<Table.Cell class="px-3 py-2">{s.left_by_name ?? '-'}</Table.Cell>
		{/snippet}
	</DataTable>
</Card>
