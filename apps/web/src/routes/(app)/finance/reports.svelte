<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- The financial reports of a period: income statement, balance sheet, trial
     balance and the ledger of one account. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, formatRupiah } from '@rosela/i18n';
	import { Button, Card, Select } from '@rosela/ui';
	import { api } from '#lib/api.js';
	import ViewSwitch from '#lib/components/view-switch.svelte';
	import { formatDate } from '#lib/format.js';
	import { session } from '#lib/session.svelte.js';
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
		['ledger', 'Buku besar']
	] as const;
	const path = { facility_id: session.facilityId! };
	let trial = $state<Schemas['TrialBalance'] | null>(null);
	let income = $state<Schemas['IncomeStatement'] | null>(null);
	let balance = $state<Schemas['BalanceSheet'] | null>(null);
	let ledger = $state<Schemas['Ledger'] | null>(null);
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
		<tr>
			<td class="py-0.5">{r.code} {r.name}</td>
			<td class="text-right tabular-nums">{formatRupiah(r.balance)}</td>
		</tr>
	{/each}
{/snippet}
{#if report === 'income' && income}
	<Card title="Laba rugi {formatDate(income.from)} sampai {formatDate(income.to)}">
		<table class="w-full text-sm">
			<tbody>
				<tr><th class="pt-2 text-left" colspan="2">Pendapatan</th></tr>
				{@render rows(income.revenue)}
				<tr class="border-t font-semibold">
					<td>Jumlah pendapatan</td>
					<td class="text-right tabular-nums">{formatRupiah(income.revenue_total)}</td>
				</tr>
				<tr><th class="pt-4 text-left" colspan="2">Beban</th></tr>
				{@render rows(income.expense)}
				<tr class="border-t font-semibold">
					<td>Jumlah beban</td>
					<td class="text-right tabular-nums">{formatRupiah(income.expense_total)}</td>
				</tr>
				<tr class="border-t-2 text-base font-bold">
					<td class="pt-2">Laba (rugi) bersih</td>
					<td class="pt-2 text-right tabular-nums">{formatRupiah(income.net)}</td>
				</tr>
			</tbody>
		</table>
	</Card>
{:else if report === 'balance' && balance}
	<Card title="Neraca per {formatDate(balance.to)}">
		<table class="w-full text-sm">
			<tbody>
				<tr><th class="text-left" colspan="2">Aset</th></tr>
				{@render rows(balance.assets)}
				<tr class="border-t font-semibold">
					<td>Jumlah aset</td>
					<td class="text-right tabular-nums">{formatRupiah(balance.assets_total)}</td>
				</tr>
				<tr><th class="pt-4 text-left" colspan="2">Kewajiban</th></tr>
				{@render rows(balance.liabilities)}
				<tr><th class="pt-4 text-left" colspan="2">Ekuitas</th></tr>
				{@render rows(balance.equity)}
				<tr>
					<td class="py-0.5">Laba ditahan dan laba berjalan</td>
					<td class="text-right tabular-nums">{formatRupiah(balance.retained_earnings)}</td>
				</tr>
				<tr class="border-t font-semibold">
					<td>Jumlah kewajiban dan ekuitas</td>
					<td class="text-right tabular-nums">
						{formatRupiah(balance.liabilities_and_equity_total)}
					</td>
				</tr>
			</tbody>
		</table>
	</Card>
{:else if report === 'trial' && trial}
	<Card title="Neraca saldo per {formatDate(trial.to)}">
		<table class="w-full text-sm">
			<thead class="text-left text-xs text-muted-foreground">
				<tr><th>Akun</th><th class="text-right">Debit</th><th class="text-right">Kredit</th></tr>
			</thead>
			<tbody>
				{#each trial.rows as r (r.account_id)}
					<tr>
						<td class="py-0.5">{r.code} {r.name}</td>
						<td class="text-right tabular-nums">
							{netOf(r) >= 0 ? formatRupiah(netOf(r).toFixed(2)) : ''}
						</td>
						<td class="text-right tabular-nums">
							{netOf(r) < 0 ? formatRupiah((-netOf(r)).toFixed(2)) : ''}
						</td>
					</tr>
				{/each}
				<tr class="border-t font-semibold">
					<td>Jumlah</td>
					<td class="text-right tabular-nums">{formatRupiah(trial.debit_total)}</td>
					<td class="text-right tabular-nums">{formatRupiah(trial.credit_total)}</td>
				</tr>
			</tbody>
		</table>
	</Card>
{:else if report === 'ledger' && ledger}
	<Card title="Buku besar {ledger.account.code} {ledger.account.name}">
		<table class="w-full text-sm">
			<thead class="text-left text-xs text-muted-foreground">
				<tr>
					<th>Tanggal</th><th>Jurnal</th><th class="text-right">Debit</th>
					<th class="text-right">Kredit</th><th class="text-right">Saldo</th>
				</tr>
			</thead>
			<tbody>
				<tr>
					<td colspan="4">Saldo awal</td>
					<td class="text-right tabular-nums">{formatRupiah(ledger.opening)}</td>
				</tr>
				{#each ledger.entries as e, i (i)}
					<tr class="border-t">
						<td class="py-0.5">{formatDate(e.entry_date)}</td>
						<td>{e.number} · {e.description}</td>
						<td class="text-right tabular-nums">
							{Number(e.debit) > 0 ? formatRupiah(e.debit) : ''}
						</td>
						<td class="text-right tabular-nums">
							{Number(e.credit) > 0 ? formatRupiah(e.credit) : ''}
						</td>
						<td class="text-right tabular-nums">{formatRupiah(e.balance)}</td>
					</tr>
				{/each}
				<tr class="border-t font-semibold">
					<td colspan="4">Saldo akhir</td>
					<td class="text-right tabular-nums">{formatRupiah(ledger.closing)}</td>
				</tr>
			</tbody>
		</table>
	</Card>
{/if}
