<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- The blood bank: what is in stock, what was handed out, who gave. -->
<script lang="ts">
	import { t } from '@rosela/i18n';
	import ViewSwitch from '#lib/components/view-switch.svelte';
	import { session } from '#lib/session.svelte.js';
	import Components from './components.svelte';
	import Donations from './donations.svelte';
	import Donors from './donors.svelte';
	import Issues from './issues.svelte';
	import Stock from './stock.svelte';

	const manages = session.can('blood.bank.manage');
	const views = (
		[
			['stock', 'Stok darah', true],
			['issues', 'Penyerahan', true],
			['donations', 'Donasi', manages],
			['donors', 'Pendonor', manages],
			['components', 'Komponen', manages]
		] as const
	)
		.filter((v) => v[2])
		.map((v) => [v[0], v[1]] as const);
	let view = $state<(typeof views)[number][0]>('stock');
</script>

<div>
	<h1 class="text-2xl font-extrabold">{t('nav.blood')}</h1>
	<p class="text-sm text-muted-foreground">
		Donor, uji saring, pemisahan komponen, stok, dan penyerahan darah ke pasien.
	</p>
</div>
<ViewSwitch {views} bind:value={view} label="Tampilan" />

{#if view === 'stock'}
	<Stock />
{:else if view === 'issues'}
	<Issues />
{:else if view === 'donations'}
	<Donations />
{:else if view === 'donors'}
	<Donors />
{:else}
	<Components />
{/if}
