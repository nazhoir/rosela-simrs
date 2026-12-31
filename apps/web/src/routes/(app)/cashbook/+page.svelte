<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- The daily cash book, requests for a budget, and the categories. -->
<script lang="ts">
	import { t } from '@rosela/i18n';
	import ViewSwitch from '#lib/components/view-switch.svelte';
	import { session } from '#lib/session.svelte.js';
	import Categories from './categories.svelte';
	import Entries from './entries.svelte';
	import Requests from './requests.svelte';

	const keeps = session.can('finance.cash.manage');
	const reads = keeps || session.can('finance.report.read');
	const views = (
		[
			['entries', 'Kas harian', reads],
			['requests', 'Pengajuan biaya', true],
			['categories', 'Kategori', keeps]
		] as const
	)
		.filter((v) => v[2])
		.map((v) => [v[0], v[1]] as const);
	let view = $state<(typeof views)[number][0]>(views[0]![0]);
</script>

<div>
	<h1 class="text-2xl font-extrabold">{t('nav.cashbook')}</h1>
	<p class="text-sm text-muted-foreground">
		Pemasukan lain, pengeluaran harian, dan pengajuan biaya dari unit sampai dicairkan.
	</p>
</div>
{#if views.length > 1}<ViewSwitch {views} bind:value={view} label="Tampilan" />{/if}

{#if view === 'entries'}
	<Entries />
{:else if view === 'requests'}
	<Requests />
{:else}
	<Categories />
{/if}
