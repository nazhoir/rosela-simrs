<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- What is lent, and what comes back. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, formatRupiah, t } from '@rosela/i18n';
	import {
		Badge,
		Button,
		Card,
		Checkbox,
		DataTable,
		Dialog,
		Field,
		Input,
		Select,
		Table
	} from '@rosela/ui';
	import { api } from '#lib/api.js';
	import FormActions from '#lib/components/form-actions.svelte';
	import FormError from '#lib/components/form-error.svelte';
	import { formatDate, monthStart, today } from '#lib/format.js';
	import { session } from '#lib/session.svelte.js';
	import { rupiahInput } from '../cashier/money.js';
	import Rules from './rules.svelte';

	type Row = Schemas['LibraryLoan'];
	const facility_id = session.facilityId!;
	let open = $state(true);
	let from = $state(monthStart());
	let to = $state(today());
	let rows = $state<Row[]>([]);
	let members = $state<Schemas['LibraryMember'][]>([]);
	let failure = $state<string | null>(null);
	let doing = $state<'lend' | 'extend' | 'return' | 'rules' | null>(null);
	let loan = $state<Row | null>(null);
	let member_id = $state('');
	let copy_number = $state('');
	let due_on = $state('');
	let condition = $state<Schemas['LibraryCondition']>('good');
	let fine = $state('');
	let dialogFailure = $state<string | null>(null);
	let busy = $state(false);

	async function load() {
		const query = open ? { open } : { from, to };
		const { data, error } = await api.GET('/api/v1/facilities/{facility_id}/library/loans', {
			params: { path: { facility_id }, query }
		});
		failure = error ? errorText(error) : null;
		if (data) rows = data.items;
	}
	$effect(() => void load());

	function start(what: 'lend' | 'extend' | 'return', l: Row | null) {
		doing = what;
		loan = l;
		dialogFailure = null;
		copy_number = '';
		due_on = l?.due_on ?? '';
		condition = 'good';
		fine = '';
		if (what === 'lend')
			void api
				.GET('/api/v1/facilities/{facility_id}/library/members', {
					params: { path: { facility_id } }
				})
				.then(({ data }) => (members = data?.items ?? []));
	}

	function pick(c: Schemas['LibraryCondition']) {
		condition = c;
		fine = c === 'lost' && loan?.copy_price ? String(Number(loan.copy_price)) : '';
	}

	async function save(e: SubmitEvent) {
		e.preventDefault();
		busy = true;
		const path = { facility_id, loan_id: loan?.id ?? '' };
		const { error } =
			doing === 'lend'
				? await api.POST('/api/v1/facilities/{facility_id}/library/loans', {
						params: { path: { facility_id } },
						body: { member_id, copy_number, due_on: due_on || undefined }
					})
				: doing === 'extend'
					? await api.POST('/api/v1/facilities/{facility_id}/library/loans/{loan_id}/extend', {
							params: { path },
							body: { due_on }
						})
					: await api.POST('/api/v1/facilities/{facility_id}/library/loans/{loan_id}/return', {
							params: { path },
							body: { condition, fine: rupiahInput(fine) || undefined }
						});
		busy = false;
		dialogFailure = error ? errorText(error) : null;
		if (error) return;
		doing = null;
		await load();
	}
	const titles = { lend: 'Pinjamkan', extend: 'Perpanjang', return: 'Kembalikan' };
</script>

