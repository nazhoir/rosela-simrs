<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Finance: journals (Rosela's own from the cashier and manual ones),
     the reports (trial balance, income statement, balance sheet, ledger),
     the chart of accounts with its posting rules, and closing the books. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, formatDateTime, formatRupiah, t } from '@rosela/i18n';
	import { Badge, Button, Card, Dialog, Field, Input, Select } from '@rosela/ui';
	import { api } from '#lib/api.js';
	import FormActions from '#lib/components/form-actions.svelte';
	import FormError from '#lib/components/form-error.svelte';
	import { formatDate } from '#lib/format.js';
	import { session } from '#lib/session.svelte.js';

	type Kind = Schemas['AccountKind'];
	const facility_id = session.facilityId!;
	const can = {
		manage: session.can('finance.account.manage'),
		write: session.can('finance.journal.write'),
		close: session.can('finance.period.close')
	};
	const kinds: Kind[] = ['asset', 'liability', 'equity', 'revenue', 'expense'];
	const today = () => new Date().toLocaleDateString('sv-SE', { timeZone: 'Asia/Jakarta' });
	const monthStart = () => today().slice(0, 8) + '01';

	let view = $state<'journals' | 'reports' | 'accounts'>('journals');
	let from = $state(monthStart());
	let to = $state(today());
	let status = $state<Schemas['FinanceStatus'] | null>(null);
	let accounts = $state<Schemas['Account'][]>([]);
	let journals = $state<Schemas['Journal'][]>([]);
	let failure = $state<string | null>(null);
	let busy = $state(false);
	let dialog = $state<'entry' | 'account' | 'rules' | null>(null);
	function openDialog(which: NonNullable<typeof dialog>) {
		failure = null;
		dialog = which;
	}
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
		if (view === 'reports') void loadReport();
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

	// ----- manual journal -----------------------------------------------------------
	const emptyLine = () => ({ account_id: '', debit: '', credit: '', memo: '' });
	let entry = $state({ entry_date: today(), description: '', lines: [emptyLine(), emptyLine()] });
	const num = (v: string) => Number(v.replace(/\./g, '').replace(',', '.') || '0');
	const entryDebit = $derived(entry.lines.reduce((s, l) => s + num(l.debit), 0));
	const entryCredit = $derived(entry.lines.reduce((s, l) => s + num(l.credit), 0));
	async function saveEntry(e: SubmitEvent) {
		e.preventDefault();
		busy = true;
		const money = (v: string) => (v.trim() ? String(num(v)) : '0');
		const { error } = await api.POST('/api/v1/facilities/{facility_id}/finance/journals', {
			params: { path },
			body: {
				entry_date: entry.entry_date,
				description: entry.description,
				lines: entry.lines
					.filter((l) => l.account_id)
					.map((l) => ({
						account_id: l.account_id,
						debit: money(l.debit),
						credit: money(l.credit),
						memo: l.memo.trim() || undefined
					}))
			}
		});
		busy = false;
		if (error) failure = errorText(error);
		else {
			failure = null;
			dialog = null;
			entry = { entry_date: today(), description: '', lines: [emptyLine(), emptyLine()] };
			await loadJournals();
		}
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

	// ----- reports ------------------------------------------------------------------
	let report = $state<'trial' | 'income' | 'balance' | 'ledger'>('income');
	let trial = $state<Schemas['TrialBalance'] | null>(null);
	let income = $state<Schemas['IncomeStatement'] | null>(null);
	let balance = $state<Schemas['BalanceSheet'] | null>(null);
	let ledger = $state<Schemas['Ledger'] | null>(null);
	let ledgerAccount = $state('');
	const netOf = (r: Schemas['BalanceRow']) => Number(r.debit) - Number(r.credit);
	async function loadReport() {
		const query = { from, to };
		if (report === 'trial') {
			const { data, error } = await api.GET(
				'/api/v1/facilities/{facility_id}/finance/reports/trial-balance',
				{ params: { path, query } }
			);
			trial = data ?? null;
			if (error) failure = errorText(error);
		} else if (report === 'income') {
			const { data, error } = await api.GET(
				'/api/v1/facilities/{facility_id}/finance/reports/income-statement',
				{ params: { path, query } }
			);
			income = data ?? null;
			if (error) failure = errorText(error);
		} else if (report === 'balance') {
			const { data, error } = await api.GET(
				'/api/v1/facilities/{facility_id}/finance/reports/balance-sheet',
				{ params: { path, query } }
			);
			balance = data ?? null;
			if (error) failure = errorText(error);
		} else if (ledgerAccount) {
			const { data, error } = await api.GET(
				'/api/v1/facilities/{facility_id}/finance/reports/ledger',
				{ params: { path, query: { ...query, account_id: ledgerAccount } } }
			);
			ledger = data ?? null;
			if (error) failure = errorText(error);
		}
	}
	$effect(() => {
		void report;
		void ledgerAccount;
		if (view === 'reports') void loadReport();
	});

	// ----- accounts and rules -------------------------------------------------------
	let rules = $state<Schemas['PostingRule'][]>([]);
	let account = $state({ code: '', name: '', kind: 'expense' as Kind });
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
	async function saveAccount(e: SubmitEvent) {
		e.preventDefault();
		const { error } = await api.POST('/api/v1/facilities/{facility_id}/finance/accounts', {
			params: { path },
			body: { ...account, is_active: true }
		});
		if (error) failure = errorText(error);
		else {
			failure = null;
			dialog = null;
			account = { code: '', name: '', kind: 'expense' };
			await loadStatus();
		}
	}
	async function toggleAccount(a: Schemas['Account']) {
		const { error } = await api.PUT(
			'/api/v1/facilities/{facility_id}/finance/accounts/{account_id}',
			{
				params: { path: { facility_id, account_id: a.id } },
				body: { code: a.code, name: a.name, kind: a.kind, is_active: !a.is_active }
			}
		);
		if (error) failure = errorText(error);
		else await loadStatus();
	}
	// The dialog edits a copy, so cancelling leaves the listed rules alone.
	let draftRules = $state<Schemas['PostingRule'][]>([]);
	function startRules() {
		draftRules = rules.map((r) => ({ ...r }));
		openDialog('rules');
	}
	const accountName = (id: string | null | undefined) => {
		const a = accounts.find((x) => x.id === id);
		return a ? `${a.code} ${a.name}` : null;
	};
	async function saveRules(e: SubmitEvent) {
		e.preventDefault();
		busy = true;
		const { data, error } = await api.PUT(
			'/api/v1/facilities/{facility_id}/finance/posting-rules',
			{ params: { path }, body: { rules: draftRules } }
		);
		busy = false;
		if (data) {
			rules = data.items;
			failure = null;
			dialog = null;
			await loadStatus();
		} else failure = errorText(error);
	}
	const ruleLabel = (key: string) => {
		const [group, code] = key.split('.');
		return group === 'payment'
			? `Bayar: ${t(`payment.method.${code}`)}`
			: `Tagihan: ${t(`line.kind.${code}`)}`;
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
	<div class="flex flex-wrap gap-1.5">
		{#each [['journals', 'Jurnal'], ['reports', 'Laporan'], ['accounts', 'Akun']] as [k, label] (k)}
			<Button
				size="sm"
				variant={view === k ? 'default' : 'outline'}
				onclick={() => (view = k as typeof view)}
			>
				{label}
			</Button>
		{/each}
	</div>
</div>

<FormError message={dialog ? null : failure} />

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
			<Button onclick={() => openDialog('entry')}>Jurnal manual</Button>
		</div>
	{/if}
	<Card>
		<ul class="grid gap-3">
			{#each journals as j (j.id)}
				<li class="rounded-lg border p-3 text-sm">
					<div class="flex flex-wrap items-start justify-between gap-2">
						<div>
							<p class="font-semibold">{j.number} · {formatDate(j.entry_date)}</p>
							<p>{j.description}</p>
							<p class="text-xs text-muted-foreground">
								{j.posted_by_name ?? 'Otomatis'} · {formatDateTime(j.posted_at)}
							</p>
						</div>
						<span class="flex gap-1">
							<Badge>{t(`journal.source.${j.source}`)}</Badge>
							{#if j.reversed_by}<Badge tone="danger">Dibalik</Badge>{/if}
						</span>
					</div>
					<table class="mt-2 w-full">
						<tbody>
							{#each j.lines as l, i (i)}
								<tr>
									<td class="py-0.5 {Number(l.credit) > 0 ? 'pl-6' : ''}">
										{l.account_code}
										{l.account_name}
										{l.memo ? `· ${l.memo}` : ''}
									</td>
									<td class="w-36 text-right tabular-nums">
										{Number(l.debit) > 0 ? formatRupiah(l.debit) : ''}
									</td>
									<td class="w-36 text-right tabular-nums">
										{Number(l.credit) > 0 ? formatRupiah(l.credit) : ''}
									</td>
								</tr>
							{/each}
						</tbody>
					</table>
					{#if can.write && j.source === 'manual' && !j.reversed_by}
						<div class="mt-2 flex flex-wrap items-end gap-2 print:hidden">
							<Input
								aria-label="Alasan pembalik"
								placeholder="Alasan"
								bind:value={reverseReason[j.id]}
							/>
							<Button
								size="sm"
								variant="ghost"
								disabled={!reverseReason[j.id]?.trim()}
								onclick={() => reverse(j.id)}
							>
								Buat jurnal pembalik
							</Button>
						</div>
					{/if}
				</li>
			{:else}
				<li class="text-sm text-muted-foreground">Tidak ada jurnal pada periode ini.</li>
			{/each}
		</ul>
	</Card>
{:else if view === 'reports'}
	<div class="flex flex-wrap items-end gap-2 print:hidden">
		{#each [['income', 'Laba rugi'], ['balance', 'Neraca'], ['trial', 'Neraca saldo'], ['ledger', 'Buku besar']] as [k, label] (k)}
			<Button
				size="sm"
				variant={report === k ? 'default' : 'outline'}
				onclick={() => (report = k as typeof report)}
			>
				{label}
			</Button>
		{/each}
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
{:else}
	<div class="flex flex-wrap items-start gap-4">
		<Card title="Bagan akun" class="min-w-0 flex-[1_1_380px]">
			{#snippet actions()}
				{#if can.manage}
					<Button size="sm" onclick={() => openDialog('account')}>Tambah akun</Button>
				{/if}
			{/snippet}
			<ul class="grid gap-1 text-sm">
				{#each accounts as a (a.id)}
					<li class="flex items-center justify-between gap-2">
						<span class={a.is_active ? '' : 'text-muted-foreground line-through'}>
							<span class="font-mono text-xs">{a.code}</span>
							{a.name}
							<span class="text-xs text-muted-foreground">· {t(`account.kind.${a.kind}`)}</span>
						</span>
						{#if can.manage}
							<Button size="sm" variant="ghost" onclick={() => toggleAccount(a)}>
								{a.is_active ? 'Nonaktifkan' : 'Aktifkan'}
							</Button>
						{/if}
					</li>
				{:else}
					<li class="text-muted-foreground">Belum ada akun.</li>
				{/each}
			</ul>
		</Card>
		<Card
			title="Aturan posting"
			description="Akun yang dipakai saat tagihan lunas: akun aset untuk tiap cara bayar, akun pendapatan untuk tiap jenis rincian."
			class="min-w-0 flex-[1_1_380px]"
		>
			{#snippet actions()}
				{#if can.manage && rules.length > 0}
					<Button size="sm" variant="outline" onclick={startRules}>Ubah aturan</Button>
				{/if}
			{/snippet}
			<ul class="grid gap-1 text-sm">
				{#each rules as r (r.key)}
					<li class="flex flex-wrap justify-between gap-x-4 border-b py-1 last:border-0">
						<span class="text-muted-foreground">{ruleLabel(r.key)}</span>
						<span class={r.account_id ? '' : 'text-destructive'}>
							{accountName(r.account_id) ?? 'Belum diisi'}
						</span>
					</li>
				{/each}
			</ul>
		</Card>
	</div>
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

<Dialog
	open={dialog === 'entry'}
	title="Jurnal manual"
	description="Jumlah debit dan kredit harus sama."
	size="xl"
	error={failure}
	onclose={() => {
		dialog = null;
		failure = null;
	}}
>
	<form class="grid gap-3" onsubmit={saveEntry} novalidate>
		<div class="grid gap-3 sm:grid-cols-[12rem_1fr]">
			<Field label="Tanggal" id="j-date">
				<Input id="j-date" type="date" bind:value={entry.entry_date} />
			</Field>
			<Field label="Keterangan" id="j-desc">
				<Input id="j-desc" bind:value={entry.description} />
			</Field>
		</div>
		{#each entry.lines as l, i (i)}
			<div class="grid gap-2 sm:grid-cols-[1fr_9rem_9rem_1fr]">
				<Select aria-label="Akun" bind:value={l.account_id}>
					<option value="">Pilih akun</option>
					{#each accounts.filter((a) => a.is_active) as a (a.id)}
						<option value={a.id}>{a.code} {a.name}</option>
					{/each}
				</Select>
				<Input aria-label="Debit" placeholder="Debit" bind:value={l.debit} inputmode="numeric" />
				<Input aria-label="Kredit" placeholder="Kredit" bind:value={l.credit} inputmode="numeric" />
				<Input aria-label="Catatan" placeholder="Catatan" bind:value={l.memo} />
			</div>
		{/each}
		<div class="flex flex-wrap items-center gap-3">
			<Button variant="outline" size="sm" onclick={() => entry.lines.push(emptyLine())}>
				Tambah baris
			</Button>
			<span class="text-sm tabular-nums {entryDebit !== entryCredit ? 'text-destructive' : ''}">
				Debit {formatRupiah(entryDebit.toFixed(2))} · Kredit {formatRupiah(entryCredit.toFixed(2))}
			</span>
		</div>
		<FormActions
			label="Posting jurnal"
			loading={busy}
			disabled={entryDebit !== entryCredit || entryDebit === 0}
			oncancel={() => (dialog = null)}
		/>
	</form>
</Dialog>

<Dialog
	open={dialog === 'account'}
	title="Tambah akun"
	error={failure}
	onclose={() => {
		dialog = null;
		failure = null;
	}}
>
	<form class="grid gap-4" onsubmit={saveAccount} novalidate>
		<Field label="Kode" id="a-code">
			<Input id="a-code" bind:value={account.code} placeholder="5.1.05" />
		</Field>
		<Field label="Nama" id="a-name"><Input id="a-name" bind:value={account.name} /></Field>
		<Field label="Jenis" id="a-kind">
			<Select id="a-kind" bind:value={account.kind}>
				{#each kinds as k (k)}<option value={k}>{t(`account.kind.${k}`)}</option>{/each}
			</Select>
		</Field>
		<FormActions label={t('action.add')} oncancel={() => (dialog = null)} />
	</form>
</Dialog>

<Dialog
	open={dialog === 'rules'}
	title="Aturan posting"
	description="Akun aset untuk tiap cara bayar, akun pendapatan untuk tiap jenis rincian."
	size="lg"
	error={failure}
	onclose={() => {
		dialog = null;
		failure = null;
	}}
>
	<form class="grid gap-4" onsubmit={saveRules} novalidate>
		<div class="grid gap-2 text-sm">
			{#each draftRules as r (r.key)}
				<label class="grid sm:grid-cols-[1fr_16rem] items-center gap-2">
					<span>{ruleLabel(r.key)}</span>
					<Select
						value={r.account_id ?? ''}
						onchange={(ev: Event) => {
							const v = (ev.target as HTMLSelectElement).value;
							r.account_id = v || null;
						}}
					>
						<option value="">Belum diisi</option>
						{#each accounts.filter((a) => a.is_active && a.kind === (r.key.startsWith('payment.') ? 'asset' : 'revenue')) as a (a.id)}
							<option value={a.id}>{a.code} {a.name}</option>
						{/each}
					</Select>
				</label>
			{/each}
		</div>
		<FormActions loading={busy} oncancel={() => (dialog = null)} />
	</form>
</Dialog>
