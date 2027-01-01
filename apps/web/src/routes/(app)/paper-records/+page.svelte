<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Paper medical record folders: where they are, who has them, how long they
     are kept, and whether the record of each visit is filled in. -->
<script lang="ts">
	import { t } from '@rosela/i18n';
	import ViewSwitch from '#lib/components/view-switch.svelte';
	import Completeness from './completeness.svelte';
	import Loans from './loans.svelte';
	import Recap from './recap.svelte';
	import Retention from './retention.svelte';
	import Shelves from './shelves.svelte';
	import Visits from './visits.svelte';

	const views = [
		['visits', 'Berkas kunjungan'],
		['shelves', 'Cari berkas'],
		['loans', 'Peminjaman'],
		['recap', 'Rekap mutasi'],
		['completeness', 'Kelengkapan'],
		['retention', 'Retensi']
	] as const;
	let view = $state<(typeof views)[number][0]>('visits');
</script>

<div>
	<h1 class="text-2xl font-extrabold">{t('nav.paper_records')}</h1>
	<p class="text-sm text-muted-foreground">
		Map kertas pasien: posisinya, peminjamnya, dan masa simpannya. Rekam medis elektronik tidak
		berubah oleh apa pun di halaman ini.
	</p>
</div>
<ViewSwitch {views} bind:value={view} label="Tampilan" />
{#if view === 'visits'}
	<Visits />
{:else if view === 'shelves'}
	<Shelves />
{:else if view === 'loans'}
	<Loans />
{:else if view === 'recap'}
	<Recap />
{:else if view === 'completeness'}
	<Completeness />
{:else}
	<Retention />
{/if}
