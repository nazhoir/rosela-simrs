<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- What each person earned in a period, and paying what is still owed. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, formatRupiah } from '@rosela/i18n';
	import { Button, Card, DataTable, Dialog, Field, Input, Table } from '@rosela/ui';
	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { api } from '#lib/api.js';
	import { downloadCsv, toCsv } from '#lib/browser.js';
	import FormActions from '#lib/components/form-actions.svelte';
	import FormError from '#lib/components/form-error.svelte';
	import PayFields from '#lib/components/pay-fields.svelte';
	import { newPay, payBody } from '#lib/components/pay-fields.js';
	import { formatDate } from '#lib/format.js';
	import { session } from '#lib/session.svelte.js';
	import { rupiahInput, rupiahValue } from '../cashier/money.js';

	let { from, to }: { from: string; to: string } = $props();

	type Row = Schemas['FeeEarned'];
	const facility_id = session.facilityId!;
	const canPay = session.can('finance.fee.manage');
	let rows = $state<Row[]>([]);
	let paying = $state<Row | null>(null);
	let pay = $state(newPay());
	let tax = $state('');
	let note = $state('');
	let failure = $state<string | null>(null);
	let busy = $state(false);

	const sum = (key: 'total' | 'unpaid') => rows.reduce((s, r) => s + Number(r[key]), 0).toFixed(2);

	$effect(() => {
		api
			.GET('/api/v1/facilities/{facility_id}/fees/earned', {
				params: { path: { facility_id }, query: { from, to } }
			})
			.then(({ data, error }) => {
				rows = data?.items ?? [];
				failure = data ? null : errorText(error);
			});
	});

	function start(r: Row) {
		pay = newPay();
		tax = '';
		note = '';
		failure = null;
		paying = r;
	}

	async function save(e: SubmitEvent) {
		e.preventDefault();
		busy = true;
		const { data, error } = await api.POST('/api/v1/facilities/{facility_id}/fee-payments', {
			params: { path: { facility_id } },
			body: {
				...payBody(pay),
				paid_on: pay.day,
				employee_id: paying!.employee_id!,
				period_from: from,
				period_to: to,
				expected_gross: paying!.unpaid,
				tax: rupiahInput(tax) || null,
				note: note || undefined
			}
		});
		busy = false;
		failure = data ? null : errorText(error);
		if (data) await goto(resolve('/(app)/fees/[paymentId]', { paymentId: data.payment.id }));
	}

	function exportCsv() {
		downloadCsv(
			'jasa-medis.csv',
			toCsv([
				['Nama', 'Dokter', 'Perawat', 'Anestesi', 'Rujukan', 'Jumlah', 'Belum dibayar'],
				...rows.map((r) => [
					r.employee_name ?? 'Belum ada nama',
					r.doctor,
					r.nurse,
					r.anaesthetist,
					r.referral,
					r.total,
					r.unpaid
				])
			])
		);
	}
</script>

{#if !paying}<FormError message={failure} />{/if}
<Card>
	<div class="mb-3 flex flex-wrap items-center justify-between gap-3">
		<p class="flex flex-wrap gap-x-6 text-sm">
			<span>Jumlah <strong class="tabular-nums">{formatRupiah(sum('total'))}</strong></span>
			<span>Belum dibayar <strong class="tabular-nums">{formatRupiah(sum('unpaid'))}</strong></span>
		</p>
		<Button size="sm" variant="outline" disabled={!rows.length} onclick={exportCsv}>
			Unduh CSV
		</Button>
	</div>
	<DataTable
		columns={['Nama', 'Dokter', 'Perawat', 'Anestesi', 'Rujukan', 'Jumlah', 'Belum dibayar', '']}
		{rows}
		empty="Belum ada jasa medis di periode ini. Isi bagi hasil di halaman Tarif lebih dulu."
	>
		{#snippet row(r)}
			<Table.Cell class="px-3 py-2 font-medium">
				{#if r.employee_name}
					{r.employee_name}
				{:else}
					<span class="text-muted-foreground">Belum ada nama, tetapkan di Rincian</span>
				{/if}
			</Table.Cell>
			{#each [r.doctor, r.nurse, r.anaesthetist, r.referral] as v, i (i)}
				<Table.Cell class="px-3 py-2 tabular-nums">{Number(v) ? formatRupiah(v) : '-'}</Table.Cell>
			{/each}
			<Table.Cell class="px-3 py-2 font-semibold tabular-nums">{formatRupiah(r.total)}</Table.Cell>
			<Table.Cell class="px-3 py-2 tabular-nums">{formatRupiah(r.unpaid)}</Table.Cell>
			<Table.Cell class="px-3 py-2 text-right">
				{#if canPay && r.employee_id && Number(r.unpaid) > 0}
					<Button size="sm" onclick={() => start(r)}>Bayar</Button>
				{/if}
			</Table.Cell>
		{/snippet}
	</DataTable>
</Card>

<Dialog
	open={!!paying}
	title="Bayar jasa medis {paying?.employee_name ?? ''}"
	description="Semua yang belum dibayar dari {formatDate(from)} sampai {formatDate(to)}."
	error={failure}
	onclose={() => {
		paying = null;
		failure = null;
	}}
>
	{#if paying}
		<form class="grid gap-4" onsubmit={save}>
			<div class="grid gap-4 sm:grid-cols-2">
				<Field label="Pajak yang dipotong (Rp, opsional)" id="fee-tax">
					<Input id="fee-tax" bind:value={tax} inputmode="decimal" />
				</Field>
				<PayFields bind:pay id="fee" />
			</div>
			<Field label="Catatan (opsional)" id="fee-note">
				<Input id="fee-note" bind:value={note} />
			</Field>
			<p class="text-sm">
				Jasa medis {formatRupiah(paying.unpaid)}, diterima
				<strong class="text-lg tabular-nums">
					{formatRupiah((Number(paying.unpaid) - rupiahValue(tax)).toFixed(2))}
				</strong>
			</p>
			<FormActions
				label="Catat pembayaran"
				loading={busy}
				oncancel={() => {
					paying = null;
					failure = null;
				}}
			/>
		</form>
	{/if}
</Dialog>
