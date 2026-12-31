<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Patients with money on deposit, and what happened to deposits lately. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, formatDateTime, formatRupiah, t } from '@rosela/i18n';
	import { Button, Card, DataTable, Field, Input, Table } from '@rosela/ui';
	import { api } from '#lib/api.js';
	import FormError from '#lib/components/form-error.svelte';
	import PatientSearch from '#lib/components/patient-search.svelte';
	import { monthStart, today } from '#lib/format.js';
	import { session } from '#lib/session.svelte.js';
	import DepositDialog from '../cashier/deposit-dialog.svelte';

	const facility_id = session.facilityId!;
	let balances = $state<Schemas['DepositBalance'][]>([]);
	let entries = $state<Schemas['Deposit'][]>([]);
	let from = $state(monthStart());
	let to = $state(today());
	let q = $state('');
	let results = $state<Schemas['PatientSummary'][]>([]);
	let failure = $state<string | null>(null);
	let dialog = $state<ReturnType<typeof DepositDialog>>();

	async function load() {
		const [b, d] = await Promise.all([
			api.GET('/api/v1/facilities/{facility_id}/deposit-balances', {
				params: { path: { facility_id } }
			}),
			api.GET('/api/v1/facilities/{facility_id}/deposits', {
				params: { path: { facility_id }, query: { from, to } }
			})
		]);
		balances = b.data?.items ?? [];
		entries = d.data?.items ?? [];
		failure = b.data && d.data ? null : errorText(b.error ?? d.error);
	}
	$effect(() => {
		void [from, to];
		void load();
	});
	const total = $derived(balances.reduce((s, b) => s + Number(b.balance), 0));
</script>

<FormError message={failure} />
{#if session.can('billing.deposit.manage') && session.can('patient.patient.read')}
	<Card title="Terima atau kembalikan uang muka">
		<PatientSearch
			bind:q
			bind:results
			onpick={(p) => dialog?.start(p.id)}
			onerror={(m) => (failure = m)}
		/>
	</Card>
{/if}
<Card title="Saldo uang muka" description="Jumlah {formatRupiah(total.toFixed(2))}">
	<DataTable
		columns={['No. RM', 'Pasien', 'Saldo', '']}
		rows={balances.map((b) => ({ ...b, id: b.patient_id }))}
		empty="Tidak ada pasien dengan uang muka."
	>
		{#snippet row(b)}
			<Table.Cell class="px-3 py-2">{b.mrn}</Table.Cell>
			<Table.Cell class="px-3 py-2 font-semibold">{b.patient_name}</Table.Cell>
			<Table.Cell class="px-3 py-2 tabular-nums">{formatRupiah(b.balance)}</Table.Cell>
			<Table.Cell class="px-3 py-2 text-right">
				<Button size="sm" variant="outline" onclick={() => dialog?.start(b.patient_id)}>
					Buka
				</Button>
			</Table.Cell>
		{/snippet}
	</DataTable>
</Card>
<Card title="Riwayat">
	<div class="mb-3 flex flex-wrap gap-3">
		<Field label="Dari" id="from"><Input id="from" type="date" bind:value={from} /></Field>
		<Field label="Sampai" id="to"><Input id="to" type="date" bind:value={to} /></Field>
	</div>
	<DataTable
		columns={['Nomor', 'Waktu', 'Pasien', 'Kejadian', 'Nilai']}
		rows={entries}
		empty="Tidak ada di periode ini."
	>
		{#snippet row(d)}
			<Table.Cell class="px-3 py-2">{d.number}</Table.Cell>
			<Table.Cell class="px-3 py-2">{formatDateTime(d.created_at)}</Table.Cell>
			<Table.Cell class="px-3 py-2">{d.patient_name} · {d.mrn}</Table.Cell>
			<Table.Cell class="px-3 py-2">
				{t(`deposit.kind.${d.kind}`)}
				<span class="block text-xs text-muted-foreground">
					{[d.method ? t(`payment.method.${d.method}`) : null, d.invoice_number, d.created_by_name]
						.filter(Boolean)
						.join(' · ')}
				</span>
			</Table.Cell>
			<Table.Cell class="px-3 py-2 tabular-nums">{formatRupiah(d.amount)}</Table.Cell>
		{/snippet}
	</DataTable>
</Card>

<DepositDialog bind:this={dialog} onsaved={load} />
