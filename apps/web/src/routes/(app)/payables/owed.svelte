<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- The list of debts: filter, pay several to one supplier at once, or take
     their invoices in. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, formatRupiah, t } from '@rosela/i18n';
	import {
		Badge,
		Button,
		Card,
		Checkbox,
		DataTable,
		Field,
		Input,
		Select,
		Table
	} from '@rosela/ui';
	import { api } from '#lib/api.js';
	import { downloadCsv, toCsv } from '#lib/browser.js';
	import FormError from '#lib/components/form-error.svelte';
	import { formatDate } from '#lib/format.js';
	import { session } from '#lib/session.svelte.js';
	import LodgeDialog from './lodge-dialog.svelte';
	import NewPayable from './new-payable.svelte';
	import PayDialog from './pay-dialog.svelte';
	import TransferDialog from './transfer-dialog.svelte';
	import PayableDialog from './payable-dialog.svelte';

	type Row = Schemas['Payable'];
	const facility_id = session.facilityId!;
	const canManage = session.can('finance.payable.manage');
	let rows = $state<Row[]>([]);
	let status = $state<Schemas['PayableStatus'] | ''>('open');
	let kind = $state<Schemas['PayableKind'] | ''>('');
	let domain = $state<Schemas['PurchaseDomain'] | ''>('');
	let search = $state('');
	let chosen = $state<string[]>([]);
	let failure = $state<string | null>(null);
	let detail = $state<ReturnType<typeof PayableDialog>>();
	let paying = $state<ReturnType<typeof PayDialog>>();
	let sending = $state<ReturnType<typeof TransferDialog>>();
	let lodging = $state<ReturnType<typeof LodgeDialog>>();
	let adding = $state<ReturnType<typeof NewPayable>>();

	async function load() {
		const { data, error } = await api.GET('/api/v1/facilities/{facility_id}/payables', {
			params: {
				path: { facility_id },
				query: {
					status: status || undefined,
					kind: kind || undefined,
					domain: domain || undefined
				}
			}
		});
		rows = data?.items ?? [];
		chosen = [];
		failure = data ? null : errorText(error);
	}
	$effect(() => {
		void [status, kind, domain];
		void load();
	});

	const shown = $derived(
		rows.filter((r) =>
			[r.number, r.owed_to, r.invoice_no, r.receipt_number, r.description]
				.join(' ')
				.toLowerCase()
				.includes(search.trim().toLowerCase())
		)
	);
	const outstanding = $derived(shown.reduce((s, r) => s + Number(r.outstanding), 0));
	const picked = $derived(rows.filter((r) => chosen.includes(r.id)));
	const first = $derived(picked[0]);
	const sameCreditor = (r: Row) =>
		!first || (r.supplier_id === first.supplier_id && r.creditor_id === first.creditor_id);
	const payable = $derived(picked.every((r) => r.lodging_status !== 'lodged'));
	const lodgeable = $derived(picked.every((r) => r.supplier_id && !r.lodging_id));

	function exportCsv() {
		downloadCsv(
			'utang.csv',
			toCsv([
				[
					'Nomor',
					'Jenis',
					'Kepada',
					'Faktur',
					'Penerimaan',
					'Tanggal',
					'Jatuh tempo',
					'Nilai',
					'Terbayar',
					'Sisa',
					'Status'
				],
				...shown.map((r) => [
					r.number,
					t(`payable.kind.${r.kind}`),
					r.owed_to,
					r.invoice_no,
					r.receipt_number,
					r.issued_on,
					r.due_on,
					r.amount,
					r.settled,
					r.outstanding,
					t(`receivable.status.${r.status}`)
				])
			])
		);
	}
</script>

