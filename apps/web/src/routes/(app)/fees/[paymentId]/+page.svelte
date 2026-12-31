<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- The slip of a fee payment, with the shares it covers, and cancelling
     it. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, formatRupiah, t } from '@rosela/i18n';
	import { Badge, Button, Card, Dialog, Field, Input, Table } from '@rosela/ui';
	import { page } from '$app/state';
	import { api } from '#lib/api.js';
	import FormActions from '#lib/components/form-actions.svelte';
	import FormError from '#lib/components/form-error.svelte';
	import Letterhead from '#lib/components/letterhead.svelte';
	import { formatDate } from '#lib/format.js';
	import { session } from '#lib/session.svelte.js';

	const path = $derived({
		facility_id: session.facilityId!,
		payment_id: page.params.paymentId!
	});
	let detail = $state<Schemas['FeePaymentDetail'] | null>(null);
	let voiding = $state(false);
	let reason = $state('');
	let failure = $state<string | null>(null);
	let busy = $state(false);
	const y = $derived(detail?.payment);

	async function load() {
		const { data, error } = await api.GET(
			'/api/v1/facilities/{facility_id}/fee-payments/{payment_id}',
			{ params: { path } }
		);
		detail = data ?? null;
		failure = data ? null : errorText(error);
	}
	$effect(() => {
		void path;
		void load();
	});

	async function cancel(e: SubmitEvent) {
		e.preventDefault();
		busy = true;
		const { error } = await api.POST(
			'/api/v1/facilities/{facility_id}/fee-payments/{payment_id}/void',
			{ params: { path }, body: { reason } }
		);
		busy = false;
		failure = error ? errorText(error) : null;
		if (error) return;
		voiding = false;
		await load();
	}
</script>

{#if !voiding}<FormError message={failure} />{/if}
{#if detail && y}
	<div class="flex flex-wrap items-start justify-between gap-3 print:hidden">
		<div class="grid gap-1">
			<h1 class="text-2xl font-extrabold">Jasa medis {y.number}</h1>
			{#if y.void_reason}
				<p><Badge tone="danger">Batal: {y.void_reason}</Badge></p>
			{/if}
		</div>
		<div class="flex flex-wrap gap-2">
			{#if !y.voided_at && session.can('finance.fee.manage')}
				<Button
					variant="outline"
					onclick={() => {
						reason = '';
						failure = null;
						voiding = true;
					}}
				>
					Batalkan pembayaran
				</Button>
			{/if}
			<Button onclick={() => window.print()} disabled={!!y.voided_at}>Cetak slip</Button>
		</div>
	</div>
	<Card>
		<div class="grid gap-4">
			<Letterhead />
			<h2 class="text-center text-lg font-bold">Slip jasa medis</h2>
			<div class="flex flex-wrap justify-between gap-4 text-sm">
				<div>
					<p class="text-muted-foreground">Kepada</p>
					<p class="font-semibold">{y.employee_name}</p>
					<p>Layanan {formatDate(y.period_from)} sampai {formatDate(y.period_to)}</p>
				</div>
				<div class="sm:text-right">
					<p>Nomor <strong>{y.number}</strong></p>
					<p>Dibayar {formatDate(y.paid_on)}</p>
					<p>
						{t(`payment.method.${y.method}`)}{y.reference ? `, ${y.reference}` : ''}
					</p>
				</div>
			</div>
			{#if detail.fees.length}
				<div class="overflow-x-auto">
					<Table.Root>
						<Table.Header>
							<Table.Row>
								<Table.Head>Tanggal</Table.Head>
								<Table.Head>Layanan</Table.Head>
								<Table.Head>Pasien</Table.Head>
								<Table.Head>Sebagai</Table.Head>
								<Table.Head class="text-right">Nilai</Table.Head>
							</Table.Row>
						</Table.Header>
						<Table.Body>
							{#each detail.fees as f (f.id)}
								<Table.Row>
									<Table.Cell>{formatDate(f.fee_date)}</Table.Cell>
									<Table.Cell>
										{f.description}{Number(f.quantity) === 1 ? '' : ` × ${Number(f.quantity)}`}
									</Table.Cell>
									<Table.Cell>{f.mrn}</Table.Cell>
									<Table.Cell>{t(`fee.part.${f.part}`)}</Table.Cell>
									<Table.Cell class="text-right tabular-nums">{formatRupiah(f.amount)}</Table.Cell>
								</Table.Row>
							{/each}
						</Table.Body>
					</Table.Root>
				</div>
			{/if}
			<dl class="grid gap-1 text-sm sm:ml-auto sm:w-72">
				<div class="flex justify-between gap-4">
					<dt>Jasa medis</dt>
					<dd class="tabular-nums">{formatRupiah(y.gross)}</dd>
				</div>
				<div class="flex justify-between gap-4">
					<dt>Pajak yang dipotong</dt>
					<dd class="tabular-nums">{formatRupiah(y.tax)}</dd>
				</div>
				<div class="flex justify-between gap-4 border-t pt-1 text-base font-bold">
					<dt>Diterima</dt>
					<dd class="tabular-nums">{formatRupiah(y.net)}</dd>
				</div>
			</dl>
			{#if y.note}<p class="text-sm whitespace-pre-line">{y.note}</p>{/if}
			<div class="grid grid-cols-2 gap-6 pt-6 text-center text-sm">
				<div>
					<p>Dibayar oleh</p>
					<p class="mt-14 font-semibold">{y.paid_by_name}</p>
				</div>
				<div>
					<p>Diterima oleh</p>
					<p class="mt-14 font-semibold">{y.employee_name}</p>
				</div>
			</div>
		</div>
	</Card>
{/if}

<Dialog
	bind:open={voiding}
	title="Batalkan pembayaran {y?.number ?? ''}"
	description="Jasa medisnya kembali menjadi belum dibayar dan jurnalnya dibalik."
	error={failure}
	size="sm"
>
	<form class="grid gap-4" onsubmit={cancel}>
		<Field label="Alasan" id="void-reason">
			<Input id="void-reason" bind:value={reason} required />
		</Field>
		<FormActions label="Batalkan pembayaran" loading={busy} oncancel={() => (voiding = false)} />
	</form>
</Dialog>
