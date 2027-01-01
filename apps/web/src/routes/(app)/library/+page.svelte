<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- The library: everyone searches it, and whoever runs it lends. -->
<script lang="ts">
	import { t } from '@rosela/i18n';
	import ViewSwitch from '#lib/components/view-switch.svelte';
	import { session } from '#lib/session.svelte.js';
	import Fines from './fines.svelte';
	import Loans from './loans.svelte';
	import Members from './members.svelte';
	import Titles from './titles.svelte';

	const manages = session.can('library.loan.manage');
	const views = [
		['titles', 'Koleksi'],
		['loans', 'Peminjaman'],
		['members', 'Anggota'],
		['fines', 'Denda']
	] as const;
	let view = $state<(typeof views)[number][0]>('titles');
</script>

<div>
	<h1 class="text-2xl font-extrabold">{t('nav.library')}</h1>
	<p class="text-sm text-muted-foreground">
		Cari buku, jurnal dan e-book. Peminjaman dicatat oleh petugas perpustakaan.
	</p>
</div>
{#if manages}<ViewSwitch {views} bind:value={view} label="Bagian perpustakaan" />{/if}

{#if view === 'loans'}
	<Loans />
{:else if view === 'members'}
	<Members />
{:else if view === 'fines'}
	<Fines />
{:else}
	<Titles />
{/if}