<div class="flex flex-wrap items-end gap-3">
	<Field label="Cari" id="search"><Input id="search" bind:value={search} /></Field>
	<Field label="Status" id="status">
		<Select id="status" bind:value={status}>
			<option value="">Semua</option>
			{#each ['open', 'settled', 'void'] as s (s)}
				<option value={s}>{t(`receivable.status.${s}`)}</option>
			{/each}
		</Select>
	</Field>
	<Field label="Jenis" id="kind">
		<Select id="kind" bind:value={kind}>
			<option value="">Semua</option>
			{#each ['purchase', 'loan', 'expense'] as k (k)}
				<option value={k}>{t(`payable.kind.${k}`)}</option>
			{/each}
		</Select>
	</Field>
	<Field label="Barang" id="domain">
		<Select id="domain" bind:value={domain}>
			<option value="">Semua</option>
			{#each ['pharmacy', 'general', 'kitchen', 'asset', 'shop'] as d (d)}
				<option value={d}>{t(`supply.domain.${d}`)}</option>
			{/each}
		</Select>
	</Field>
	<Button variant="outline" disabled={!shown.length} onclick={exportCsv}>Unduh CSV</Button>
	{#if canManage}<Button onclick={() => adding?.start()}>Catat utang lain</Button>{/if}
</div>
<FormError message={failure} />

{#if picked.length}
	<div class="flex flex-wrap items-center gap-3 rounded-lg border bg-card p-3 text-sm">
		<span>{picked.length} utang ke {first?.owed_to} dipilih</span>
		<Button size="sm" disabled={!payable} onclick={() => paying?.start(picked)}>Bayar</Button>
		<Button size="sm" variant="outline" disabled={!payable} onclick={() => sending?.start(picked)}>
			Transfer lewat bank
		</Button>
		<Button
			size="sm"
			variant="outline"
			disabled={!lodgeable}
			onclick={() => lodging?.start(picked)}
		>
			Terima titipan faktur
		</Button>
		{#if !payable}<span class="text-muted-foreground">Fakturnya masih menunggu validasi.</span>{/if}
	</div>
{/if}
<Card>
	<p class="mb-3 text-sm">
		Sisa utang <strong class="tabular-nums">{formatRupiah(outstanding.toFixed(2))}</strong>
	</p>
	<DataTable
		columns={['', 'Nomor', 'Kepada', 'Jatuh tempo', 'Nilai', 'Sisa', 'Status']}
		rows={shown}
		empty="Tidak ada utang di sini."
	>
		{#snippet row(r)}
			<Table.Cell class="px-3 py-2">
				{#if canManage && r.status === 'open'}
					<Checkbox
						aria-label="Pilih {r.number}"
						checked={chosen.includes(r.id)}
						disabled={!sameCreditor(r)}
						onCheckedChange={(on: boolean) =>
							(chosen = on ? [...chosen, r.id] : chosen.filter((x) => x !== r.id))}
					/>
				{/if}
			</Table.Cell>
			<Table.Cell class="px-3 py-2">
				<Button variant="link" class="h-auto p-0 font-semibold" onclick={() => detail?.start(r.id)}>
					{r.number}
				</Button>
				<span class="block text-xs text-muted-foreground">
					{r.invoice_no ? `Faktur ${r.invoice_no}` : r.description}
				</span>
			</Table.Cell>
			<Table.Cell class="px-3 py-2">
				{r.owed_to}
				<span class="block text-xs text-muted-foreground">
					{r.domain ? t(`supply.domain.${r.domain}`) : t(`payable.kind.${r.kind}`)}
				</span>
			</Table.Cell>
			<Table.Cell class="px-3 py-2">
				<span class={{ 'text-destructive': r.overdue }}>{formatDate(r.due_on)}</span>
			</Table.Cell>
			<Table.Cell class="px-3 py-2 tabular-nums">{formatRupiah(r.amount)}</Table.Cell>
			<Table.Cell class="px-3 py-2 tabular-nums">{formatRupiah(r.outstanding)}</Table.Cell>
			<Table.Cell class="px-3 py-2">
				<Badge
					tone={r.status === 'settled' ? 'success' : r.status === 'void' ? 'neutral' : 'danger'}
				>
					{t(`receivable.status.${r.status}`)}
				</Badge>
				{#if r.status === 'open' && r.lodging_status}
					<Badge>{t(`lodging.status.${r.lodging_status}`)}</Badge>
				{/if}
			</Table.Cell>
		{/snippet}
	</DataTable>
</Card>

<PayableDialog bind:this={detail} onsaved={load} />
<PayDialog bind:this={paying} onsaved={load} />
<TransferDialog bind:this={sending} onsaved={load} />
<LodgeDialog bind:this={lodging} />
<NewPayable bind:this={adding} onsaved={load} />
