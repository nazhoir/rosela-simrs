<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Payments through the bank: waiting for approval, under way and done. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, formatDateTime, formatRupiah, t } from '@rosela/i18n';
	import { Alert, Badge, Button, Card, DataTable, Dialog, Field, Select, Table } from '@rosela/ui';
	import { api } from '#lib/api.js';
	import Facts from '#lib/components/facts.svelte';
	import FormError from '#lib/components/form-error.svelte';
	import ReasonDialog from '#lib/components/reason-dialog.svelte';
	import { session } from '#lib/session.svelte.js';

	type Row = Schemas['BankTransfer'];
	const facility_id = session.facilityId!;
	const canApprove = session.can('finance.transfer.approve');
	const tones = {
		requested: 'primary',
		rejected: 'neutral',
		sending: 'primary',
		paid: 'success',
		failed: 'danger'
	} as const;
	let rows = $state<Row[]>([]);
	let status = $state<Schemas['BankTransferStatus'] | ''>('');
	let shown = $state<Row | null>(null);
	let open = $state(false);
	let refusing = $state(false);
	let failure = $state<string | null>(null);
	let busy = $state(false);
	const own = $derived(shown?.requested_by === session.me?.user_id);

	async function load() {
		const { data, error } = await api.GET('/api/v1/facilities/{facility_id}/bank-transfers', {
			params: { path: { facility_id }, query: { status: status || undefined } }
		});
		rows = data?.items ?? [];
		failure = data ? null : errorText(error);
	}
	$effect(() => {
		void status;
		void load();
	});

	function show(r: Row) {
		shown = r;
		failure = null;
		open = true;
	}

	async function act(send: () => Promise<{ data?: Row; error?: unknown }>): Promise<string | null> {
		busy = true;
		const { data, error } = await send();
		busy = false;
		if (data) {
			shown = data;
			await load();
			return null;
		}
		return errorText(error);
	}
	const decide = (approve: boolean, note?: string) =>
		act(() =>
			api.POST('/api/v1/facilities/{facility_id}/bank-transfers/{transfer_id}/decision', {
				params: { path: { facility_id, transfer_id: shown!.id } },
				body: { approve, note }
			})
		);
	const check = () =>
		act(() =>
			api.POST('/api/v1/facilities/{facility_id}/bank-transfers/{transfer_id}/check', {
				params: { path: { facility_id, transfer_id: shown!.id } }
			})
		);
</script>

<div class="flex flex-wrap items-end gap-3">
	<Field label="Status" id="transfer-status">
		<Select id="transfer-status" bind:value={status}>
			<option value="">Semua</option>
			{#each Object.keys(tones) as s (s)}
				<option value={s}>{t(`transfer.status.${s}`)}</option>
			{/each}
		</Select>
	</Field>
</div>
{#if !open}<FormError message={failure} />{/if}
<Card>
	<DataTable
		columns={['Nomor', 'Kepada', 'Jumlah', 'Status', '']}
		{rows}
		empty="Belum ada transfer. Ajukan dari tab Utang."
	>
		{#snippet row(r)}
			<Table.Cell class="px-3 py-2">
				<span class="font-semibold">{r.number}</span>
				<span class="block text-xs text-muted-foreground">
					{formatDateTime(r.requested_at)} · {r.requested_by_name}
				</span>
			</Table.Cell>
			<Table.Cell class="px-3 py-2">
				{r.payee_name}
				<span class="block text-xs text-muted-foreground">
					{r.account_no}, {r.bank_name}
				</span>
			</Table.Cell>
			<Table.Cell class="px-3 py-2 tabular-nums">{formatRupiah(r.amount)}</Table.Cell>
			<Table.Cell class="px-3 py-2">
				<Badge tone={tones[r.status]}>{t(`transfer.status.${r.status}`)}</Badge>
			</Table.Cell>
			<Table.Cell class="px-3 py-2 text-right">
				<Button size="sm" variant="outline" aria-label="Lihat {r.number}" onclick={() => show(r)}>
					Lihat
				</Button>
			</Table.Cell>
		{/snippet}
	</DataTable>
</Card>

<Dialog bind:open title={shown ? `Transfer ${shown.number}` : 'Transfer'} error={failure}>
	{#if shown}
		<div class="grid gap-4">
			<Facts
				items={(
					[
						['Status', t(`transfer.status.${shown.status}`)],
						['Kepada', shown.payee_name],
						['Rekening', `${shown.account_no}, ${shown.bank_name} (${shown.bank_code})`],
						['Atas nama', shown.holder_name],
						['Menurut bank', shown.checked_name ?? 'Belum diperiksa'],
						['Jumlah', formatRupiah(shown.amount)],
						['Jalur', t(`transfer.service.${shown.service}`)],
						['Tujuan transaksi', shown.purpose && t(`transfer.purpose.${shown.purpose}`)],
						['Berita', shown.remark],
						['Diajukan', `${formatDateTime(shown.requested_at)}, ${shown.requested_by_name}`],
						[
							'Diputuskan',
							shown.decided_at && `${formatDateTime(shown.decided_at)}, ${shown.decided_by_name}`
						],
						['Catatan', shown.decision_note],
						['Nomor di bank', shown.bank_reference ?? shown.reference],
						['Keterangan bank', shown.error]
					] as [string, string | null | undefined][]
				).filter(([, value]) => value)}
			/>
			<ul class="grid gap-1 text-sm">
				{#each shown.lines as l (l.payable_id)}
					<li class="flex justify-between gap-3">
						<span>{l.number}{l.invoice_no ? `, faktur ${l.invoice_no}` : ''}</span>
						<span class="tabular-nums">{formatRupiah(l.amount)}</span>
					</li>
				{/each}
			</ul>
			{#if shown.status === 'requested'}
				<Alert>
					{#if shown.account_changed_at}
						Rekening ini terakhir diubah {formatDateTime(shown.account_changed_at)} oleh
						{shown.account_changed_by_name}. Cocokkan dengan faktur atau surat dari penerimanya.
					{:else}
						Rekening penerima sudah diganti sejak transfer ini diajukan. Tolak lalu ajukan lagi bila
						yang benar adalah rekening baru.
					{/if}
				</Alert>
				<div class="flex flex-wrap justify-end gap-2">
					{#if canApprove || own}
						<Button variant="outline" onclick={() => (refusing = true)}>
							{own ? 'Batalkan pengajuan' : 'Tolak'}
						</Button>
					{/if}
					{#if canApprove && !own}
						<Button loading={busy} onclick={async () => (failure = await decide(true))}>
							Setujui dan kirim {formatRupiah(shown.amount)}
						</Button>
					{:else if own}
						<p class="text-sm text-muted-foreground">Orang lain yang harus menyetujuinya.</p>
					{/if}
				</div>
			{:else if shown.status === 'sending'}
				<div class="flex flex-wrap items-center justify-end gap-3">
					<p class="text-sm text-muted-foreground">
						Uangnya mungkin sudah terkirim. Jangan membayar lewat cara lain dulu.
					</p>
					<Button loading={busy} onclick={async () => (failure = await check())}>
						Periksa status
					</Button>
				</div>
			{/if}
		</div>
	{/if}
</Dialog>

{#if refusing && shown}
	<ReasonDialog
		title={own ? 'Batalkan pengajuan' : `Tolak transfer ${shown.number}`}
		description="Uang belum dikirim. Utangnya bisa dibayar atau diajukan lagi setelah ini."
		label={own ? 'Batalkan pengajuan' : 'Tolak transfer'}
		act={(reason) => decide(false, reason)}
		onclose={() => (refusing = false)}
	/>
{/if}
