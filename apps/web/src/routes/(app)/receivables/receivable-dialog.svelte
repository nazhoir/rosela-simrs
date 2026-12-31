<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- One receivable with its payments, and a form for the next one. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, formatRupiah, t } from '@rosela/i18n';
	import { Dialog, Field, Input, Select } from '@rosela/ui';
	import { api } from '#lib/api.js';
	import Facts from '#lib/components/facts.svelte';
	import FormActions from '#lib/components/form-actions.svelte';
	import { formatDate, today } from '#lib/format.js';
	import { session } from '#lib/session.svelte.js';
	import { rupiahInput, rupiahValue } from '../cashier/money.js';

	let { onsaved }: { onsaved: () => void } = $props();

	const facility_id = session.facilityId!;
	const canManage = session.can('billing.receivable.manage');
	const canApprove = session.can('billing.receivable.approve');
	let detail = $state<Schemas['ReceivableDetail'] | null>(null);
	let open = $state(false);
	let paid_on = $state('');
	let method = $state<Schemas['MoneyMethod']>('transfer');
	let amount = $state('');
	let difference = $state('');
	let reference = $state('');
	let note = $state('');
	let failure = $state<string | null>(null);
	let busy = $state(false);
	const r = $derived(detail?.receivable);
	const over = $derived(r ? rupiahValue(amount) - Number(r.outstanding) : 0);

	function reset() {
		paid_on = today();
		amount = difference = reference = note = '';
	}

	export async function start(receivable_id: string) {
		reset();
		const { data, error } = await api.GET(
			'/api/v1/facilities/{facility_id}/receivables/{receivable_id}',
			{ params: { path: { facility_id, receivable_id } } }
		);
		detail = data ?? null;
		failure = data ? null : errorText(error);
		open = true;
	}

	async function save(e: SubmitEvent) {
		e.preventDefault();
		if (!r) return;
		busy = true;
		const { data, error } = await api.POST(
			'/api/v1/facilities/{facility_id}/receivables/{receivable_id}/payments',
			{
				params: { path: { facility_id, receivable_id: r.id } },
				body: {
					paid_on,
					method: rupiahValue(amount) ? method : null,
					amount: rupiahInput(amount) || '0',
					// More than owed, as BPJS may pay, is booked as a difference.
					difference: over > 0 ? (-over).toFixed(2) : rupiahInput(difference) || undefined,
					reference: reference || undefined,
					note: note || undefined
				}
			}
		);
		busy = false;
		failure = data ? null : errorText(error);
		if (!data) return;
		detail = data;
		reset();
		onsaved();
	}
</script>

<Dialog bind:open title="Piutang {r?.number ?? ''}" error={failure}>
	{#if r}
		<Facts
			items={[
				['Berutang', r.debtor_name],
				['Untuk', r.description],
				['Pasien', r.patient_name ? `${r.patient_name} (${r.mrn})` : '-'],
				['Tanggal', formatDate(r.issued_on)],
				['Jatuh tempo', formatDate(r.due_on)],
				['Status', t(`receivable.status.${r.status}`)],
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
							{p.number} · {formatDate(p.paid_on)}
							{p.method ? `· ${t(`payment.method.${p.method}`)}` : ''}
							<span class="block text-xs text-muted-foreground">
								{[p.reference, p.note, p.received_by_name].filter(Boolean).join(' · ')}
							</span>
						</span>
						<span class="text-right tabular-nums">
							{formatRupiah(p.amount)}
							{#if Number(p.difference)}
								<span class="block text-xs text-muted-foreground">
									{Number(p.difference) > 0 ? 'dihapus' : 'kelebihan'}
									{formatRupiah(p.difference.replace('-', ''))}
								</span>
							{/if}
						</span>
					</li>
				{/each}
			</ul>
		{/if}
		{#if r.status === 'open' && canManage}
			<form class="mt-4 grid gap-4 border-t pt-4" onsubmit={save}>
				<div class="grid gap-4 sm:grid-cols-2">
					<Field label="Uang diterima (Rp)" id="pay-amount">
						<Input id="pay-amount" bind:value={amount} inputmode="decimal" />
					</Field>
					<Field label="Tanggal" id="pay-day">
						<Input id="pay-day" type="date" max={today()} bind:value={paid_on} required />
					</Field>
					<Field label="Cara bayar" id="pay-method">
						<Select id="pay-method" bind:value={method}>
							{#each ['transfer', 'cash', 'edc'] as m (m)}
								<option value={m}>{t(`payment.method.${m}`)}</option>
							{/each}
						</Select>
					</Field>
					{#if method !== 'cash' && rupiahValue(amount)}
						<Field
							label={method === 'edc' ? 'Kode approval EDC' : 'Referensi transfer'}
							id="pay-reference"
						>
							<Input id="pay-reference" bind:value={reference} autocomplete="off" required />
						</Field>
					{/if}
					{#if canApprove && over <= 0}
						<Field label="Dihapuskan (Rp, opsional)" id="pay-difference">
							<Input id="pay-difference" bind:value={difference} inputmode="decimal" />
						</Field>
					{/if}
					<Field label="Catatan (opsional)" id="pay-note">
						<Input id="pay-note" bind:value={note} />
					</Field>
				</div>
				{#if over > 0}
					<p class="text-sm">
						{formatRupiah(over.toFixed(2))} lebih dari sisa piutang, dicatat sebagai selisih.
					</p>
				{/if}
				<FormActions label="Catat pembayaran" loading={busy} oncancel={() => (open = false)} />
			</form>
		{/if}
	{/if}
</Dialog>
