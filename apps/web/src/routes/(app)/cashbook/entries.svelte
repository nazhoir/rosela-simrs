<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Other income and daily expenses of a period. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, formatRupiah, t } from '@rosela/i18n';
	import { Badge, Button, Card, DataTable, Dialog, Field, Input, Select, Table } from '@rosela/ui';
	import { api } from '#lib/api.js';
	import { downloadCsv, toCsv } from '#lib/browser.js';
	import FormActions from '#lib/components/form-actions.svelte';
	import FormError from '#lib/components/form-error.svelte';
	import PayFields from '#lib/components/pay-fields.svelte';
	import { newPay, payBody } from '#lib/components/pay-fields.js';
	import { formatDate, monthStart, today } from '#lib/format.js';
	import { session } from '#lib/session.svelte.js';
	import { rupiahInput } from '../cashier/money.js';

	type Row = Schemas['CashEntry'];
	const facility_id = session.facilityId!;
	const params = { path: { facility_id } };
	const canManage = session.can('finance.cash.manage');
	const blank = () => ({ category_id: '', amount: '', party: '', description: '' });
	let from = $state(monthStart());
	let to = $state(today());
	let kind = $state<Schemas['CashKind'] | ''>('');
	let rows = $state<Row[]>([]);
	let categories = $state<Schemas['CashCategory'][]>([]);
	let adding = $state<Schemas['CashKind'] | null>(null);
	let voiding = $state<Row | null>(null);
	let form = $state(blank());
	let pay = $state(newPay('cash'));
	let reason = $state('');
	let failure = $state<string | null>(null);
	let busy = $state(false);

	const shown = $derived(rows.filter((r) => !kind || r.kind === kind));
	const sum = (k: Schemas['CashKind']) =>
		rows
			.filter((r) => r.kind === k && !r.voided_at)
			.reduce((s, r) => s + Number(r.amount), 0)
			.toFixed(2);

	async function load() {
		const { data, error } = await api.GET('/api/v1/facilities/{facility_id}/cash-entries', {
			params: { path: { facility_id }, query: { from, to } }
		});
		rows = data?.items ?? [];
		failure = data ? null : errorText(error);
	}
	$effect(() => {
		void [from, to];
		void load();
	});
	$effect(() => {
		api
			.GET('/api/v1/facilities/{facility_id}/cash-categories', { params })
			.then(({ data }) => (categories = data?.items.filter((c) => c.is_active) ?? []));
	});

	function start(k: Schemas['CashKind']) {
		form = blank();
		pay = newPay('cash');
		failure = null;
		adding = k;
	}

	async function save(e: SubmitEvent) {
		e.preventDefault();
		busy = true;
		const { error } = await api.POST('/api/v1/facilities/{facility_id}/cash-entries', {
			params,
			body: {
				...payBody(pay),
				entry_date: pay.day,
				category_id: form.category_id,
				amount: rupiahInput(form.amount),
				party: form.party || undefined,
				description: form.description
			}
		});
		busy = false;
		failure = error ? errorText(error) : null;
		if (error) return;
		adding = null;
		await load();
	}

	async function cancel(e: SubmitEvent) {
		e.preventDefault();
		busy = true;
		const { error } = await api.POST(
			'/api/v1/facilities/{facility_id}/cash-entries/{entry_id}/void',
			{ params: { path: { facility_id, entry_id: voiding!.id } }, body: { reason } }
		);
		busy = false;
		failure = error ? errorText(error) : null;
		if (error) return;
		voiding = null;
		await load();
	}

	function exportCsv() {
		downloadCsv(
			'kas-harian.csv',
			toCsv([
				[
					'Nomor',
					'Tanggal',
					'Jenis',
					'Kategori',
					'Uraian',
					'Pihak',
					'Cara bayar',
					'Nilai',
					'Batal'
				],
				...shown.map((r) => [
					r.number,
					r.entry_date,
					t(`cash.kind.${r.kind}`),
					r.category_name,
					r.description,
					r.party,
					t(`payment.method.${r.method}`),
					r.amount,
					r.void_reason
				])
			])
		);
	}
</script>

