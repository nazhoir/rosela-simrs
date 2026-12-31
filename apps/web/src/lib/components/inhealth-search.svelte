<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Finds a polyclinic or a referring facility in the lists of Inhealth. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText } from '@rosela/i18n';
	import { Button, Field, Input } from '@rosela/ui';
	import { api } from '#lib/api.js';
	import { session } from '#lib/session.svelte.js';

	let {
		id,
		label,
		list,
		onpick
	}: {
		id: string;
		label: string;
		list: Schemas['InhealthList'];
		onpick: (found: Schemas['CodedName']) => void;
	} = $props();
	const facility_id = session.facilityId!;
	let words = $state('');
	let found = $state<Schemas['CodedName'][] | null>(null);
	let failure = $state<string | undefined>();
	let busy = $state(false);

	async function search() {
		busy = true;
		const { data, error } = await api.GET('/api/v1/facilities/{facility_id}/inhealth/lookup', {
			params: { path: { facility_id }, query: { list, q: words } }
		});
		busy = false;
		failure = error ? errorText(error) : undefined;
		found = data?.items ?? null;
	}
</script>

<div class="grid gap-2">
	<div class="flex items-end gap-2">
		<Field {label} {id} error={failure}>
			<Input
				{id}
				bind:value={words}
				onkeydown={(e) => {
					if (e.key !== 'Enter') return;
					e.preventDefault();
					void search();
				}}
			/>
		</Field>
		<Button
			variant="outline"
			loading={busy}
			disabled={!words.trim()}
			aria-label="Cari {label}"
			onclick={search}
		>
			Cari
		</Button>
	</div>
	{#if found}
		<ul class="grid max-h-48 gap-1 overflow-y-auto">
			{#each found as x (x.code)}
				<li>
					<Button
						variant="ghost"
						class="h-auto w-full justify-start text-left whitespace-normal"
						onclick={() => {
							onpick(x);
							found = null;
							words = '';
						}}
					>
						<span class="font-mono text-xs">{x.code}</span>
						{x.name}
					</Button>
				</li>
			{:else}
				<li class="text-sm text-muted-foreground">Tidak ada yang cocok di Inhealth.</li>
			{/each}
		</ul>
	{/if}
</div>
