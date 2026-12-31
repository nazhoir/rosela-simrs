<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Medical service fees: what each person earned, the shares behind it,
     and what was paid out. -->
<script lang="ts">
	import { t } from '@rosela/i18n';
	import { Field, Input } from '@rosela/ui';
	import ViewSwitch from '#lib/components/view-switch.svelte';
	import { monthStart, today } from '#lib/format.js';
	import Payments from './payments.svelte';
	import People from './people.svelte';
	import Shares from './shares.svelte';

	const views = [
		['people', 'Per orang'],
		['shares', 'Rincian'],
		['payments', 'Pembayaran']
	] as const;
	let view = $state<(typeof views)[number][0]>('people');
	let from = $state(monthStart());
	let to = $state(today());
</script>

<div>
	<h1 class="text-2xl font-extrabold">{t('nav.fees')}</h1>
	<p class="text-sm text-muted-foreground">
		Terhitung sendiri saat tagihan dibayar, menurut bagi hasil di halaman Tarif. Rekap per bagian,
		poli dan bulan ada di Laporan.
	</p>
</div>
<ViewSwitch {views} bind:value={view} label="Tampilan" />
<div class="flex flex-wrap items-end gap-3">
	<Field label="Dari" id="from"><Input id="from" type="date" bind:value={from} /></Field>
	<Field label="Sampai" id="to"><Input id="to" type="date" bind:value={to} /></Field>
</div>

{#if view === 'people'}
	<People {from} {to} />
{:else if view === 'shares'}
	<Shares {from} {to} />
{:else}
	<Payments {from} {to} />
{/if}
