<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Cashier shifts with the cash counted against what there should be. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, formatDateTime, formatRupiah, t } from '@rosela/i18n';
	import { Card, DataTable, Field, Input, Table } from '@rosela/ui';
	import { api } from '#lib/api.js';
	import FormError from '#lib/components/form-error.svelte';
	import { monthStart, today } from '#lib/format.js';
	import { session } from '#lib/session.svelte.js';

	const facility_id = session.facilityId!;
	let shifts = $state<Schemas['CashierShift'][]>([]);
	let from = $state(monthStart());
	let to = $state(today());
	let failure = $state<string | null>(null);

	$effect(() => {
		api
			.GET('/api/v1/facilities/{facility_id}/cashier-shifts', {
				params: { path: { facility_id }, query: { from, to } }
			})
			.then(({ data, error }) => {
				shifts = data?.items ?? [];
				failure = data ? null : errorText(error);
			});
	});
	const gap = (s: Schemas['CashierShift']) =>
		s.counted_cash == null ? 0 : Number(s.counted_cash) - Number(s.expected_cash);
</script>

<div class="flex flex-wrap gap-3">
	<Field label="Dari" id="from"><Input id="from" type="date" bind:value={from} /></Field>
	<Field label="Sampai" id="to"><Input id="to" type="date" bind:value={to} /></Field>
</div>
<FormError message={failure} />
<Card>
	<DataTable
		columns={['Kasir', 'Waktu', 'Uang masuk', 'Tunai seharusnya', 'Tunai dihitung', 'Selisih']}
		rows={shifts}
		empty="Belum ada shift di periode ini."
	>
		{#snippet row(s)}
			<Table.Cell class="px-3 py-2 font-semibold">{s.user_name}</Table.Cell>
			<Table.Cell class="px-3 py-2">
				{formatDateTime(s.opened_at)}
				<span class="block text-xs text-muted-foreground">
					{s.closed_at ? `sampai ${formatDateTime(s.closed_at)}` : 'masih terbuka'}
				</span>
			</Table.Cell>
			<Table.Cell class="px-3 py-2">
				{#each s.sums as x (x.source + x.method)}
					<span class="block text-xs tabular-nums">
						{t(`cash.source.${x.source}`)}, {t(`payment.method.${x.method}`)}: {formatRupiah(
							x.amount
						)}
					</span>
				{:else}
					-
				{/each}
			</Table.Cell>
			<Table.Cell class="px-3 py-2 tabular-nums">
				{formatRupiah(s.expected_cash)}
				<span class="block text-xs text-muted-foreground">
					uang awal {formatRupiah(s.opening_cash)}
				</span>
			</Table.Cell>
			<Table.Cell class="px-3 py-2 tabular-nums">
				{s.counted_cash == null ? '-' : formatRupiah(s.counted_cash)}
			</Table.Cell>
			<Table.Cell class="px-3 py-2 tabular-nums">
				<span class={{ 'text-destructive': gap(s) !== 0 }}>{formatRupiah(gap(s).toFixed(2))}</span>
				{#if s.note}<span class="block text-xs text-muted-foreground">{s.note}</span>{/if}
			</Table.Cell>
		{/snippet}
	</DataTable>
</Card>
