<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Finds a registered patient inside another form. The page keeps the
     query and the results, so they survive switching the form around. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText } from '@rosela/i18n';
	import { Button, Field, Input } from '@rosela/ui';
	import { api } from '#lib/api.js';
	import { sexShort } from '#lib/format.js';
	import { session } from '#lib/session.svelte.js';

	let {
		q = $bindable(),
		results = $bindable(),
		onpick,
		onerror
	}: {
		q: string;
		results: Schemas['PatientSummary'][];
		onpick: (patient: Schemas['PatientSummary']) => void;
		onerror: (message: string) => void;
	} = $props();

	async function search(e: Event) {
		e.preventDefault();
		const { data, error } = await api.GET('/api/v1/facilities/{facility_id}/patients', {
			params: { path: { facility_id: session.facilityId! }, query: { q } }
		});
		if (data) results = data.items;
		else onerror(errorText(error));
	}
</script>

<div class="flex flex-wrap items-end gap-2">
	<Field label="Nama, No. RM atau NIK" id="q">
		<Input id="q" bind:value={q} onkeydown={(e: KeyboardEvent) => e.key === 'Enter' && search(e)} />
	</Field>
	<Button size="sm" variant="outline" onclick={search}>Cari</Button>
</div>
<ul class="grid gap-1">
	{#each results as r (r.id)}
		<li>
			<Button
				variant="ghost"
				type="button"
				class="h-auto justify-stretch text-left font-normal whitespace-normal w-full rounded-md px-3 py-2 text-left text-sm hover:bg-muted"
				onclick={() => onpick(r)}
			>
				<strong>{r.full_name}</strong> · {r.mrn} · {sexShort(r.sex)}
			</Button>
		</li>
	{/each}
</ul>
