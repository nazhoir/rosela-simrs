<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- The environmental laboratory: samples, customers, and what is tested
     against which limits. -->
<script lang="ts">
	import { t } from '@rosela/i18n';
	import ViewSwitch from '#lib/components/view-switch.svelte';
	import { session } from '#lib/session.svelte.js';
	import Customers from './customers.svelte';
	import Kinds from './kinds.svelte';
	import Parameters from './parameters.svelte';
	import Samples from './samples.svelte';

	const manages = session.can('envlab.sample.manage');
	const views = (
		[
			['samples', 'Sampel', true],
			['customers', 'Pelanggan', manages],
			['kinds', 'Jenis sampel dan baku mutu', manages],
			['parameters', 'Parameter uji', manages]
		] as const
	)
		.filter((v) => v[2])
		.map((v) => [v[0], v[1]] as const);
	let view = $state<(typeof views)[number][0]>('samples');
</script>

<div>
	<h1 class="text-2xl font-extrabold">{t('nav.environment_lab')}</h1>
	<p class="text-sm text-muted-foreground">
		Uji air, air limbah, udara, atau makanan untuk pelanggan, dari sampel masuk sampai sertifikat.
	</p>
</div>
{#if views.length > 1}<ViewSwitch {views} bind:value={view} label="Tampilan" />{/if}

{#if view === 'samples'}
	<Samples />
{:else if view === 'customers'}
	<Customers />
{:else if view === 'kinds'}
	<Kinds />
{:else}
	<Parameters />
{/if}
