<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Puts a text template of the facility into a field. Shows nothing while
     the facility has no template for it. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { Select } from '@rosela/ui';
	import { api } from '#lib/api.js';
	import { session } from '#lib/session.svelte.js';

	let {
		list,
		text,
		onpick,
		label = 'Pakai template'
	}: {
		list: string;
		/** What the field holds now; a template is added below it. */
		text: string;
		onpick: (text: string) => void;
		label?: string;
	} = $props();

	let templates = $state<Schemas['Phrase'][]>([]);
	let picked = $state('');

	$effect(() => {
		api
			.GET('/api/v1/facilities/{facility_id}/phrases', {
				params: { path: { facility_id: session.facilityId! }, query: { list } }
			})
			.then(({ data }) => (templates = data?.items ?? []));
	});

	function pick() {
		const found = templates.find((x) => x.id === picked);
		picked = '';
		if (found) onpick([text.trimEnd(), found.body ?? found.title].filter(Boolean).join('\n'));
	}
</script>

{#if templates.length > 0}
	<Select bind:value={picked} onchange={pick} aria-label={label} class="max-w-xs">
		<option value="">{label}</option>
		{#each templates as x (x.id)}<option value={x.id}>{x.title}</option>{/each}
	</Select>
{/if}
