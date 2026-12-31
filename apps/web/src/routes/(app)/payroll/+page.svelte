<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Payrolls by month, and making a new one from what everyone gets every
     month. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, formatRupiah, t } from '@rosela/i18n';
	import { Badge, Button, Card, DataTable, Dialog, Field, Input, Table } from '@rosela/ui';
	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { api } from '#lib/api.js';
	import FormActions from '#lib/components/form-actions.svelte';
	import FormError from '#lib/components/form-error.svelte';
	import { today } from '#lib/format.js';
	import { session } from '#lib/session.svelte.js';
	import { formatMonth, payrollTones } from './payroll.js';

	const facility_id = session.facilityId!;
	let rows = $state<Schemas['Payroll'][]>([]);
	let making = $state(false);
	let month = $state(today().slice(0, 7));
	let title = $state('Gaji bulanan');
	let failure = $state<string | null>(null);
	let busy = $state(false);

	$effect(() => {
		api
			.GET('/api/v1/facilities/{facility_id}/hr/payrolls', { params: { path: { facility_id } } })
			.then(({ data, error }) => {
				rows = data?.items ?? [];
				failure = data ? null : errorText(error);
			});
	});

	async function make(e: SubmitEvent) {
		e.preventDefault();
		busy = true;
		const { data, error } = await api.POST('/api/v1/facilities/{facility_id}/hr/payrolls', {
			params: { path: { facility_id } },
			body: { month: `${month}-01`, title }
		});
		busy = false;
		failure = data ? null : errorText(error);
		if (data) await goto(resolve('/(app)/payroll/[payrollId]', { payrollId: data.payroll.id }));
	}
</script>

<div class="flex flex-wrap items-start justify-between gap-3">
	<div>
		<h1 class="text-2xl font-extrabold">{t('nav.payroll')}</h1>
		<p class="text-sm text-muted-foreground">
			Dibuat dari komponen gaji di berkas tiap pegawai. Pajak dan iuran diisi sendiri sebagai
			potongan.
		</p>
	</div>
	<Button
		onclick={() => {
			failure = null;
			making = true;
		}}
	>
		Buat daftar gaji
	</Button>
</div>
{#if !making}<FormError message={failure} />{/if}
<Card>
	<DataTable
		columns={['Bulan', 'Nama', 'Pegawai', 'Pendapatan', 'Potongan', 'Diterima', 'Status']}
		{rows}
		empty="Belum ada daftar gaji."
	>
		{#snippet row(r)}
			<Table.Cell class="px-3 py-2">
				<a
					class="font-semibold text-primary hover:underline"
					href={resolve('/(app)/payroll/[payrollId]', { payrollId: r.id })}
				>
					{formatMonth(r.month)}
				</a>
				<span class="block text-xs text-muted-foreground">{r.number}</span>
			</Table.Cell>
			<Table.Cell class="px-3 py-2">{r.title}</Table.Cell>
			<Table.Cell class="px-3 py-2 tabular-nums">{r.employees}</Table.Cell>
			<Table.Cell class="px-3 py-2 tabular-nums">{formatRupiah(r.earnings)}</Table.Cell>
			<Table.Cell class="px-3 py-2 tabular-nums">{formatRupiah(r.deductions)}</Table.Cell>
			<Table.Cell class="px-3 py-2 font-semibold tabular-nums">{formatRupiah(r.net)}</Table.Cell>
			<Table.Cell class="px-3 py-2">
				<Badge tone={payrollTones[r.status]}>{t(`hr.payroll.status.${r.status}`)}</Badge>
			</Table.Cell>
		{/snippet}
	</DataTable>
</Card>

<Dialog
	bind:open={making}
	title="Buat daftar gaji"
	description="Semua pegawai aktif yang punya komponen gaji ikut masuk sebagai draf."
	error={failure}
	size="sm"
>
	<form class="grid gap-4" onsubmit={make}>
		<Field label="Bulan" id="payroll-month">
			<Input id="payroll-month" type="month" bind:value={month} required />
		</Field>
		<Field label="Nama" id="payroll-title" hint="Misalnya Gaji bulanan atau THR.">
			<Input id="payroll-title" maxlength={100} bind:value={title} required />
		</Field>
		<FormActions label="Buat draf" loading={busy} oncancel={() => (making = false)} />
	</form>
</Dialog>
