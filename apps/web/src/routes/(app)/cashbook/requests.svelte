<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Requests for a budget: asked for by a unit, decided on, paid out. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, formatRupiah, t } from '@rosela/i18n';
	import { Badge, Button, Card, DataTable, Field, Select, Table } from '@rosela/ui';
	import { api } from '#lib/api.js';
	import FormError from '#lib/components/form-error.svelte';
	import { dayOf, formatDate } from '#lib/format.js';
	import { session } from '#lib/session.svelte.js';
	import NewRequest from './new-request.svelte';
	import RequestDialog from './request-dialog.svelte';

	const statuses = ['submitted', 'approved', 'paid', 'rejected', 'cancelled'] as const;
	let status = $state<Schemas['CostRequestStatus'] | ''>('');
	let rows = $state<Schemas['CostRequest'][]>([]);
	let failure = $state<string | null>(null);
	let detail = $state<ReturnType<typeof RequestDialog>>();
	let adding = $state<ReturnType<typeof NewRequest>>();

	async function load() {
		const { data, error } = await api.GET('/api/v1/facilities/{facility_id}/cost-requests', {
			params: {
				path: { facility_id: session.facilityId! },
				query: { status: status || undefined }
			}
		});
		rows = data?.items ?? [];
		failure = data ? null : errorText(error);
	}
	$effect(() => {
		void status;
		void load();
	});
</script>

<div class="flex flex-wrap items-end gap-3">
	<Field label="Status" id="status">
		<Select id="status" bind:value={status}>
			<option value="">Semua</option>
			{#each statuses as s (s)}<option value={s}>{t(`cost_request.status.${s}`)}</option>{/each}
		</Select>
	</Field>
	{#if session.can('finance.cost_request.create')}
		<Button onclick={() => adding?.start()}>Ajukan biaya</Button>
	{/if}
</div>
<FormError message={failure} />
<Card>
	<DataTable
		columns={['Nomor', 'Keperluan', 'Urgensi', 'Diajukan', 'Disetujui', 'Status']}
		{rows}
		empty="Belum ada pengajuan biaya."
	>
		{#snippet row(r)}
			<Table.Cell class="px-3 py-2">
				<Button variant="link" class="h-auto p-0 font-semibold" onclick={() => detail?.start(r.id)}>
					{r.number}
				</Button>
				<span class="block text-xs text-muted-foreground">{formatDate(dayOf(r.created_at))}</span>
			</Table.Cell>
			<Table.Cell class="px-3 py-2">
				{r.purpose}
				<span class="block text-xs text-muted-foreground">
					{[r.unit_name, r.created_by_name].filter(Boolean).join(' · ')}
				</span>
			</Table.Cell>
			<Table.Cell class="px-3 py-2">{t(`cost_request.urgency.${r.urgency}`)}</Table.Cell>
			<Table.Cell class="px-3 py-2 tabular-nums">{formatRupiah(r.amount)}</Table.Cell>
			<Table.Cell class="px-3 py-2 tabular-nums">
				{r.approved_amount ? formatRupiah(r.approved_amount) : '-'}
			</Table.Cell>
			<Table.Cell class="px-3 py-2">
				<Badge
					tone={r.status === 'paid' || r.status === 'approved'
						? 'success'
						: r.status === 'rejected'
							? 'danger'
							: 'neutral'}
				>
					{t(`cost_request.status.${r.status}`)}
				</Badge>
			</Table.Cell>
		{/snippet}
	</DataTable>
</Card>

<RequestDialog bind:this={detail} onsaved={load} />
<NewRequest bind:this={adding} onsaved={load} />
