<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Bills to guarantors and BPJS. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, formatRupiah, t } from '@rosela/i18n';
	import { Badge, Card, DataTable, Table } from '@rosela/ui';
	import { resolve } from '$app/paths';
	import { api } from '#lib/api.js';
	import FormError from '#lib/components/form-error.svelte';
	import { formatDate } from '#lib/format.js';
	import { session } from '#lib/session.svelte.js';

	let bills = $state<Schemas['Collection'][]>([]);
	let failure = $state<string | null>(null);

	$effect(() => {
		api
			.GET('/api/v1/facilities/{facility_id}/collections', {
				params: { path: { facility_id: session.facilityId! } }
			})
			.then(({ data, error }) => {
				bills = data?.items ?? [];
				failure = data ? null : errorText(error);
			});
	});
</script>

<FormError message={failure} />
<Card
	description="Pilih beberapa piutang penjamin yang sama di daftar piutang untuk membuat tagihan baru."
>
	<DataTable
		columns={['Nomor', 'Kepada', 'Tanggal', 'Jatuh tempo', 'Nilai', 'Terbayar', 'Status']}
		rows={bills}
		empty="Belum ada tagihan ke penjamin."
	>
		{#snippet row(b)}
			<Table.Cell class="px-3 py-2">
				<a
					class="font-semibold text-primary underline"
					href={resolve('/(app)/receivables/collections/[collectionId]', { collectionId: b.id })}
				>
					{b.number}
				</a>
			</Table.Cell>
			<Table.Cell class="px-3 py-2">
				{b.debtor_name}
				<span class="block text-xs text-muted-foreground">{b.items} piutang</span>
			</Table.Cell>
			<Table.Cell class="px-3 py-2">{formatDate(b.issued_on)}</Table.Cell>
			<Table.Cell class="px-3 py-2">{formatDate(b.due_on)}</Table.Cell>
			<Table.Cell class="px-3 py-2 tabular-nums">{formatRupiah(b.amount)}</Table.Cell>
			<Table.Cell class="px-3 py-2 tabular-nums">{formatRupiah(b.settled)}</Table.Cell>
			<Table.Cell class="px-3 py-2">
				<Badge tone={b.status === 'approved' ? 'success' : 'neutral'}>
					{t(`collection.status.${b.status}`)}
				</Badge>
			</Table.Cell>
		{/snippet}
	</DataTable>
</Card>
