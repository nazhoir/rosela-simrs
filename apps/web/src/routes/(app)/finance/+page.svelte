<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Finance: journals (Rosela's own from the cashier and manual ones),
     the reports (trial balance, income statement, balance sheet, ledger),
     the chart of accounts with its posting rules, and closing the books. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, t } from '@rosela/i18n';
	import { Button, Card, Field, Input } from '@rosela/ui';
	import { api } from '#lib/api.js';
	import FormError from '#lib/components/form-error.svelte';
	import ViewSwitch from '#lib/components/view-switch.svelte';
	import { formatDate, monthStart, today } from '#lib/format.js';
	import { session } from '#lib/session.svelte.js';
	import AccountDialog from './account-dialog.svelte';
	import Chart from './chart.svelte';
	import EntryDialog from './entry-dialog.svelte';
	import Journals from './journals.svelte';
	import Reports from './reports.svelte';
	import type { Report } from './reports.js';
	import RulesDialog from './rules-dialog.svelte';
	import { ruleLabel } from './rules.js';

	const facility_id = session.facilityId!;
	const can = {
		manage: session.can('finance.account.manage'),
		write: session.can('finance.journal.write'),
		close: session.can('finance.period.close')
	};

	const views = [
		['journals', 'Jurnal'],
		['reports', 'Laporan'],
		['accounts', 'Akun']
	] as const;
	let view = $state<'journals' | 'reports' | 'accounts'>('journals');
	let from = $state(monthStart());
	let to = $state(today());
	let status = $state<Schemas['FinanceStatus'] | null>(null);
	let accounts = $state<Schemas['Account'][]>([]);
	let journals = $state<Schemas['Journal'][]>([]);
	let failure = $state<string | null>(null);
	let busy = $state(false);
	let entryDialog = $state<ReturnType<typeof EntryDialog>>();
	let accountDialog = $state<ReturnType<typeof AccountDialog>>();
	let rulesDialog = $state<ReturnType<typeof RulesDialog>>();
	const path = { facility_id };

	async function loadStatus() {
		const [s, a] = await Promise.all([
			api.GET('/api/v1/facilities/{facility_id}/finance/status', { params: { path } }),
			api.GET('/api/v1/facilities/{facility_id}/finance/accounts', { params: { path } })
		]);
		if (s.data) status = s.data;
		else failure = errorText(s.error);
		accounts = a.data?.items ?? [];
	}
	async function loadJournals() {
		const { data, error } = await api.GET('/api/v1/facilities/{facility_id}/finance/journals', {
			params: { path, query: { from, to } }
		});
		if (data) journals = data.items;
		else failure = errorText(error);
	}
	$effect(() => {
		void loadStatus();
	});
	$effect(() => {
		void from;
		void to;
		if (view === 'journals') void loadJournals();
	});

	async function catchUp() {
		busy = true;
		const { data, error } = await api.POST('/api/v1/facilities/{facility_id}/finance/catch-up', {
			params: { path }
		});
		busy = false;
		if (data) {
			status = data;
			failure = null;
			await loadJournals();
		} else failure = errorText(error);
	}

	let reverseReason = $state<Record<string, string>>({});
	async function reverse(id: string) {
		const { error } = await api.POST(
			'/api/v1/facilities/{facility_id}/finance/journals/{journal_id}/reverse',
			{
				params: { path: { facility_id, journal_id: id } },
				body: { reason: reverseReason[id] ?? '' }
			}
		);
		if (error) failure = errorText(error);
		else {
			failure = null;
			await loadJournals();
		}
	}

	let report = $state<Report>('income');
	let ledgerAccount = $state('');

	// ----- accounts and rules -------------------------------------------------------
	let rules = $state<Schemas['PostingRule'][]>([]);
	async function loadRules() {
		const { data } = await api.GET('/api/v1/facilities/{facility_id}/finance/posting-rules', {
			params: { path }
		});
		rules = data?.items ?? [];
	}
	$effect(() => {
		if (view === 'accounts') void loadRules();
	});
	async function basicChart() {
		busy = true;
		const { error } = await api.POST('/api/v1/facilities/{facility_id}/finance/accounts/basic', {
			params: { path }
		});
		busy = false;
		if (error) failure = errorText(error);
		else {
			failure = null;
			await Promise.all([loadStatus(), loadRules()]);
		}
	}
	async function changeAccount(
		a: Schemas['Account'],
		change: { is_active?: boolean; is_cash?: boolean }
	) {
		const { error } = await api.PUT(
			'/api/v1/facilities/{facility_id}/finance/accounts/{account_id}',
			{
				params: { path: { facility_id, account_id: a.id } },
				body: { ...a, ...change }
			}
		);
		if (error) failure = errorText(error);
		else await loadStatus();
	}
	const rulesSaved = async (saved: Schemas['PostingRule'][]) => {
		rules = saved;
		await loadStatus();
	};

	let closeTo = $state('');
	async function closeBooks() {
		const { data, error } = await api.POST('/api/v1/facilities/{facility_id}/finance/close', {
			params: { path },
			body: { closed_to: closeTo }
		});
		if (data) {
			status = data;
			failure = null;
		} else failure = errorText(error);
	}
