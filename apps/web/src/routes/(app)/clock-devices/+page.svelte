<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Attendance cards, attendance machines and what both recorded. -->
<script lang="ts">
	import { t } from '@rosela/i18n';
	import ViewSwitch from '#lib/components/view-switch.svelte';
	import Machines from './machines.svelte';
	import Scans from './scans.svelte';
	import Staff from './staff.svelte';

	const views = [
		['staff', 'Kartu dan nomor pegawai'],
		['machines', 'Mesin presensi'],
		['scans', 'Catatan scan']
	] as const;
	let view = $state<(typeof views)[number][0]>('staff');
</script>

<div class="print:hidden">
	<h1 class="text-2xl font-extrabold">{t('nav.clock_devices')}</h1>
	<p class="text-sm text-muted-foreground">
		Presensi lewat kartu barcode atau mesin sidik jari. Rosela hanya menyimpan nomor pegawai dan
		jamnya. Sidik jari, wajah dan foto tetap di dalam mesin.
	</p>
</div>
<div class="print:hidden"><ViewSwitch {views} bind:value={view} label="Tampilan" /></div>
{#if view === 'staff'}
	<Staff />
{:else if view === 'machines'}
	<Machines />
{:else}
	<Scans />
{/if}