<FormError message={failure} />
<Card>
	<div class="mb-3 flex flex-wrap items-end gap-3">
		<label class="flex items-center gap-2 pb-2 text-sm">
			<Checkbox bind:checked={open} /> Belum kembali
		</label>
		<Field label="Dipinjam dari" id="loan-from">
			<Input id="loan-from" type="date" bind:value={from} disabled={open} />
		</Field>
		<Field label="Sampai" id="loan-to">
			<Input id="loan-to" type="date" bind:value={to} disabled={open} />
		</Field>
		<div class="ml-auto flex gap-2">
			<Button variant="outline" onclick={() => (doing = 'rules')}>Aturan pinjam</Button>
			<Button onclick={() => start('lend', null)}>Pinjamkan</Button>
		</div>
	</div>
	<DataTable
		columns={['Judul', 'Peminjam', 'Dipinjam', 'Harus kembali', 'Kembali', '']}
		{rows}
		empty="Tidak ada peminjaman."
	>
		{#snippet row(l)}
			<Table.Cell class="px-3 py-2">
				{l.title_name}
				<span class="block font-mono text-xs text-muted-foreground">{l.copy_number}</span>
			</Table.Cell>
			<Table.Cell class="px-3 py-2">
				{l.member_name}
				<span class="block font-mono text-xs text-muted-foreground">{l.member_code}</span>
			</Table.Cell>
			<Table.Cell class="px-3 py-2">{formatDate(l.lent_on)}</Table.Cell>
			<Table.Cell class="px-3 py-2">
				{formatDate(l.due_on)}
				{#if l.days_late > 0}<Badge tone="danger">Telat {l.days_late} hari</Badge>{/if}
			</Table.Cell>
			<Table.Cell class="px-3 py-2">
				{#if l.returned_on && l.return_condition}
					{formatDate(l.returned_on)}
					{#if l.return_condition !== 'good'}
						<Badge tone="danger">{t(`library.condition.${l.return_condition}`)}</Badge>
					{/if}
				{:else}-{/if}
			</Table.Cell>
			<Table.Cell class="px-3 py-2 text-right">
				{#if !l.returned_on}
					{#if l.days_late === 0}
						<Button size="sm" variant="ghost" onclick={() => start('extend', l)}>Perpanjang</Button>
					{/if}
					<Button size="sm" variant="outline" onclick={() => start('return', l)}>Kembalikan</Button>
				{/if}
			</Table.Cell>
		{/snippet}
	</DataTable>
</Card>

{#if doing === 'rules'}
	<Rules onclose={() => (doing = null)} />
{:else if doing}
	<Dialog
		open
		title={titles[doing]}
		description={loan ? `${loan.title_name}, ${loan.member_name}` : undefined}
		error={dialogFailure}
		onclose={() => (doing = null)}
	>
		<form class="grid gap-4" onsubmit={save}>
			{#if doing === 'lend'}
				<Field label="Anggota" id="loan-member">
					<Select id="loan-member" bind:value={member_id} required>
						<option value="">Pilih anggota</option>
						{#each members as m (m.id)}<option value={m.id}>{m.code} {m.name}</option>{/each}
					</Select>
				</Field>
				<Field label="Nomor inventaris" id="loan-copy" hint="Ketik atau pindai labelnya.">
					<Input id="loan-copy" bind:value={copy_number} required autocomplete="off" />
				</Field>
			{/if}
			{#if doing !== 'return'}
				<Field
					label="Harus kembali"
					id="loan-due"
					hint={doing === 'lend' ? 'Kosongkan untuk memakai lama pinjam biasa.' : undefined}
				>
					<Input id="loan-due" type="date" bind:value={due_on} required={doing === 'extend'} />
				</Field>
			{:else if loan}
				{#if Number(loan.late_fine) > 0}
					<p class="text-sm">
						Telat {loan.days_late} hari, dendanya
						<strong class="tabular-nums">{formatRupiah(loan.late_fine)}</strong>.
					</p>
				{/if}
				<Field label="Keadaan saat kembali" id="loan-condition">
					<Select id="loan-condition" bind:value={() => condition, pick}>
						{#each ['good', 'damaged', 'lost'] as const as c (c)}
							<option value={c}>{t(`library.condition.${c}`)}</option>
						{/each}
					</Select>
				</Field>
				{#if condition !== 'good'}
					<Field label="Denda (Rp)" id="loan-fine">
						<Input id="loan-fine" bind:value={fine} inputmode="decimal" />
					</Field>
				{/if}
			{/if}
			<FormActions label={titles[doing]} loading={busy} oncancel={() => (doing = null)} />
		</form>
	</Dialog>
{/if}
