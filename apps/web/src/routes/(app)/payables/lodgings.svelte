<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Invoices that suppliers handed in. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, formatRupiah, t } from '@rosela/i18n';
	import { Badge, Card, DataTable, Table } from '@rosela/ui';
	import { resolve } from '$app/paths';
	import { api } from '#lib/api.js';
	import FormError from '#lib/components/form-error.svelte';
	import { formatDate } from '#lib/format.js';
	import { session } from '#lib/session.svelte.js';

	let rows = $state<Schemas['InvoiceLodging'][]>([]);
	let failure = $state<string | null>(null);

	$effect(() => {
		api
			.GET('/api/v1/facilities/{facility_id}/invoice-lodgings', {
				params: { path: { facility_id: session.facilityId! } }
			})
			.then(({ data, error }) => {
				rows = data?.items ?? [];
				failure = data ? null : errorText(error);
			});
	});
</script>

<FormError message={failure} />
<Card
	description="Pilih beberapa utang pemasok yang sama di daftar utang untuk menerima fakturnya."
>
	<DataTable
		columns={['Nomor', 'Pemasok', 'Tanggal', 'Diantar oleh', 'Nilai', 'Status']}
		{rows}
		empty="Belum ada faktur yang dititipkan."
	>
		{#snippet row(l)}
			<Table.Cell class="px-3 py-2">
				<a
					class="font-semibold text-primary underline"
					href={resolve('/(app)/payables/lodgings/[lodgingId]', { lodgingId: l.id })}
				>
					{l.number}
				</a>
			</Table.Cell>
			<Table.Cell class="px-3 py-2">
				{l.supplier_name}
				<span class="block text-xs text-muted-foreground">{l.items} faktur</span>
			</Table.Cell>
			<Table.Cell class="px-3 py-2">{formatDate(l.lodged_on)}</Table.Cell>
			<Table.Cell class="px-3 py-2">{l.handed_by}</Table.Cell>
			<Table.Cell class="px-3 py-2 tabular-nums">{formatRupiah(l.amount)}</Table.Cell>
			<Table.Cell class="px-3 py-2">
				<Badge
					tone={l.status === 'validated'
						? 'success'
						: l.status === 'rejected'
							? 'danger'
							: 'neutral'}
				>
					{t(`lodging.status.${l.status}`)}
				</Badge>
			</Table.Cell>
		{/snippet}
	</DataTable>
</Card>
