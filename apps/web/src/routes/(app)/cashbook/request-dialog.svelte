<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- One request for a budget: its lines, the decision and the payment. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, formatRupiah, t } from '@rosela/i18n';
	import { Button, Dialog, Field, Input, Select, Table } from '@rosela/ui';
	import { api } from '#lib/api.js';
	import Facts from '#lib/components/facts.svelte';
	import PayFields from '#lib/components/pay-fields.svelte';
	import { newPay, payBody } from '#lib/components/pay-fields.js';
	import { dayOf, formatDate } from '#lib/format.js';
	import { session } from '#lib/session.svelte.js';
	import { rupiahInput } from '../cashier/money.js';

	let { onsaved }: { onsaved: () => void } = $props();

	const facility_id = session.facilityId!;
	const canApprove = session.can('finance.cost_request.approve');
	const canPay = session.can('finance.cash.manage');
	let detail = $state<Schemas['CostRequestDetail'] | null>(null);
	let categories = $state<Schemas['CashCategory'][]>([]);
	let open = $state(false);
	let amount = $state('');
	let note = $state('');
	let category_id = $state('');
	let pay = $state(newPay());
	let failure = $state<string | null>(null);
	let busy = $state(false);
	const r = $derived(detail?.request);
	const path = $derived({ facility_id, request_id: r?.id ?? '' });
	const canCancel = $derived(
		(r?.status === 'submitted' || r?.status === 'approved') && (r.is_mine || canApprove)
	);

	export async function start(request_id: string) {
		amount = note = category_id = '';
		pay = newPay();
		const { data, error } = await api.GET(
			'/api/v1/facilities/{facility_id}/cost-requests/{request_id}',
			{ params: { path: { facility_id, request_id } } }
		);
		detail = data ?? null;
		failure = data ? null : errorText(error);
		open = true;
		if (canPay && data?.request.status === 'approved') {
			const res = await api.GET('/api/v1/facilities/{facility_id}/cash-categories', {
				params: { path: { facility_id } }
			});
			categories = res.data?.items.filter((c) => c.is_active && c.kind === 'expense') ?? [];
		}
	}

	/** Shows what the server made of a step, or why it refused. */
	function done(data: Schemas['CostRequestDetail'] | undefined, error: unknown) {
		busy = false;
		failure = data ? null : errorText(error);
		if (!data) return;
		detail = data;
		onsaved();
	}

	async function decide(approve: boolean) {
		busy = true;
		const { data, error } = await api.POST(
			'/api/v1/facilities/{facility_id}/cost-requests/{request_id}/decision',
			{
				params: { path },
				body: { approve, amount: rupiahInput(amount) || null, note: note || undefined }
			}
		);
		done(data, error);
		if (data && approve && canPay) await start(data.request.id);
	}

	async function cancel() {
		busy = true;
		const { data, error } = await api.POST(
			'/api/v1/facilities/{facility_id}/cost-requests/{request_id}/cancel',
			{ params: { path } }
		);
		done(data, error);
	}

	async function payOut(e: SubmitEvent) {
		e.preventDefault();
		busy = true;
		const { data, error } = await api.POST(
			'/api/v1/facilities/{facility_id}/cost-requests/{request_id}/payment',
			{ params: { path }, body: { ...payBody(pay), paid_on: pay.day, category_id } }
		);
		done(data, error);
	}
</script>

<Dialog bind:open title="Pengajuan biaya {r?.number ?? ''}" error={failure}>
	{#if r && detail}
		<Facts
			items={[
				['Keperluan', r.purpose],
				['Diajukan oleh', [r.created_by_name, r.unit_name].filter(Boolean).join(', ')],
				['Diajukan', formatDate(dayOf(r.created_at))],
				['Urgensi', t(`cost_request.urgency.${r.urgency}`)],
				['Dibutuhkan', r.needed_on ? formatDate(r.needed_on) : '-'],
				['Status', t(`cost_request.status.${r.status}`)],
				['Diputuskan oleh', r.decided_by_name ?? '-'],
				['Catatan keputusan', r.decision_note ?? '-'],
				['Bukti kas', r.paid_number ?? '-']
			]}
		/>
		{#if r.reason}<p class="mt-3 text-sm whitespace-pre-line">{r.reason}</p>{/if}
		<Table.Root class="mt-4 w-full text-sm">
			<Table.Body>
				{#each detail.lines as l, i (i)}
					<Table.Row>
						<Table.Cell>{l.description}</Table.Cell>
						<Table.Cell class="tabular-nums">
							{Number(l.quantity).toLocaleString('id-ID')}
							{l.unit ?? ''} × {formatRupiah(l.unit_price)}
						</Table.Cell>
						<Table.Cell class="text-right tabular-nums">{formatRupiah(l.amount)}</Table.Cell>
					</Table.Row>
				{/each}
				<Table.Row class="font-semibold">
					<Table.Cell colspan={2}>Diajukan</Table.Cell>
					<Table.Cell class="text-right tabular-nums">{formatRupiah(r.amount)}</Table.Cell>
				</Table.Row>
				{#if r.approved_amount}
					<Table.Row class="font-semibold">
						<Table.Cell colspan={2}>Disetujui</Table.Cell>
						<Table.Cell class="text-right tabular-nums">
							{formatRupiah(r.approved_amount)}
						</Table.Cell>
					</Table.Row>
				{/if}
			</Table.Body>
		</Table.Root>
		{#if r.status === 'submitted' && canApprove}
			<div class="mt-4 grid gap-4 border-t pt-4 sm:grid-cols-2">
				<Field label="Disetujui sebesar (Rp, opsional)" id="decide-amount">
					<Input
						id="decide-amount"
						bind:value={amount}
						inputmode="decimal"
						placeholder="Seluruhnya"
					/>
				</Field>
				<Field label="Catatan (wajib bila ditolak)" id="decide-note">
					<Input id="decide-note" bind:value={note} />
				</Field>
				<div class="flex flex-wrap gap-2 sm:col-span-2">
					<Button loading={busy} onclick={() => decide(true)}>Setujui</Button>
					<Button variant="outline" loading={busy} onclick={() => decide(false)}>Tolak</Button>
				</div>
			</div>
		{:else if r.status === 'approved' && canPay}
			<form class="mt-4 grid gap-4 border-t pt-4 sm:grid-cols-2" onsubmit={payOut}>
				<Field label="Kategori pengeluaran" id="payout-category">
					<Select id="payout-category" bind:value={category_id} required>
						<option value="">Pilih kategori</option>
						{#each categories as c (c.id)}<option value={c.id}>{c.name}</option>{/each}
					</Select>
				</Field>
				<PayFields bind:pay id="payout" />
				<div class="sm:col-span-2">
					<Button type="submit" loading={busy}>Cairkan</Button>
				</div>
			</form>
		{/if}
		{#if canCancel}
			<div class="mt-4 border-t pt-4">
				<Button variant="outline" size="sm" loading={busy} onclick={cancel}>Tarik pengajuan</Button>
			</div>
		{/if}
	{/if}
</Dialog>
