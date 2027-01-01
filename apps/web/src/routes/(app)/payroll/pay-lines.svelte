<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Edits what someone earns and what is kept back, line by line. `save`
     returns the text of an error, or nothing when it worked. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { formatRupiah, t } from '@rosela/i18n';
	import { Button, Dialog, Input, Select } from '@rosela/ui';
	import { untrack } from 'svelte';
	import FormActions from '#lib/components/form-actions.svelte';
	import { rupiahInput, rupiahValue } from '../cashier/money.js';

	let {
		title,
		description,
		lines,
		note = null,
		save,
		onclose
	}: {
		title: string;
		description: string;
		lines: Schemas['PayLine'][];
		/** Shown on the payslip; left out where there is none. */
		note?: string | null;
		save: (lines: Schemas['PayLine'][], note: string) => Promise<string | null>;
		onclose: () => void;
	} = $props();

	type Line = { kind: Schemas['PayKind']; name: string; amount: string };
	const empty = (): Line => ({ kind: 'earning', name: '', amount: '' });
	let rows = $state<Line[]>(
		untrack(() =>
			lines.length
				? lines.map((l) => ({ ...l, amount: l.amount.replace(/\.00$/, '').replace('.', ',') }))
				: [{ ...empty(), name: 'Gaji pokok' }]
		)
	);
	let remark = $state(untrack(() => note ?? ''));
	let failure = $state<string | null>(null);
	let busy = $state(false);

	const net = $derived(
		rows.reduce(
			(s, r) => s + (r.kind === 'earning' ? rupiahValue(r.amount) : -rupiahValue(r.amount)),
			0
		)
	);

	async function submit(e: SubmitEvent) {
		e.preventDefault();
		busy = true;
		failure = await save(
			rows
				.filter((r) => r.name.trim() || r.amount.trim())
				.map((r) => ({ kind: r.kind, name: r.name, amount: rupiahInput(r.amount) || '0' })),
			remark
		);
		busy = false;
		if (!failure) onclose();
	}
</script>

<Dialog open {title} {description} error={failure} size="lg" {onclose}>
	<form class="grid gap-4" onsubmit={submit}>
		<div class="grid gap-2">
			{#each rows as r, i (r)}
				<div class="grid gap-2 sm:grid-cols-[9rem_1fr_10rem_auto]">
					<Select bind:value={r.kind} aria-label="Jenis baris {i + 1}">
						<option value="earning">{t('hr.pay.earning')}</option>
						<option value="deduction">{t('hr.pay.deduction')}</option>
					</Select>
					<Input
						bind:value={r.name}
						maxlength={100}
						placeholder="Misalnya Tunjangan jabatan"
						aria-label="Nama baris {i + 1}"
					/>
					<Input
						bind:value={r.amount}
						inputmode="decimal"
						placeholder="Rp"
						aria-label="Jumlah baris {i + 1}"
					/>
					<Button
						variant="ghost"
						onclick={() => rows.splice(i, 1)}
						aria-label="Hapus baris {i + 1}"
					>
						Hapus
					</Button>
				</div>
			{/each}
			<div>
				<Button size="sm" variant="outline" onclick={() => rows.push(empty())}>Tambah baris</Button>
			</div>
		</div>
		{#if note !== null}
			<Input
				bind:value={remark}
				maxlength={300}
				placeholder="Catatan di slip (opsional)"
				aria-label="Catatan di slip"
			/>
		{/if}
		<p class="flex justify-between gap-4 text-sm">
			<span>Diterima</span>
			<strong class="text-lg tabular-nums">{formatRupiah(net.toFixed(2))}</strong>
		</p>
		<FormActions loading={busy} oncancel={onclose} />
	</form>
</Dialog>
