<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- One debt with its payments; an open one can be made to match its
     invoice or be cancelled. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, formatRupiah, t } from '@rosela/i18n';
	import { Button, Dialog, Field, Input } from '@rosela/ui';
	import { api } from '#lib/api.js';
	import Facts from '#lib/components/facts.svelte';
	import FormActions from '#lib/components/form-actions.svelte';
	import { formatDate } from '#lib/format.js';
	import { session } from '#lib/session.svelte.js';
	import { rupiahInput } from '../cashier/money.js';

	let { onsaved }: { onsaved: () => void } = $props();

	const facility_id = session.facilityId!;
	let detail = $state<Schemas['PayableDetail'] | null>(null);
	let open = $state(false);
	let mode = $state<'view' | 'change' | 'void'>('view');
	let form = $state({ invoice_no: '', amount: '', due_on: '', reason: '' });
	let failure = $state<string | null>(null);
	let busy = $state(false);
	const r = $derived(detail?.payable);
	const canChange = $derived(
		session.can('finance.payable.manage') &&
			r?.status === 'open' &&
			r.lodging_status !== 'validated'
	);
	const path = $derived({ facility_id, payable_id: r?.id ?? '' });

	export async function start(payable_id: string) {
		mode = 'view';
		const { data, error } = await api.GET(
			'/api/v1/facilities/{facility_id}/payables/{payable_id}',
			{ params: { path: { facility_id, payable_id } } }
		);
		detail = data ?? null;
		failure = data ? null : errorText(error);
		open = true;
	}

	function edit(next: 'change' | 'void') {
		form = {
			invoice_no: r?.invoice_no ?? '',
			amount: (r?.amount ?? '').replace(/\.00$/, '').replace('.', ','),
			due_on: r?.due_on ?? '',
			reason: ''
		};
		failure = null;
		mode = next;
	}

	async function save(e: SubmitEvent) {
		e.preventDefault();
		busy = true;
		const { data, error } =
			mode === 'void'
				? await api.POST('/api/v1/facilities/{facility_id}/payables/{payable_id}/void', {
						params: { path },
						body: { reason: form.reason }
					})
				: await api.PUT('/api/v1/facilities/{facility_id}/payables/{payable_id}', {
						params: { path },
						body: {
							invoice_no: form.invoice_no || undefined,
							amount: rupiahInput(form.amount),
							due_on: form.due_on
						}
					});
		busy = false;
		failure = data ? null : errorText(error);
		if (!data) return;
		detail = data;
		mode = 'view';
		onsaved();
	}
</script>

<Dialog bind:open title="Utang {r?.number ?? ''}" error={failure}>
	{#if r}
		<Facts
			items={[
				['Kepada', r.owed_to],
				['Untuk', r.description],
				['Nomor faktur', r.invoice_no ?? '-'],
				['Titip faktur', r.lodging_number ?? '-'],
				['Tanggal', formatDate(r.issued_on)],
				['Jatuh tempo', formatDate(r.due_on)],
				['Nilai', formatRupiah(r.amount)],
				['Terbayar', formatRupiah(r.settled)],
				['Sisa', formatRupiah(r.outstanding)]
			]}
		/>
		{#if detail?.payments.length}
			<ul class="mt-4 grid gap-2 text-sm">
				{#each detail.payments as p (p.id)}
					<li class="flex flex-wrap justify-between gap-2 border-t pt-2">
						<span>
							{p.number} · {formatDate(p.paid_on)} · {t(`payment.method.${p.method}`)}
							<span class="block text-xs text-muted-foreground">
								{[p.account_name, p.reference, p.note, p.paid_by_name].filter(Boolean).join(' · ')}
							</span>
						</span>
						<span class="text-right tabular-nums">
							{formatRupiah(p.amount)}
							{#if Number(p.deduction)}
								<span class="block text-xs text-muted-foreground">
									potongan {formatRupiah(p.deduction)}
								</span>
							{/if}
						</span>
					</li>
				{/each}
			</ul>
		{/if}
		{#if canChange && mode === 'view'}
			<div class="mt-4 flex flex-wrap gap-2 border-t pt-4">
				<Button variant="outline" onclick={() => edit('change')}>Sesuaikan dengan faktur</Button>
				{#if !Number(r.settled)}
					<Button variant="outline" onclick={() => edit('void')}>Batalkan utang</Button>
				{/if}
			</div>
		{:else if canChange}
			<form class="mt-4 grid gap-4 border-t pt-4" onsubmit={save}>
				{#if mode === 'void'}
					<Field label="Alasan pembatalan" id="void-reason">
						<Input id="void-reason" bind:value={form.reason} required />
					</Field>
				{:else}
					<div class="grid gap-4 sm:grid-cols-2">
						<Field label="Nomor faktur" id="change-invoice">
							<Input id="change-invoice" bind:value={form.invoice_no} />
						</Field>
						<Field label="Nilai termasuk pajak dan ongkir (Rp)" id="change-amount">
							<Input id="change-amount" bind:value={form.amount} inputmode="decimal" required />
						</Field>
						<Field label="Jatuh tempo" id="change-due">
							<Input
								id="change-due"
								type="date"
								min={r.issued_on}
								bind:value={form.due_on}
								required
							/>
						</Field>
					</div>
				{/if}
				<FormActions
					label={mode === 'void' ? 'Batalkan utang' : undefined}
					loading={busy}
					oncancel={() => (mode = 'view')}
				/>
			</form>
		{/if}
	{/if}
</Dialog>
