<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- What the facility owes: debts, invoices suppliers handed in, payments,
     and those who are owed besides suppliers. -->
<script lang="ts">
	import { t } from '@rosela/i18n';
	import ViewSwitch from '#lib/components/view-switch.svelte';
	import Creditors from './creditors.svelte';
	import Lodgings from './lodgings.svelte';
	import Owed from './owed.svelte';
	import PayeeAccounts from './payee-accounts.svelte';
	import Payments from './payments.svelte';
	import Transfers from './transfers.svelte';

	const views = [
		['owed', 'Utang'],
		['lodgings', 'Titip faktur'],
		['payments', 'Pembayaran'],
		['transfers', 'Transfer bank'],
		['accounts', 'Rekening penerima'],
		['creditors', 'Pemberi utang lain']
	] as const;
	let view = $state<(typeof views)[number][0]>('owed');
</script>

<div>
	<h1 class="text-2xl font-extrabold">{t('nav.payables')}</h1>
	<p class="text-sm text-muted-foreground">
		Faktur pemasok tercatat sendiri saat barang diterima. Pinjaman dan beban lain dicatat di sini.
	</p>
</div>
<ViewSwitch {views} bind:value={view} label="Tampilan" />

{#if view === 'owed'}
	<Owed />
{:else if view === 'lodgings'}
	<Lodgings />
{:else if view === 'payments'}
	<Payments />
{:else if view === 'transfers'}
	<Transfers />
{:else if view === 'accounts'}
	<PayeeAccounts />
{:else}
	<Creditors />
{/if}
