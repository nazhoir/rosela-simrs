<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- The car park: vehicles in and out, what they paid, rates and cards. -->
<script lang="ts">
	import { t } from '@rosela/i18n';
	import ViewSwitch from '#lib/components/view-switch.svelte';
	import Gate from './gate.svelte';
	import History from './history.svelte';
	import Setup from './setup.svelte';

	const views = [
		['gate', 'Masuk dan keluar'],
		['history', 'Pendapatan'],
		['setup', 'Tarif dan kartu']
	] as const;
	let view = $state<(typeof views)[number][0]>('gate');
</script>

<div>
	<h1 class="text-2xl font-extrabold">{t('nav.parking')}</h1>
	<p class="text-sm text-muted-foreground">
		Kendaraan pasien, pengunjung dan pegawai, dengan tarif per jam atau per hari.
	</p>
</div>
<ViewSwitch {views} bind:value={view} label="Tampilan" />
{#if view === 'gate'}
	<Gate />
{:else if view === 'history'}
	<History />
{:else}
	<Setup />
{/if}
