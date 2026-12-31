<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- The financial reports of a period: income statement, balance sheet, trial
     balance and the ledger of one account. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, formatRupiah } from '@rosela/i18n';
	import { Button, Card, Select, Table } from '@rosela/ui';
	import { api } from '#lib/api.js';
	import ViewSwitch from '#lib/components/view-switch.svelte';
	import { formatDate } from '#lib/format.js';
	import { session } from '#lib/session.svelte.js';
	import CashFlow from './cash-flow.svelte';
	import type { Report } from './reports.js';

	let {
		from,
		to,
		accounts,
		report = $bindable(),
		ledgerAccount = $bindable(),
		onerror
	}: {
		from: string;
		to: string;
		accounts: Schemas['Account'][];
		report: Report;
		/** The account of the ledger. */
		ledgerAccount: string;
		onerror: (message: string) => void;
	} = $props();

	const views = [
		['income', 'Laba rugi'],
		['balance', 'Neraca'],
		['trial', 'Neraca saldo'],
		['cash', 'Arus kas'],
		['ledger', 'Buku besar']
	] as const;
	const path = { facility_id: session.facilityId! };
	let trial = $state<Schemas['TrialBalance'] | null>(null);
	let income = $state<Schemas['IncomeStatement'] | null>(null);
	let balance = $state<Schemas['BalanceSheet'] | null>(null);
	let ledger = $state<Schemas['Ledger'] | null>(null);
	let cash = $state<Schemas['CashFlow'] | null>(null);
	const netOf = (r: Schemas['BalanceRow']) => Number(r.debit) - Number(r.credit);
	async function loadReport() {
		const query = { from, to };
		if (report === 'trial') {
			const { data, error } = await api.GET(
				'/api/v1/facilities/{facility_id}/finance/reports/trial-balance',
				{ params: { path, query } }
			);
			trial = data ?? null;
			if (error) onerror(errorText(error));
		} else if (report === 'income') {
			const { data, error } = await api.GET(
				'/api/v1/facilities/{facility_id}/finance/reports/income-statement',
				{ params: { path, query } }
			);
			income = data ?? null;
			if (error) onerror(errorText(error));
		} else if (report === 'balance') {
			const { data, error } = await api.GET(
				'/api/v1/facilities/{facility_id}/finance/reports/balance-sheet',
				{ params: { path, query } }
			);
			balance = data ?? null;
			if (error) onerror(errorText(error));
		} else if (report === 'cash') {
			const { data, error } = await api.GET(
				'/api/v1/facilities/{facility_id}/finance/reports/cash-flow',
				{ params: { path, query } }
			);
			cash = data ?? null;
			if (error) onerror(errorText(error));
		} else if (ledgerAccount) {
			const { data, error } = await api.GET(
				'/api/v1/facilities/{facility_id}/finance/reports/ledger',
				{ params: { path, query: { ...query, account_id: ledgerAccount } } }
			);
			ledger = data ?? null;
			if (error) onerror(errorText(error));
		}
	}
	$effect(() => {
		void [from, to, report, ledgerAccount];
		void loadReport();
	});
</script>

