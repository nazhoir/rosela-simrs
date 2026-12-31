<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- The receipt for invoices a supplier handed in, and their check. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, formatRupiah, t } from '@rosela/i18n';
	import { Badge, Button, Card, Field, Input, Table } from '@rosela/ui';
	import { page } from '$app/state';
	import { api } from '#lib/api.js';
	import FormError from '#lib/components/form-error.svelte';
	import Letterhead from '#lib/components/letterhead.svelte';
	import { formatDate } from '#lib/format.js';
	import { session } from '#lib/session.svelte.js';

	const path = $derived({
		facility_id: session.facilityId!,
		lodging_id: page.params.lodgingId!
	});
	let detail = $state<Schemas['InvoiceLodgingDetail'] | null>(null);
	let note = $state('');
	let failure = $state<string | null>(null);
	let busy = $state(false);
	const l = $derived(detail?.lodging);

	$effect(() => {
		api
			.GET('/api/v1/facilities/{facility_id}/invoice-lodgings/{lodging_id}', { params: { path } })
			.then(({ data, error }) => {
				detail = data ?? null;
				failure = data ? null : errorText(error);
			});
	});

	async function decide(validate: boolean) {
		busy = true;
		const { data, error } = await api.POST(
			'/api/v1/facilities/{facility_id}/invoice-lodgings/{lodging_id}/decision',
			{ params: { path }, body: { validate, note: note || undefined } }
		);
		busy = false;
		failure = data ? null : errorText(error);
		if (data) detail = data;
	}
</script>

<FormError message={failure} />
{#if detail && l}
	<div class="flex flex-wrap items-start justify-between gap-3 print:hidden">
		<div class="grid gap-1">
			<h1 class="text-2xl font-extrabold">Titip faktur {l.number}</h1>
			<p>
				<Badge tone={l.status === 'validated' ? 'success' : 'neutral'}>
					{t(`lodging.status.${l.status}`)}
				</Badge>
				{#if l.decided_by_name}
					<span class="text-sm text-muted-foreground">
						oleh {l.decided_by_name}{l.decision_note ? `: ${l.decision_note}` : ''}
					</span>
				{/if}
			</p>
		</div>
		<Button variant="outline" onclick={() => window.print()}>Cetak tanda terima</Button>
	</div>
	{#if l.status === 'lodged' && session.can('finance.payable.validate')}
		<Card
			class="print:hidden"
			title="Periksa faktur"
			description="Cocokkan dengan barang yang diterima. Faktur yang sah bisa dibayar, yang ditolak kembali ke daftar utang."
		>
			<div class="flex flex-wrap items-end gap-3">
				<Field label="Catatan (wajib bila ditolak)" id="note">
					<Input id="note" bind:value={note} />
				</Field>
				<Button loading={busy} onclick={() => decide(true)}>Validasi</Button>
				<Button variant="outline" loading={busy} onclick={() => decide(false)}>Tolak</Button>
			</div>
		</Card>
	{/if}
	<Card>
		<div class="grid gap-4">
			<Letterhead />
			<h2 class="text-center text-lg font-bold">Tanda terima faktur</h2>
			<div class="flex flex-wrap justify-between gap-4 text-sm">
				<div>
					<p class="text-muted-foreground">Dari</p>
					<p class="font-semibold">{l.supplier_name}</p>
				</div>
				<div class="sm:text-right">
					<p>Nomor <strong>{l.number}</strong></p>
					<p>Tanggal {formatDate(l.lodged_on)}</p>
				</div>
			</div>
			<div class="overflow-x-auto">
				<Table.Root>
					<Table.Header>
						<Table.Row>
							<Table.Head>Faktur</Table.Head>
							<Table.Head>Penerimaan</Table.Head>
							<Table.Head>Jatuh tempo</Table.Head>
							<Table.Head class="text-right">Nilai</Table.Head>
						</Table.Row>
					</Table.Header>
					<Table.Body>
						{#each detail.payables as p (p.id)}
							<Table.Row>
								<Table.Cell>{p.invoice_no ?? p.number}</Table.Cell>
								<Table.Cell>{p.receipt_number ?? '-'}</Table.Cell>
								<Table.Cell>{formatDate(p.due_on)}</Table.Cell>
								<Table.Cell class="text-right tabular-nums">{formatRupiah(p.amount)}</Table.Cell>
							</Table.Row>
						{/each}
					</Table.Body>
					<Table.Footer>
						<Table.Row>
							<Table.Cell colspan={3} class="font-semibold">Jumlah</Table.Cell>
							<Table.Cell class="text-right font-bold tabular-nums">
								{formatRupiah(l.amount)}
							</Table.Cell>
						</Table.Row>
					</Table.Footer>
				</Table.Root>
			</div>
			{#if l.note}<p class="text-sm whitespace-pre-line">{l.note}</p>{/if}
			<div class="grid grid-cols-2 gap-6 pt-6 text-center text-sm">
				<div>
					<p>Diserahkan oleh</p>
					<p class="mt-14 font-semibold">{l.handed_by}</p>
				</div>
				<div>
					<p>Diterima oleh</p>
					<p class="mt-14 font-semibold">{l.created_by_name}</p>
				</div>
			</div>
		</div>
	</Card>
{/if}
