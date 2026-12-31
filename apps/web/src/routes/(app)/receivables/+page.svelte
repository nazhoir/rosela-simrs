<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- What patients, guarantors, BPJS and others owe, bills to guarantors,
     deposits, cashier shifts and the guarantors themselves. -->
<script lang="ts">
	import { t } from '@rosela/i18n';
	import ViewSwitch from '#lib/components/view-switch.svelte';
	import { session } from '#lib/session.svelte.js';
	import Bills from './bills.svelte';
	import Deposits from './deposits.svelte';
	import Guarantors from './guarantors.svelte';
	import Owed from './owed.svelte';
	import Shifts from './shifts.svelte';

	const canRead = session.can('billing.receivable.read');
	const canInvoice = session.can('billing.invoice.read');
	const views = (
		[
			['owed', 'Piutang', canRead],
			['bills', 'Tagihan ke penjamin', canRead],
			['deposits', 'Uang muka', canInvoice],
			['shifts', 'Shift kasir', canInvoice],
			['guarantors', 'Penjamin', true]
		] as const
	)
		.filter((v) => v[2])
		.map((v) => [v[0], v[1]] as const);
	let view = $state<(typeof views)[number][0]>(views[0]![0]);
</script>

<div class="print:hidden">
	<h1 class="text-2xl font-extrabold">{t('nav.receivables')}</h1>
	<p class="text-sm text-muted-foreground">
		Yang belum dibayar pasien, asuransi, perusahaan dan BPJS, sampai lunas.
	</p>
</div>
<div class="print:hidden"><ViewSwitch {views} bind:value={view} label="Tampilan" /></div>

{#if view === 'owed'}
	<Owed />
{:else if view === 'bills'}
	<Bills />
{:else if view === 'deposits'}
	<Deposits />
{:else if view === 'shifts'}
	<Shifts />
{:else}
	<Guarantors />
{/if}
