<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Fees paid out in a period. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, formatRupiah, t } from '@rosela/i18n';
	import { Badge, Card, DataTable, Table } from '@rosela/ui';
	import { resolve } from '$app/paths';
	import { api } from '#lib/api.js';
	import FormError from '#lib/components/form-error.svelte';
	import { formatDate } from '#lib/format.js';
	import { session } from '#lib/session.svelte.js';

	let { from, to }: { from: string; to: string } = $props();
	let rows = $state<Schemas['FeePayment'][]>([]);
	let failure = $state<string | null>(null);

	$effect(() => {
		api
			.GET('/api/v1/facilities/{facility_id}/fee-payments', {
				params: { path: { facility_id: session.facilityId! }, query: { from, to } }
			})
			.then(({ data, error }) => {
				rows = data?.items ?? [];
				failure = data ? null : errorText(error);
			});
	});
</script>

<FormError message={failure} />
<Card>
	<DataTable
		columns={['Bukti', 'Kepada', 'Untuk', 'Cara bayar', 'Jasa', 'Pajak', 'Diterima']}
		{rows}
		empty="Belum ada pembayaran di periode ini."
	>
		{#snippet row(r)}
			<Table.Cell class="px-3 py-2">
				<a
					class={['font-semibold text-primary hover:underline', r.voided_at && 'line-through']}
					href={resolve('/(app)/fees/[paymentId]', { paymentId: r.id })}
				>
					{r.number}
				</a>
				<span class="block text-xs text-muted-foreground">
					{formatDate(r.paid_on)} · {r.paid_by_name}
				</span>
			</Table.Cell>
			<Table.Cell class="px-3 py-2">
				{r.employee_name}
				{#if r.void_reason}<Badge tone="danger">Batal: {r.void_reason}</Badge>{/if}
			</Table.Cell>
			<Table.Cell class="px-3 py-2">
				{formatDate(r.period_from)} sampai {formatDate(r.period_to)}
			</Table.Cell>
			<Table.Cell class="px-3 py-2">
				{t(`payment.method.${r.method}`)}
				<span class="block text-xs text-muted-foreground">
					{[r.account_name, r.reference].filter(Boolean).join(' · ')}
				</span>
			</Table.Cell>
			<Table.Cell class="px-3 py-2 tabular-nums">{formatRupiah(r.gross)}</Table.Cell>
			<Table.Cell class="px-3 py-2 tabular-nums">
				{Number(r.tax) ? formatRupiah(r.tax) : '-'}
			</Table.Cell>
			<Table.Cell class="px-3 py-2 font-semibold tabular-nums">{formatRupiah(r.net)}</Table.Cell>
		{/snippet}
	</DataTable>
</Card>
