<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- A bill to a guarantor as it is printed, its approval and its payment. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, formatRupiah, t } from '@rosela/i18n';
	import { Badge, Button, Card, Dialog, Field, Input, Select, Table } from '@rosela/ui';
	import { page } from '$app/state';
	import { api } from '#lib/api.js';
	import FormActions from '#lib/components/form-actions.svelte';
	import FormError from '#lib/components/form-error.svelte';
	import Letterhead from '#lib/components/letterhead.svelte';
	import { formatDate, today } from '#lib/format.js';
	import { session } from '#lib/session.svelte.js';

	const path = $derived({
		facility_id: session.facilityId!,
		collection_id: page.params.collectionId!
	});
	const canManage = session.can('billing.receivable.manage');
	let bill = $state<Schemas['CollectionDetail'] | null>(null);
	let failure = $state<string | null>(null);
	let busy = $state(false);
	let paying = $state(false);
	let paid_on = $state(today());
	let method = $state<Schemas['MoneyMethod']>('transfer');
	let reference = $state('');
	const c = $derived(bill?.collection);
	const left = $derived(
		(bill?.receivables ?? []).reduce((s, r) => s + Number(r.outstanding), 0).toFixed(2)
	);

	$effect(() => {
		api
			.GET('/api/v1/facilities/{facility_id}/collections/{collection_id}', { params: { path } })
			.then(({ data, error }) => {
				bill = data ?? null;
				failure = data ? null : errorText(error);
			});
	});

	async function decide(cancel: boolean) {
		busy = true;
		const { data, error } = await api.POST(
			'/api/v1/facilities/{facility_id}/collections/{collection_id}/decision',
			{ params: { path }, body: { cancel } }
		);
		busy = false;
		failure = data ? null : errorText(error);
		if (data) bill = data;
	}

	async function pay(e: SubmitEvent) {
		e.preventDefault();
		busy = true;
		const { data, error } = await api.POST(
			'/api/v1/facilities/{facility_id}/collections/{collection_id}/payments',
			{
				params: { path },
				body: { paid_on, method, reference: reference || undefined, amount: left }
			}
		);
		busy = false;
		failure = data ? null : errorText(error);
		if (!data) return;
		bill = data;
		paying = false;
	}
</script>

{#if !paying}<FormError message={failure} />{/if}
{#if bill && c}
	<div class="flex flex-wrap items-start justify-between gap-3 print:hidden">
		<div class="grid gap-1">
			<h1 class="text-2xl font-extrabold">Tagihan {c.number}</h1>
			<p>
				<Badge tone={c.status === 'approved' ? 'success' : 'neutral'}>
					{t(`collection.status.${c.status}`)}
				</Badge>
			</p>
		</div>
		<div class="flex flex-wrap gap-2">
			{#if c.status === 'draft'}
				{#if session.can('billing.receivable.approve')}
					<Button loading={busy} onclick={() => decide(false)}>Setujui</Button>
				{/if}
				{#if canManage}
					<Button variant="outline" loading={busy} onclick={() => decide(true)}>Batalkan</Button>
				{/if}
			{:else if c.status === 'approved' && canManage && Number(left)}
				<Button onclick={() => (paying = true)}>Catat pembayaran</Button>
			{/if}
			<Button variant="outline" onclick={() => window.print()}>Cetak</Button>
		</div>
	</div>
	<Card>
		<div class="grid gap-4">
			<Letterhead />
			<div class="flex flex-wrap justify-between gap-4 text-sm">
				<div>
					<p class="text-muted-foreground">Kepada</p>
					<p class="font-semibold">{c.debtor_name}</p>
					{#if c.debtor_address}<p class="whitespace-pre-line">{c.debtor_address}</p>{/if}
				</div>
				<div class="sm:text-right">
					<p>Nomor <strong>{c.number}</strong></p>
					<p>Tanggal {formatDate(c.issued_on)}</p>
					<p>Jatuh tempo {formatDate(c.due_on)}</p>
				</div>
			</div>
			<div class="overflow-x-auto">
				<Table.Root>
					<Table.Header>
						<Table.Row>
							<Table.Head>Tanggal</Table.Head>
							<Table.Head>Pasien</Table.Head>
							<Table.Head>Uraian</Table.Head>
							<Table.Head class="text-right">Nilai</Table.Head>
							<Table.Head class="text-right">Sisa</Table.Head>
						</Table.Row>
					</Table.Header>
					<Table.Body>
						{#each bill.receivables as r (r.id)}
							<Table.Row>
								<Table.Cell>{formatDate(r.issued_on)}</Table.Cell>
								<Table.Cell>
									{r.patient_name ?? '-'}
									{#if r.mrn}<span class="block text-xs text-muted-foreground">{r.mrn}</span>{/if}
								</Table.Cell>
								<Table.Cell>{r.description}</Table.Cell>
								<Table.Cell class="text-right tabular-nums">{formatRupiah(r.amount)}</Table.Cell>
								<Table.Cell class="text-right tabular-nums">
									{formatRupiah(r.outstanding)}
								</Table.Cell>
							</Table.Row>
						{/each}
					</Table.Body>
					<Table.Footer>
						<Table.Row>
							<Table.Cell colspan={3} class="font-semibold">Jumlah</Table.Cell>
							<Table.Cell class="text-right tabular-nums">{formatRupiah(c.amount)}</Table.Cell>
							<Table.Cell class="text-right font-bold tabular-nums">
								{formatRupiah(left)}
							</Table.Cell>
						</Table.Row>
					</Table.Footer>
				</Table.Root>
			</div>
			{#if c.note}<p class="text-sm whitespace-pre-line">{c.note}</p>{/if}
			{#if bill.invoice_note}
				<p class="text-sm whitespace-pre-line">{bill.invoice_note}</p>
			{/if}
			<div class="grid grid-cols-2 gap-6 pt-6 text-center text-sm">
				<div>
					<p>Dibuat oleh</p>
					<p class="mt-14 font-semibold">{c.created_by_name}</p>
				</div>
				<div>
					<p>Disetujui oleh</p>
					<p class="mt-14 font-semibold">{c.approved_by_name ?? '....................'}</p>
				</div>
			</div>
		</div>
	</Card>
	<Dialog
		bind:open={paying}
		title="Catat pembayaran {c.number}"
		description="Untuk seluruh sisa tagihan. Kalau yang dibayar berbeda, catat di tiap piutangnya."
		error={failure}
		size="sm"
	>
		<form class="grid gap-4" onsubmit={pay}>
			<p class="text-lg font-bold tabular-nums">{formatRupiah(left)}</p>
			<Field label="Tanggal" id="bill-day">
				<Input id="bill-day" type="date" max={today()} bind:value={paid_on} required />
			</Field>
			<Field label="Cara bayar" id="bill-method">
				<Select id="bill-method" bind:value={method}>
					{#each ['transfer', 'cash', 'edc'] as m (m)}
						<option value={m}>{t(`payment.method.${m}`)}</option>
					{/each}
				</Select>
			</Field>
			{#if method !== 'cash'}
				<Field
					label={method === 'edc' ? 'Kode approval EDC' : 'Referensi transfer'}
					id="bill-reference"
				>
					<Input id="bill-reference" bind:value={reference} autocomplete="off" required />
				</Field>
			{/if}
			<FormActions label="Catat" loading={busy} oncancel={() => (paying = false)} />
		</form>
	</Dialog>
{/if}
