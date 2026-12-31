<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Payments to suppliers and creditors in a period. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, formatRupiah, t } from '@rosela/i18n';
	import { Card, DataTable, Field, Input, Table } from '@rosela/ui';
	import { api } from '#lib/api.js';
	import FormError from '#lib/components/form-error.svelte';
	import { formatDate, monthStart, today } from '#lib/format.js';
	import { session } from '#lib/session.svelte.js';

	let from = $state(monthStart());
	let to = $state(today());
	let rows = $state<Schemas['PayablePayment'][]>([]);
	let failure = $state<string | null>(null);
	const total = $derived(rows.reduce((s, r) => s + Number(r.amount), 0));

	$effect(() => {
		api
			.GET('/api/v1/facilities/{facility_id}/payable-payments', {
				params: { path: { facility_id: session.facilityId! }, query: { from, to } }
			})
			.then(({ data, error }) => {
				rows = data?.items ?? [];
				failure = data ? null : errorText(error);
			});
	});
</script>

<div class="flex flex-wrap items-end gap-3">
	<Field label="Dari" id="from"><Input id="from" type="date" bind:value={from} /></Field>
	<Field label="Sampai" id="to"><Input id="to" type="date" bind:value={to} /></Field>
</div>
<FormError message={failure} />
<Card>
	<p class="mb-3 text-sm">
		Dibayar <strong class="tabular-nums">{formatRupiah(total.toFixed(2))}</strong>
	</p>
	<DataTable
		columns={['Bukti', 'Kepada', 'Untuk', 'Cara bayar', 'Dibayar', 'Potongan']}
		{rows}
		empty="Belum ada pembayaran di periode ini."
	>
		{#snippet row(r)}
			<Table.Cell class="px-3 py-2">
				<span class="font-semibold">{r.number}</span>
				<span class="block text-xs text-muted-foreground">
					{formatDate(r.paid_on)} · {r.paid_by_name}
				</span>
			</Table.Cell>
			<Table.Cell class="px-3 py-2">{r.owed_to}</Table.Cell>
			<Table.Cell class="px-3 py-2">
				{r.payable_number}{r.invoice_no ? `, faktur ${r.invoice_no}` : ''}
			</Table.Cell>
			<Table.Cell class="px-3 py-2">
				{t(`payment.method.${r.method}`)}
				<span class="block text-xs text-muted-foreground">
					{[r.account_name, r.reference].filter(Boolean).join(' · ')}
				</span>
			</Table.Cell>
			<Table.Cell class="px-3 py-2 tabular-nums">{formatRupiah(r.amount)}</Table.Cell>
			<Table.Cell class="px-3 py-2 tabular-nums">
				{Number(r.deduction) ? formatRupiah(r.deduction) : '-'}
			</Table.Cell>
		{/snippet}
	</DataTable>
</Card>
