<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Basic statistics of the active facility over a range of days, read
     from the records on request, with a CSV download of visits per day. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, formatRupiah, t } from '@rosela/i18n';
	import { Button, Card, Field, Input } from '@rosela/ui';
	import { onMount } from 'svelte';
	import { api } from '#lib/api.js';
	import FormError from '#lib/components/form-error.svelte';
	import { session } from '#lib/session.svelte.js';

	type Count = Schemas['Count'];

	const facility_id = session.facilityId!;
	let from = $state('');
	let to = $state('');
	let stats = $state<Schemas['Statistics'] | null>(null);
	let failure = $state<string | null>(null);
	let busy = $state(false);

	async function load() {
		failure = null;
		busy = true;
		const { data, error } = await api.GET('/api/v1/facilities/{facility_id}/statistics', {
			params: {
				path: { facility_id },
				query: { from: from || undefined, to: to || undefined }
			}
		});
		busy = false;
		if (!data) {
			failure = errorText(error);
			return;
		}
		stats = data;
		from = data.from;
		to = data.to;
	}
	onMount(load);

	const day = (iso: string) =>
		new Date(`${iso}T00:00:00`).toLocaleDateString('id-ID', { day: 'numeric', month: 'short' });
	const maxOf = (rows: { count: number }[]) => Math.max(1, ...rows.map((r) => r.count));
	const maxDay = $derived(Math.max(1, ...(stats?.per_day ?? []).map((d) => d.visits)));
	const disposition = (k: string) =>
		k === 'open' ? 'Masih di IGD' : t(`emergency.disposition.${k}`);
	const triage = (k: string) =>
		k === 'none' ? 'Belum ditriase' : `${k}. ${t(`emergency.triage.${k}`)}`;

	function download() {
		if (!stats) return;
		const lines = [
			'tanggal,kunjungan,batal',
			...stats.per_day.map((d) => `${d.day},${d.visits},${d.cancelled}`)
		];
		const url = URL.createObjectURL(new Blob([lines.join('\n') + '\n'], { type: 'text/csv' }));
		const a = document.createElement('a');
		a.href = url;
		a.download = `kunjungan-${stats.from}-${stats.to}.csv`;
		a.click();
		URL.revokeObjectURL(url);
	}
</script>

{#snippet bars(rows: Count[], name: (r: Count) => string)}
	{#if rows.length === 0}
		<p class="text-sm text-muted-foreground">Tidak ada data.</p>
	{:else}
		<ul class="grid gap-2">
			{#each rows as r (r.key + (r.label ?? ''))}
				<li class="grid grid-cols-[minmax(0,12rem)_1fr_3rem] items-center gap-2 text-sm">
					<span class="truncate" title={name(r)}>{name(r)}</span>
					<span class="h-2.5 rounded-full bg-secondary">
						<span
							class="block h-2.5 rounded-full bg-primary"
							style:width={`${Math.max(4, (r.count / maxOf(rows)) * 100)}%`}
						></span>
					</span>
					<span class="text-right tabular-nums">{r.count}</span>
				</li>
			{/each}
		</ul>
	{/if}
{/snippet}

<div class="flex flex-wrap items-end justify-between gap-4">
	<div class="grid gap-1">
		<h1 class="text-2xl font-extrabold">{t('nav.statistics')}</h1>
		<p class="text-sm text-muted-foreground">
			Dihitung langsung dari rekam medis dan transaksi untuk rentang tanggal yang dipilih, paling
			panjang 366 hari.
		</p>
	</div>
	<form
		class="flex flex-wrap items-end gap-2"
		onsubmit={(e) => {
			e.preventDefault();
			load();
		}}
	>
		<Field label="Dari" id="from"><Input id="from" type="date" bind:value={from} /></Field>
		<Field label="Sampai" id="to"><Input id="to" type="date" bind:value={to} /></Field>
		<Button type="submit" loading={busy}>Tampilkan</Button>
	</form>
</div>

<FormError message={failure} />

{#if stats}
	<div class="grid gap-3 sm:grid-cols-2 lg:grid-cols-4">
		{#each [['Kunjungan', stats.visits], ['Pasien', stats.patients], ['Pasien baru', stats.new_patients], ['Kunjungan batal', stats.cancelled_visits]] as [label, value] (label)}
			<Card>
				<p class="text-sm text-muted-foreground">{label}</p>
				<p class="font-heading text-3xl font-extrabold tabular-nums">{value}</p>
			</Card>
		{/each}
	</div>

	<Card title="Kunjungan per hari">
		{#if stats.per_day.length === 0}
			<p class="text-sm text-muted-foreground">Tidak ada kunjungan pada rentang ini.</p>
		{:else}
			<div
				class="flex h-40 items-end gap-1 overflow-x-auto"
				role="img"
				aria-label="Kunjungan per hari"
			>
				{#each stats.per_day as d (d.day)}
					<div
						class="flex min-w-6 flex-1 flex-col items-center gap-1"
						title={`${day(d.day)}: ${d.visits}`}
					>
						<span class="text-xs tabular-nums">{d.visits}</span>
						<span
							class="w-full rounded-t bg-primary"
							style:height={`${(d.visits / maxDay) * 100}px`}
						></span>
						<span class="text-[10px] text-muted-foreground">{day(d.day)}</span>
					</div>
				{/each}
			</div>
			<div class="mt-3">
				<Button variant="outline" size="sm" onclick={download}>Unduh CSV</Button>
			</div>
		{/if}
	</Card>

	<div class="grid gap-3 lg:grid-cols-2">
		<Card title="Per unit">
			{@render bars(stats.per_unit, (r) => r.label ?? t(`unit.kind.${r.key}`))}
		</Card>
		<Card title="Per penjamin">
			{@render bars(stats.per_payer, (r) => t(`payer.${r.key}`))}
		</Card>
		<Card title="10 diagnosis terbanyak">
			{@render bars(stats.top_diagnoses, (r) => `${r.key} ${r.label ?? ''}`)}
		</Card>
		<Card title="Layanan penunjang dan farmasi">
			<dl class="grid grid-cols-2 gap-2 text-sm">
				<dt class="text-muted-foreground">Order laboratorium</dt>
				<dd class="text-right tabular-nums">{stats.lab_orders}</dd>
				<dt class="text-muted-foreground">Order radiologi</dt>
				<dd class="text-right tabular-nums">{stats.radiology_orders}</dd>
				<dt class="text-muted-foreground">Resep diserahkan</dt>
				<dd class="text-right tabular-nums">{stats.dispenses}</dd>
				{#if stats.paid_invoices != null && stats.receipts != null}
					<dt class="text-muted-foreground">Tagihan lunas</dt>
					<dd class="text-right tabular-nums">{stats.paid_invoices}</dd>
					<dt class="text-muted-foreground">Penerimaan</dt>
					<dd class="text-right tabular-nums">{formatRupiah(stats.receipts)}</dd>
				{/if}
			</dl>
		</Card>
		{#if stats.emergency_triage.length > 0}
			<Card title="IGD per level triase">
				{@render bars(stats.emergency_triage, (r) => triage(r.key))}
			</Card>
			<Card title="IGD per keadaan keluar">
				{@render bars(stats.emergency_disposition, (r) => disposition(r.key))}
			</Card>
		{/if}
	</div>
{/if}