<div class="flex flex-wrap items-end gap-2 print:hidden">
	<ViewSwitch {views} bind:value={report} />
	{#if report === 'ledger'}
		<Select aria-label="Akun" bind:value={ledgerAccount}>
			<option value="">Pilih akun</option>
			{#each accounts as a (a.id)}<option value={a.id}>{a.code} {a.name}</option>{/each}
		</Select>
	{/if}
	<Button variant="outline" size="sm" onclick={() => window.print()}>Cetak</Button>
</div>
{#snippet rows(list: Schemas['BalanceRow'][])}
	{#each list as r (r.account_id)}
		<Table.Row>
			<Table.Cell class="py-0.5">{r.code} {r.name}</Table.Cell>
			<Table.Cell class="text-right tabular-nums">{formatRupiah(r.balance)}</Table.Cell>
		</Table.Row>
	{/each}
{/snippet}
{#if report === 'income' && income}
	<Card title="Laba rugi {formatDate(income.from)} sampai {formatDate(income.to)}">
		<Table.Root class="w-full text-sm">
			<Table.Body>
				<Table.Row>
					<Table.Head class="pt-2 text-left" colspan={2}>Pendapatan</Table.Head>
				</Table.Row>
				{@render rows(income.revenue)}
				<Table.Row class="border-t font-semibold">
					<Table.Cell>Jumlah pendapatan</Table.Cell>
					<Table.Cell class="text-right tabular-nums">
						{formatRupiah(income.revenue_total)}
					</Table.Cell>
				</Table.Row>
				<Table.Row><Table.Head class="pt-4 text-left" colspan={2}>Beban</Table.Head></Table.Row>
				{@render rows(income.expense)}
				<Table.Row class="border-t font-semibold">
					<Table.Cell>Jumlah beban</Table.Cell>
					<Table.Cell class="text-right tabular-nums">
						{formatRupiah(income.expense_total)}
					</Table.Cell>
				</Table.Row>
				<Table.Row class="border-t-2 text-base font-bold">
					<Table.Cell class="pt-2">Laba (rugi) bersih</Table.Cell>
					<Table.Cell class="pt-2 text-right tabular-nums">{formatRupiah(income.net)}</Table.Cell>
				</Table.Row>
			</Table.Body>
		</Table.Root>
	</Card>
{:else if report === 'balance' && balance}
	<Card title="Neraca per {formatDate(balance.to)}">
		<Table.Root class="w-full text-sm">
			<Table.Body>
				<Table.Row><Table.Head class="text-left" colspan={2}>Aset</Table.Head></Table.Row>
				{@render rows(balance.assets)}
				<Table.Row class="border-t font-semibold">
					<Table.Cell>Jumlah aset</Table.Cell>
					<Table.Cell class="text-right tabular-nums">
						{formatRupiah(balance.assets_total)}
					</Table.Cell>
				</Table.Row>
				<Table.Row><Table.Head class="pt-4 text-left" colspan={2}>Kewajiban</Table.Head></Table.Row>
				{@render rows(balance.liabilities)}
				<Table.Row><Table.Head class="pt-4 text-left" colspan={2}>Ekuitas</Table.Head></Table.Row>
				{@render rows(balance.equity)}
				<Table.Row>
					<Table.Cell class="py-0.5">Laba ditahan dan laba berjalan</Table.Cell>
					<Table.Cell class="text-right tabular-nums">
						{formatRupiah(balance.retained_earnings)}
					</Table.Cell>
				</Table.Row>
				<Table.Row class="border-t font-semibold">
					<Table.Cell>Jumlah kewajiban dan ekuitas</Table.Cell>
					<Table.Cell class="text-right tabular-nums">
						{formatRupiah(balance.liabilities_and_equity_total)}
					</Table.Cell>
				</Table.Row>
			</Table.Body>
		</Table.Root>
	</Card>
{:else if report === 'trial' && trial}
	<Card title="Neraca saldo per {formatDate(trial.to)}">
		<Table.Root class="w-full text-sm">
			<Table.Header class="text-left text-xs text-muted-foreground">
				<Table.Row>
					<Table.Head>Akun</Table.Head><Table.Head class="text-right">Debit</Table.Head><Table.Head
						class="text-right"
					>
						Kredit
					</Table.Head>
				</Table.Row>
			</Table.Header>
			<Table.Body>
				{#each trial.rows as r (r.account_id)}
					<Table.Row>
						<Table.Cell class="py-0.5">{r.code} {r.name}</Table.Cell>
						<Table.Cell class="text-right tabular-nums">
							{netOf(r) >= 0 ? formatRupiah(netOf(r).toFixed(2)) : ''}
						</Table.Cell>
						<Table.Cell class="text-right tabular-nums">
							{netOf(r) < 0 ? formatRupiah((-netOf(r)).toFixed(2)) : ''}
						</Table.Cell>
					</Table.Row>
				{/each}
				<Table.Row class="border-t font-semibold">
					<Table.Cell>Jumlah</Table.Cell>
					<Table.Cell class="text-right tabular-nums">{formatRupiah(trial.debit_total)}</Table.Cell>
					<Table.Cell class="text-right tabular-nums">
						{formatRupiah(trial.credit_total)}
					</Table.Cell>
				</Table.Row>
			</Table.Body>
		</Table.Root>
	</Card>
{:else if report === 'cash' && cash}
	<CashFlow flow={cash} />
{:else if report === 'ledger' && ledger}
	<Card title="Buku besar {ledger.account.code} {ledger.account.name}">
		<Table.Root class="w-full text-sm">
			<Table.Header class="text-left text-xs text-muted-foreground">
				<Table.Row>
					<Table.Head>Tanggal</Table.Head><Table.Head>Jurnal</Table.Head><Table.Head
						class="text-right"
					>
						Debit
					</Table.Head>
					<Table.Head class="text-right">Kredit</Table.Head><Table.Head class="text-right">
						Saldo
					</Table.Head>
				</Table.Row>
			</Table.Header>
			<Table.Body>
				<Table.Row>
					<Table.Cell colspan={4}>Saldo awal</Table.Cell>
					<Table.Cell class="text-right tabular-nums">{formatRupiah(ledger.opening)}</Table.Cell>
				</Table.Row>
				{#each ledger.entries as e, i (i)}
					<Table.Row class="border-t">
						<Table.Cell class="py-0.5">{formatDate(e.entry_date)}</Table.Cell>
						<Table.Cell>{e.number} · {e.description}</Table.Cell>
						<Table.Cell class="text-right tabular-nums">
							{Number(e.debit) > 0 ? formatRupiah(e.debit) : ''}
						</Table.Cell>
						<Table.Cell class="text-right tabular-nums">
							{Number(e.credit) > 0 ? formatRupiah(e.credit) : ''}
						</Table.Cell>
						<Table.Cell class="text-right tabular-nums">{formatRupiah(e.balance)}</Table.Cell>
					</Table.Row>
				{/each}
				<Table.Row class="border-t font-semibold">
					<Table.Cell colspan={4}>Saldo akhir</Table.Cell>
					<Table.Cell class="text-right tabular-nums">{formatRupiah(ledger.closing)}</Table.Cell>
				</Table.Row>
			</Table.Body>
		</Table.Root>
	</Card>
{/if}
