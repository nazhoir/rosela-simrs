<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Every scan as it came in, and the day it was counted for. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, formatDateTime, t } from '@rosela/i18n';
	import { Card, Checkbox, DataTable, Field, Input, Table } from '@rosela/ui';
	import { api } from '#lib/api.js';
	import FormError from '#lib/components/form-error.svelte';
	import { formatDate, today } from '#lib/format.js';
	import { session } from '#lib/session.svelte.js';

	const facility_id = session.facilityId!;
	let from = $state(today());
	let to = $state(today());
	let open = $state(false);
	let rows = $state<Schemas['ClockPunch'][]>([]);
	let failure = $state<string | null>(null);

	$effect(() => {
		api
			.GET('/api/v1/facilities/{facility_id}/hr/clock/punches', {
				params: { path: { facility_id }, query: { from, to, open } }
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
		<Field label="Dari" id="from"><Input id="from" type="date" required bind:value={from} /></Field>
		<Field label="Sampai" id="to"><Input id="to" type="date" required bind:value={to} /></Field>
		<label class="flex items-center gap-2 pb-2 text-sm">
			<Checkbox bind:checked={open} /> Hanya yang belum terhitung
		</label>
	</div>
	<p class="mb-3 text-sm text-muted-foreground">
		Scan pertama jadi jam masuk dan scan terakhir jadi jam pulang. Scan yang jauh dari jadwal dinas
		tidak dihitung. Jam yang keliru diperbaiki di SDM, bagian Presensi.
		{#if rows.length === 1000}Hanya 1.000 scan terakhir yang ditampilkan.{/if}
	</p>
	<DataTable
		columns={['Waktu', 'Pegawai', 'Dari', 'Dihitung untuk']}
		{rows}
		empty="Belum ada scan pada periode ini."
	>
		{#snippet row(s)}
			<Table.Cell class="px-3 py-2">{formatDateTime(s.punched_at)}</Table.Cell>
			<Table.Cell class="px-3 py-2">
				{s.employee_name ?? `Nomor ${s.pin}, belum dikenal`}
			</Table.Cell>
			<Table.Cell class="px-3 py-2">{s.place} ({t(`hr.source.${s.source}`)})</Table.Cell>
			<Table.Cell class="px-3 py-2">{s.day ? formatDate(s.day) : 'Belum terhitung'}</Table.Cell>
		{/snippet}
	</DataTable>
</Card>
