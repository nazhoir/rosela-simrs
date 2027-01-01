<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- One payroll: its payslips, changing them while it is a draft, paying,
     voiding, and printing the slips. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, formatRupiah, t } from '@rosela/i18n';
	import { Alert, Badge, Button, Card, DataTable, Dialog, Field, Input, Table } from '@rosela/ui';
	import { tick } from 'svelte';
	import { page } from '$app/state';
	import { api } from '#lib/api.js';
	import { downloadCsv, toCsv } from '#lib/browser.js';
	import FormActions from '#lib/components/form-actions.svelte';
	import FormError from '#lib/components/form-error.svelte';
	import PayFields from '#lib/components/pay-fields.svelte';
	import { newPay, payBody } from '#lib/components/pay-fields.js';
	import ReasonDialog from '#lib/components/reason-dialog.svelte';
	import { formatDate } from '#lib/format.js';
	import { session } from '#lib/session.svelte.js';
	import PayLines from '../pay-lines.svelte';
	import { formatMonth, payrollTones } from '../payroll.js';
	import Payslip from '../payslip.svelte';

	type Slip = Schemas['Payslip'];
	const path = $derived({ facility_id: session.facilityId!, payroll_id: page.params.payrollId! });
	let detail = $state<Schemas['PayrollDetail'] | null>(null);
	let search = $state('');
	let editing = $state<Slip | null>(null);
	let paying = $state(false);
	let voiding = $state(false);
	let pay = $state(newPay());
	let printed = $state<Slip[]>([]);
	let failure = $state<string | null>(null);
	let busy = $state(false);
	const r = $derived(detail?.payroll);
	const shown = $derived(
		(detail?.payslips ?? []).filter((s) =>
			`${s.full_name} ${s.employee_number}`.toLowerCase().includes(search.trim().toLowerCase())
		)
	);

	$effect(() => {
		api
			.GET('/api/v1/facilities/{facility_id}/hr/payrolls/{payroll_id}', { params: { path } })
			.then(({ data, error }) => {
				detail = data ?? null;
				failure = data ? null : errorText(error);
			});
	});

	async function saveSlip(id: string, lines: Schemas['PayLine'][], note: string) {
		const { data, error } = await api.PUT(
			'/api/v1/facilities/{facility_id}/hr/payrolls/{payroll_id}/payslips/{payslip_id}',
			{ params: { path: { ...path, payslip_id: id } }, body: { lines, note: note || null } }
		);
		if (!data) return errorText(error);
		detail = data;
		return null;
	}

	async function submit(e: SubmitEvent) {
		e.preventDefault();
		busy = true;
		const { data, error } = await api.POST(
			'/api/v1/facilities/{facility_id}/hr/payrolls/{payroll_id}/pay',
			{ params: { path }, body: { ...payBody(pay), paid_on: pay.day, expected_net: r!.net } }
		);
		busy = false;
		failure = data ? null : errorText(error);
		if (!data) return;
		detail = data;
		paying = false;
	}

	async function cancel(reason: string) {
		const { data, error } = await api.POST(
			'/api/v1/facilities/{facility_id}/hr/payrolls/{payroll_id}/void',
			{ params: { path }, body: { reason } }
		);
		if (!data) return errorText(error);
		detail = data;
		return null;
	}

	async function print(slips: Slip[]) {
		printed = slips;
		await tick();
		window.print();
		printed = [];
	}

	function exportCsv() {
		downloadCsv(
			`gaji-${r!.number}.csv`,
			toCsv([
				['Nomor pegawai', 'Nama', 'Jabatan', 'Pendapatan', 'Potongan', 'Diterima'],
				...detail!.payslips.map((s) => [
					s.employee_number,
					s.full_name,
					s.position ?? '',
					s.earnings,
					s.deductions,
					s.net
				])
			])
		);
	}
</script>

