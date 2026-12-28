<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- A manual journal. What was typed stays until it is posted. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, formatRupiah } from '@rosela/i18n';
	import { Button, Dialog, Field, Input, Select } from '@rosela/ui';
	import { api } from '#lib/api.js';
	import FormActions from '#lib/components/form-actions.svelte';
	import { today } from '#lib/format.js';
	import { session } from '#lib/session.svelte.js';

	let {
		accounts,
		onsaved
	}: {
		accounts: Schemas['Account'][];
		onsaved: () => void;
	} = $props();

	const facility_id = session.facilityId!;
	let open = $state(false);
	let failure = $state<string | null>(null);
	let busy = $state(false);
	const emptyLine = () => ({ account_id: '', debit: '', credit: '', memo: '' });
	let entry = $state({ entry_date: today(), description: '', lines: [emptyLine(), emptyLine()] });
	const num = (v: string) => Number(v.replace(/\./g, '').replace(',', '.') || '0');
	const entryDebit = $derived(entry.lines.reduce((s, l) => s + num(l.debit), 0));
	const entryCredit = $derived(entry.lines.reduce((s, l) => s + num(l.credit), 0));

	export function start() {
		failure = null;
		open = true;
	}

	function close() {
		open = false;
		failure = null;
	}

	async function saveEntry(e: SubmitEvent) {
		e.preventDefault();
		busy = true;
		const money = (v: string) => (v.trim() ? String(num(v)) : '0');
		const { error } = await api.POST('/api/v1/facilities/{facility_id}/finance/journals', {
			params: { path: { facility_id } },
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
			close();
			entry = { entry_date: today(), description: '', lines: [emptyLine(), emptyLine()] };
			onsaved();
		}
	}
</script>

<Dialog
	{open}
	title="Jurnal manual"
	description="Jumlah debit dan kredit harus sama."
	size="xl"
	error={failure}
	onclose={close}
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
			oncancel={close}
		/>
	</form>
</Dialog>
