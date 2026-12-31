<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- What to buy, from the stock and its use, and how the stock was managed. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, formatRupiah } from '@rosela/i18n';
	import { Button, Card, Checkbox, DataTable, Field, Input, Table } from '@rosela/ui';
	import { api } from '#lib/api.js';
	import FormError from '#lib/components/form-error.svelte';
	import { formatDate, monthStart, today } from '#lib/format.js';
	import { session } from '#lib/session.svelte.js';

	const facility_id = session.facilityId!;
	let failure = $state<string | null>(null);

	let months = $state('3');
	let cover = $state('1');
	let onlyShort = $state(true);
	let lines = $state<Schemas['PlanLine'][]>([]);
	const shown = $derived(onlyShort ? lines.filter((l) => Number(l.to_buy) > 0) : lines);
	const total = $derived(shown.reduce((sum, l) => sum + Number(l.cost), 0));
	$effect(() => {
		const query = { months: Number(months) || undefined, cover: Number(cover) || undefined };
		const timer = setTimeout(async () => {
			const { data, error } = await api.GET('/api/v1/facilities/{facility_id}/pharmacy/planning', {
				params: { path: { facility_id }, query }
			});
			failure = error ? errorText(error) : null;
			if (data) lines = data.items;
		}, 250);
		return () => clearTimeout(timer);
	});

	let from = $state(monthStart());
	let to = $state(today());
	let figures = $state<Schemas['DrugIndicators'] | null>(null);
	$effect(() => {
		if (!from || !to) return;
		api
			.GET('/api/v1/facilities/{facility_id}/pharmacy/indicators', {
				params: { path: { facility_id }, query: { from, to } }
			})
			.then(({ data, error }) => {
				failure = error ? errorText(error) : null;
				figures = data ?? null;
			});
	});
	const share = (part: number, whole: number) =>
		whole ? `${part} dari ${whole} (${Math.round((part / whole) * 100)}%)` : '-';
	const facts = $derived.by((): [string, string][] => {
		const f = figures;
		if (!f) return [];
		return [
			['Obat yang tersedia', share(f.in_stock, f.drugs)],
			['Di bawah atau sama dengan stok minimum', share(f.below_minimum, f.drugs)],
			['Tidak bergerak 90 hari atau lebih', share(f.idle, f.in_stock)],
			['Nilai stok', formatRupiah(f.stock_value)],
			['Nilai stok kedaluwarsa', formatRupiah(f.expired_value)],
			['Nilai pemakaian', formatRupiah(f.used_value)],
			['Perputaran stok (kali)', f.turnover ? Number(f.turnover).toLocaleString('id-ID') : '-'],
			[
				'Stok cukup untuk (bulan)',
				f.months_of_stock ? Number(f.months_of_stock).toLocaleString('id-ID') : '-'
			]
		];
	});
	const number = (v: string | null | undefined) => (v ? Number(v).toLocaleString('id-ID') : '-');
</script>

<FormError message={failure} />
<Card
	title="Rencana kebutuhan"
	description="Pemakaian rata-rata per bulan dikali lama stok yang diinginkan, ditambah stok minimum, dikurangi stok yang masih bisa dipakai. Dibulatkan ke satuan pembelian."
>
	{#snippet actions()}
		<Button size="sm" variant="outline" class="print:hidden" onclick={() => window.print()}>
			Cetak
		</Button>
	{/snippet}
	<div class="mb-3 flex flex-wrap items-end gap-3 print:hidden">
		<Field label="Lihat pemakaian (bulan)" id="plan-months">
			<Input id="plan-months" type="number" min="1" max="24" bind:value={months} />
		</Field>
		<Field label="Stok untuk (bulan)" id="plan-cover">
			<Input id="plan-cover" type="number" min="1" max="12" bind:value={cover} />
		</Field>
		<label class="flex min-h-11 items-center gap-2 text-sm">
			<Checkbox bind:checked={onlyShort} /> Hanya yang perlu dibeli
		</label>
	</div>
	<DataTable
		columns={[
			'Obat',
			'Stok',
			'Pakai per bulan',
			'Cukup (bulan)',
			'Terakhir keluar',
			'Perlu dibeli',
			'Perkiraan biaya'
		]}
		rows={shown}
		empty={onlyShort ? 'Tidak ada yang perlu dibeli.' : 'Belum ada obat aktif.'}
	>
		{#snippet row(l)}
			<Table.Cell class="px-3 py-2 font-medium">{l.name} {l.strength ?? ''}</Table.Cell>
			<Table.Cell class="px-3 py-2 tabular-nums">{number(l.stock)} {l.unit}</Table.Cell>
			<Table.Cell class="px-3 py-2 tabular-nums">{number(l.monthly_use)}</Table.Cell>
			<Table.Cell class="px-3 py-2 tabular-nums">{number(l.months_left)}</Table.Cell>
			<Table.Cell class="px-3 py-2">{l.last_used ? formatDate(l.last_used) : '-'}</Table.Cell>
			<Table.Cell class="px-3 py-2 tabular-nums">
				{number(l.to_buy)}
				{l.unit}
				{#if l.purchase_unit && Number(l.to_buy) > 0}
					<span class="block text-xs text-muted-foreground">
						{number(String(Number(l.to_buy) / Number(l.per_purchase)))}
						{l.purchase_unit}
					</span>
				{/if}
			</Table.Cell>
			<Table.Cell class="px-3 py-2 tabular-nums">{formatRupiah(l.cost)}</Table.Cell>
		{/snippet}
	</DataTable>
	<p class="mt-3 text-right font-semibold">Total {formatRupiah(total.toFixed(2))}</p>
</Card>

<Card
	title="Indikator pengelolaan obat"
	description="Keadaan stok di akhir periode dan pemakaiannya."
>
	<div class="mb-3 flex flex-wrap items-end gap-3 print:hidden">
		<Field label="Dari" id="ind-from"><Input id="ind-from" type="date" bind:value={from} /></Field>
		<Field label="Sampai" id="ind-to"><Input id="ind-to" type="date" bind:value={to} /></Field>
	</div>
	<dl class="grid gap-x-6 gap-y-3 text-sm sm:grid-cols-2 lg:grid-cols-4">
		{#each facts as [label, value] (label)}
			<div>
				<dt class="text-muted-foreground">{label}</dt>
				<dd class="font-semibold tabular-nums">{value}</dd>
			</div>
		{/each}
	</dl>
</Card>