{#if !paying}<FormError message={failure} />{/if}
{#if detail && r}
	<div class="grid gap-4 print:hidden">
		<div class="flex flex-wrap items-start justify-between gap-3">
			<div class="grid gap-1">
				<h1 class="text-2xl font-extrabold">{r.title}, {formatMonth(r.month)}</h1>
				<p class="flex flex-wrap items-center gap-2 text-sm text-muted-foreground">
					{r.number}
					<Badge tone={payrollTones[r.status]}>{t(`hr.payroll.status.${r.status}`)}</Badge>
				</p>
			</div>
			<div class="flex flex-wrap gap-2">
				{#if r.status !== 'voided'}
					<Button variant="outline" onclick={() => (voiding = true)}>Batalkan</Button>
				{/if}
				<Button variant="outline" onclick={exportCsv}>Unduh CSV</Button>
				{#if r.status === 'draft'}
					<Button
						onclick={() => {
							pay = newPay();
							failure = null;
							paying = true;
						}}
					>
						Bayar
					</Button>
				{:else if r.status === 'paid'}
					<Button onclick={() => print(detail!.payslips)}>Cetak semua slip</Button>
				{/if}
			</div>
		</div>
		{#if r.void_reason}<Alert tone="danger">Dibatalkan: {r.void_reason}</Alert>{/if}
		{#if r.status === 'paid'}
			<p class="text-sm">
				Dibayar {formatDate(r.paid_on!)} oleh {r.paid_by_name}, {t(`payment.method.${r.method!}`)}
				{[r.account_name, r.reference].filter(Boolean).join(', ')}
			</p>
		{/if}
		<Card>
			<div class="mb-3 flex flex-wrap items-end justify-between gap-3">
				<Field label="Cari" id="slip-search">
					<Input id="slip-search" bind:value={search} placeholder="Nama atau nomor pegawai" />
				</Field>
				<p class="flex flex-wrap gap-x-6 text-sm">
					<span>Pegawai <strong>{r.employees}</strong></span>
					<span>Potongan <strong class="tabular-nums">{formatRupiah(r.deductions)}</strong></span>
					<span>Diterima <strong class="tabular-nums">{formatRupiah(r.net)}</strong></span>
				</p>
			</div>
			<DataTable
				columns={['Nama', 'Pendapatan', 'Potongan', 'Diterima', '']}
				rows={shown}
				empty="Tidak ada slip gaji."
			>
				{#snippet row(s)}
					<Table.Cell class="px-3 py-2">
						<span class="font-medium">{s.full_name}</span>
						<span class="block text-xs text-muted-foreground">
							{[s.employee_number, s.position].filter(Boolean).join(' · ')}
						</span>
					</Table.Cell>
					<Table.Cell class="px-3 py-2 tabular-nums">{formatRupiah(s.earnings)}</Table.Cell>
					<Table.Cell class="px-3 py-2 tabular-nums">{formatRupiah(s.deductions)}</Table.Cell>
					<Table.Cell class="px-3 py-2 font-semibold tabular-nums">
						{formatRupiah(s.net)}
					</Table.Cell>
					<Table.Cell class="px-3 py-2 text-right">
						{#if r.status === 'draft'}
							<Button size="sm" variant="outline" onclick={() => (editing = s)}>Ubah</Button>
						{:else}
							<Button size="sm" variant="outline" onclick={() => print([s])}>Cetak</Button>
						{/if}
					</Table.Cell>
				{/snippet}
			</DataTable>
		</Card>
	</div>
	<div class="hidden print:block">
		{#each printed as s (s.id)}
			<div class="break-after-page last:break-after-auto"><Payslip slip={s} /></div>
		{/each}
	</div>

	{#if editing}
		<PayLines
			title="Slip gaji {editing.full_name}"
			description="Hanya untuk daftar gaji ini. Hapus semua baris untuk mengeluarkan pegawai ini."
			lines={editing.lines}
			note={editing.note ?? ''}
			save={(lines, note) => saveSlip(editing!.id, lines, note)}
			onclose={() => (editing = null)}
		/>
	{/if}
	{#if voiding}
		<ReasonDialog
			title="Batalkan daftar gaji"
			description={r.status === 'paid'
				? 'Jurnalnya dibalik. Uang yang sudah ditransfer tidak kembali sendiri.'
				: 'Bulan ini bisa dibuatkan daftar gaji baru.'}
			label="Batalkan daftar gaji"
			act={cancel}
			onclose={() => (voiding = false)}
		/>
	{/if}
	<Dialog
		bind:open={paying}
		title="Bayar {r.title.toLowerCase()} {formatMonth(r.month)}"
		description="Mencatat pembayaran dan jurnalnya. Transfernya tetap dilakukan di bank."
		error={failure}
	>
		<form class="grid gap-4" onsubmit={submit}>
			<div class="grid gap-4 sm:grid-cols-2"><PayFields bind:pay id="payroll" /></div>
			<p class="text-sm">
				{r.employees} pegawai, jumlah
				<strong class="text-lg tabular-nums">{formatRupiah(r.net)}</strong>
			</p>
			<FormActions label="Catat pembayaran" loading={busy} oncancel={() => (paying = false)} />
		</form>
	</Dialog>
{/if}
