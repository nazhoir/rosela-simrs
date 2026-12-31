<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Takes a deposit of a patient or gives it back, with its history. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, formatDateTime, formatRupiah, t } from '@rosela/i18n';
	import { Button, Dialog, Field, Input, Select } from '@rosela/ui';
	import { api } from '#lib/api.js';
	import FormActions from '#lib/components/form-actions.svelte';
	import { session } from '#lib/session.svelte.js';
	import { rupiahInput } from './money.js';

	let { onsaved }: { onsaved?: (deposit: Schemas['PatientDeposit']) => void } = $props();

	const facility_id = session.facilityId!;
	const canManage = session.can('billing.deposit.manage');
	let deposit = $state<Schemas['PatientDeposit'] | null>(null);
	let open = $state(false);
	let refund = $state(false);
	let amount = $state('');
	let method = $state<Schemas['MoneyMethod']>('cash');
	let reference = $state('');
	let note = $state('');
	let failure = $state<string | null>(null);
	let busy = $state(false);

	export async function start(patient_id: string) {
		refund = false;
		amount = reference = note = '';
		method = 'cash';
		deposit = null;
		const { data, error } = await api.GET(
			'/api/v1/facilities/{facility_id}/patients/{patient_id}/deposit',
			{ params: { path: { facility_id, patient_id } } }
		);
		failure = data ? null : errorText(error);
		deposit = data ?? null;
		open = true;
	}

	async function save(e: SubmitEvent) {
		e.preventDefault();
		if (!deposit) return;
		busy = true;
		const { data, error } = await api.POST(
			'/api/v1/facilities/{facility_id}/patients/{patient_id}/deposit',
			{
				params: { path: { facility_id, patient_id: deposit.patient_id } },
				body: {
					refund,
					amount: rupiahInput(amount),
					method,
					reference: reference || undefined,
					note: note || undefined
				}
			}
		);
		busy = false;
		failure = data ? null : errorText(error);
		if (!data) return;
		deposit = data;
		amount = reference = note = '';
		onsaved?.(data);
	}
</script>

<Dialog
	bind:open
	title="Uang muka {deposit?.patient_name ?? ''}"
	description={deposit
		? `No. RM ${deposit.mrn}, saldo ${formatRupiah(deposit.balance)}`
		: undefined}
	error={failure}
>
	{#if deposit}
		{#if canManage}
			<form class="grid gap-4" onsubmit={save}>
				<div class="flex gap-2" role="radiogroup" aria-label="Terima atau kembalikan">
					{#each [[false, 'Terima uang muka'], [true, 'Kembalikan']] as const as [value, label] (label)}
						<Button
							size="sm"
							role="radio"
							aria-checked={refund === value}
							variant={refund === value ? 'default' : 'outline'}
							disabled={value && !Number(deposit.balance)}
							onclick={() => (refund = value)}
						>
							{label}
						</Button>
					{/each}
				</div>
				<div class="grid gap-4 sm:grid-cols-2">
					<Field label="Nominal (Rp)" id="deposit-amount">
						<Input id="deposit-amount" bind:value={amount} inputmode="decimal" required />
					</Field>
					<Field label="Cara bayar" id="deposit-method">
						<Select id="deposit-method" bind:value={method}>
							{#each ['cash', 'edc', 'transfer'] as m (m)}
								<option value={m}>{t(`payment.method.${m}`)}</option>
							{/each}
						</Select>
					</Field>
					{#if method !== 'cash'}
						<Field
							label={method === 'edc' ? 'Kode approval EDC' : 'Referensi transfer'}
							id="deposit-reference"
						>
							<Input id="deposit-reference" bind:value={reference} autocomplete="off" required />
						</Field>
					{/if}
					<Field label="Catatan (opsional)" id="deposit-note">
						<Input id="deposit-note" bind:value={note} />
					</Field>
				</div>
				<FormActions loading={busy} oncancel={() => (open = false)} />
			</form>
		{/if}
		<ul class="mt-4 grid max-h-60 gap-2 overflow-y-auto text-sm">
			{#each deposit.entries as d (d.id)}
				<li class="flex flex-wrap justify-between gap-2 border-t pt-2">
					<span>
						{d.number} · {t(`deposit.kind.${d.kind}`)}
						<span class="block text-xs text-muted-foreground">
							{formatDateTime(d.created_at)} · {d.created_by_name}
							{d.method ? ` · ${t(`payment.method.${d.method}`)}` : ''}
							{d.invoice_number ? ` · ${d.invoice_number}` : ''}
						</span>
					</span>
					<span class="tabular-nums">{formatRupiah(d.amount)}</span>
				</li>
			{:else}
				<li class="text-muted-foreground">Belum ada uang muka.</li>
			{/each}
		</ul>
	{/if}
</Dialog>