<div class="flex flex-wrap items-end gap-3">
	<Field label="Dari" id="from"><Input id="from" type="date" bind:value={from} /></Field>
	<Field label="Sampai" id="to"><Input id="to" type="date" bind:value={to} /></Field>
	<Field label="Jenis" id="kind">
		<Select id="kind" bind:value={kind}>
			<option value="">Semua</option>
			{#each ['income', 'expense'] as k (k)}
				<option value={k}>{t(`cash.kind.${k}`)}</option>
			{/each}
		</Select>
	</Field>
	<Button variant="outline" disabled={!shown.length} onclick={exportCsv}>Unduh CSV</Button>
	{#if canManage}
		<Button onclick={() => start('expense')}>Catat pengeluaran</Button>
		<Button variant="outline" onclick={() => start('income')}>Catat pemasukan</Button>
	{/if}
</div>
{#if !adding && !voiding}<FormError message={failure} />{/if}
<Card>
	<p class="mb-3 flex flex-wrap gap-x-6 text-sm">
		<span>Masuk <strong class="tabular-nums">{formatRupiah(sum('income'))}</strong></span>
		<span>Keluar <strong class="tabular-nums">{formatRupiah(sum('expense'))}</strong></span>
	</p>
	<DataTable
		columns={['Nomor', 'Uraian', 'Cara bayar', 'Masuk', 'Keluar', '']}
		rows={shown}
		empty="Belum ada catatan kas di periode ini."
	>
		{#snippet row(r)}
			<Table.Cell class="px-3 py-2">
				<span class={['font-semibold', r.voided_at && 'line-through']}>{r.number}</span>
				<span class="block text-xs text-muted-foreground">
					{formatDate(r.entry_date)} · {r.created_by_name}
				</span>
			</Table.Cell>
			<Table.Cell class="px-3 py-2">
				{r.description}
				<span class="block text-xs text-muted-foreground">
					{[r.category_name, r.party, r.request_number].filter(Boolean).join(' · ')}
				</span>
				{#if r.void_reason}<Badge tone="danger">Batal: {r.void_reason}</Badge>{/if}
			</Table.Cell>
			<Table.Cell class="px-3 py-2">
				{t(`payment.method.${r.method}`)}
				<span class="block text-xs text-muted-foreground">
					{[r.account_name, r.reference].filter(Boolean).join(' · ')}
				</span>
			</Table.Cell>
			<Table.Cell class="px-3 py-2 tabular-nums">
				{r.kind === 'income' ? formatRupiah(r.amount) : ''}
			</Table.Cell>
			<Table.Cell class="px-3 py-2 tabular-nums">
				{r.kind === 'expense' ? formatRupiah(r.amount) : ''}
			</Table.Cell>
			<Table.Cell class="px-3 py-2 text-right">
				{#if canManage && !r.voided_at}
					<Button
						size="sm"
						variant="outline"
						onclick={() => {
							reason = '';
							failure = null;
							voiding = r;
						}}
					>
						Batalkan
					</Button>
				{/if}
			</Table.Cell>
		{/snippet}
	</DataTable>
</Card>

<Dialog
	open={!!adding}
	title={adding === 'income' ? 'Catat pemasukan' : 'Catat pengeluaran'}
	description="Tunai tanpa pilihan akun dihitung sebagai uang di laci shift Anda."
	error={failure}
	onclose={() => (adding = null)}
>
	<form class="grid gap-4" onsubmit={save}>
		<div class="grid gap-4 sm:grid-cols-2">
			<Field label="Kategori" id="entry-category">
				<Select id="entry-category" bind:value={form.category_id} required>
					<option value="">Pilih kategori</option>
					{#each categories.filter((c) => c.kind === adding) as c (c.id)}
						<option value={c.id}>{c.name}</option>
					{/each}
				</Select>
			</Field>
			<Field label="Nominal (Rp)" id="entry-amount">
				<Input id="entry-amount" bind:value={form.amount} inputmode="decimal" required />
			</Field>
			<Field
				label={adding === 'income' ? 'Diterima dari (opsional)' : 'Dibayar kepada (opsional)'}
				id="entry-party"
			>
				<Input id="entry-party" bind:value={form.party} />
			</Field>
			<PayFields bind:pay id="entry" />
		</div>
		<Field label="Uraian" id="entry-description">
			<Input id="entry-description" bind:value={form.description} required />
		</Field>
		<FormActions loading={busy} oncancel={() => (adding = null)} />
	</form>
</Dialog>
<Dialog
	open={!!voiding}
	title="Batalkan {voiding?.number ?? ''}"
	description="Jurnalnya dibalik. Catatan ini tetap terlihat sebagai batal."
	error={failure}
	size="sm"
	onclose={() => (voiding = null)}
>
	<form class="grid gap-4" onsubmit={cancel}>
		<Field label="Alasan" id="entry-reason">
			<Input id="entry-reason" bind:value={reason} required />
		</Field>
		<FormActions label="Batalkan catatan" loading={busy} oncancel={() => (voiding = null)} />
	</form>
</Dialog>
