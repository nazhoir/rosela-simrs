<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- One payment for several debts to the same supplier or creditor. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, formatRupiah } from '@rosela/i18n';
	import { Dialog, Field, Input } from '@rosela/ui';
	import { api } from '#lib/api.js';
	import FormActions from '#lib/components/form-actions.svelte';
	import PayFields from '#lib/components/pay-fields.svelte';
	import { newPay, payBody } from '#lib/components/pay-fields.js';
	import { session } from '#lib/session.svelte.js';
	import { rupiahInput, rupiahValue } from '../cashier/money.js';

	let { onsaved }: { onsaved: () => void } = $props();

	type Line = { row: Schemas['Payable']; amount: string; deduction: string };
	let open = $state(false);
	let lines = $state<Line[]>([]);
	let pay = $state(newPay());
	let note = $state('');
	let failure = $state<string | null>(null);
	let busy = $state(false);
	const total = $derived(lines.reduce((s, l) => s + rupiahValue(l.amount), 0));

	export function start(rows: Schemas['Payable'][]) {
		lines = rows.map((row) => ({
			row,
			amount: row.outstanding.replace(/\.00$/, '').replace('.', ','),
			deduction: ''
		}));
		pay = newPay();
		note = '';
		failure = null;
		open = true;
	}

	async function save(e: SubmitEvent) {
		e.preventDefault();
		busy = true;
		const { error } = await api.POST('/api/v1/facilities/{facility_id}/payable-payments', {
			params: { path: { facility_id: session.facilityId! } },
			body: {
				...payBody(pay),
				paid_on: pay.day,
				note: note || undefined,
				lines: lines.map((l) => ({
					payable_id: l.row.id,
					amount: rupiahInput(l.amount) || '0',
					deduction: rupiahInput(l.deduction) || null
				}))
			}
		});
		busy = false;
		failure = error ? errorText(error) : null;
		if (error) return;
		open = false;
		onsaved();
	}
</script>

<Dialog
	bind:open
	title="Bayar {lines[0]?.row.owed_to ?? ''}"
	description="Potongan adalah yang tidak perlu dibayar, misalnya diskon atau barang yang diretur."
	error={failure}
>
	<form class="grid gap-4" onsubmit={save}>
		{#each lines as l, i (l.row.id)}
			<fieldset class="grid gap-3 border-t pt-3 sm:grid-cols-2">
				<legend class="sr-only">{l.row.number}</legend>
				<p class="text-sm sm:col-span-2">
					<strong>{l.row.number}</strong>
					{l.row.invoice_no ? `· faktur ${l.row.invoice_no}` : ''} · sisa {formatRupiah(
						l.row.outstanding
					)}
				</p>
				<Field label="Dibayar (Rp)" id="pay-amount-{i}">
					<Input id="pay-amount-{i}" bind:value={l.amount} inputmode="decimal" required />
				</Field>
				<Field label="Potongan (Rp, opsional)" id="pay-deduction-{i}">
					<Input id="pay-deduction-{i}" bind:value={l.deduction} inputmode="decimal" />
				</Field>
			</fieldset>
		{/each}
		<div class="grid gap-4 border-t pt-4 sm:grid-cols-2">
			<PayFields bind:pay id="pay" />
		</div>
		<Field label="Catatan (opsional)" id="pay-note">
			<Input id="pay-note" bind:value={note} />
		</Field>
		<p class="text-lg font-bold tabular-nums">{formatRupiah(total.toFixed(2))}</p>
		<FormActions label="Catat pembayaran" loading={busy} oncancel={() => (open = false)} />
	</form>
</Dialog>