</script>

<div class="flex flex-wrap items-end justify-between gap-4 print:hidden">
	<div>
		<h1 class="text-2xl font-extrabold">{t('nav.finance')}</h1>
		<p class="text-sm text-muted-foreground">
			Tagihan yang lunas dijurnal otomatis. Jurnal tidak diubah, kesalahan dibetulkan dengan jurnal
			pembalik.
		</p>
	</div>
	<ViewSwitch {views} bind:value={view} />
</div>

<FormError message={failure} />

{#if status && !status.has_accounts}
	<Card title="Belum ada bagan akun" class="print:hidden">
		<p class="text-sm">
			Tagihan yang lunas menunggu dijurnal sampai bagan akun dan aturan posting diisi.
		</p>
		{#if can.manage}
			<Button class="mt-3" onclick={basicChart} loading={busy}>Pakai bagan akun dasar RS</Button>
		{/if}
	</Card>
{/if}
{#if status?.pending.length}
	<Card title="Tagihan yang belum dijurnal" class="print:hidden">
		<ul class="grid gap-1 text-sm">
			{#each status.pending.slice(0, 10) as p (p.invoice_id + p.event)}
				<li>{p.invoice_number} · aturan posting {ruleLabel(p.reason)} belum diisi</li>
			{/each}
		</ul>
		{#if status.pending.length > 10}
			<p class="text-xs text-muted-foreground">dan {status.pending.length - 10} lainnya</p>
		{/if}
		{#if can.write}
			<Button class="mt-3" variant="outline" onclick={catchUp} loading={busy}>
				Jurnalkan yang tertinggal
			</Button>
		{/if}
	</Card>
{/if}

<div class="flex flex-wrap items-end gap-3 print:hidden">
	<Field label="Dari" id="from"><Input id="from" type="date" bind:value={from} /></Field>
	<Field label="Sampai" id="to"><Input id="to" type="date" bind:value={to} /></Field>
	{#if status?.closed_to}
		<p class="text-sm text-muted-foreground">Buku ditutup sampai {formatDate(status.closed_to)}</p>
	{/if}
</div>

{#if view === 'journals'}
	{#if can.write && status?.has_accounts}
		<div class="print:hidden">
			<Button
				onclick={() => {
					failure = null;
					entryDialog?.start();
				}}
			>
				Jurnal manual
			</Button>
		</div>
	{/if}
	<Journals {journals} bind:reasons={reverseReason} onreverse={reverse} />
{:else if view === 'reports'}
	<Reports
		{from}
		{to}
		{accounts}
		bind:report
		bind:ledgerAccount
		onerror={(message) => (failure = message)}
	/>
{:else}
	<Chart
		{accounts}
		{rules}
		onadd={() => {
			failure = null;
			accountDialog?.start();
		}}
		onchange={changeAccount}
		onrules={() => {
			failure = null;
			rulesDialog?.start(rules);
		}}
	/>
	{#if can.close}
		<Card
			title="Tutup buku"
			description="Sesudah ditutup, tidak ada jurnal yang boleh bertanggal sampai hari itu."
		>
			<div class="flex flex-wrap items-end gap-3">
				<Field label="Tutup sampai tanggal" id="close-to">
					<Input id="close-to" type="date" bind:value={closeTo} />
				</Field>
				<Button variant="outline" disabled={!closeTo} onclick={closeBooks}>Tutup buku</Button>
			</div>
		</Card>
	{/if}
{/if}

<EntryDialog bind:this={entryDialog} {accounts} onsaved={loadJournals} />
<AccountDialog bind:this={accountDialog} onsaved={loadStatus} />
<RulesDialog bind:this={rulesDialog} {accounts} onsaved={rulesSaved} />
