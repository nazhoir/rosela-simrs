<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Picks a code from a list of Sisrute: found by words, or from the whole
     list when it is short. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, t } from '@rosela/i18n';
	import { Button, Field, Input } from '@rosela/ui';
	import { api } from '#lib/api.js';
	import { session } from '#lib/session.svelte.js';

	let {
		list,
		value = $bindable(),
		optional = false,
		/** Asked for instead of typed words. */
		about
	}: {
		list: Schemas['SisruteList'];
		value?: Schemas['CodedName'] | null;
		optional?: boolean;
		about?: string;
	} = $props();
	// svelte-ignore state_referenced_locally
	const id = `sisrute-${list}`;
	const facility_id = session.facilityId!;
	const searched = $derived(list === 'facility' || list === 'diagnosis');
	const label = $derived(`${t(`sisrute.list.${list}`)}${optional ? ' (opsional)' : ''}`);
	let words = $state('');
	let found = $state<Schemas['CodedName'][] | null>(null);
	let failure = $state<string | undefined>();
	let busy = $state(false);

	async function search() {
		busy = true;
		const { data, error } = await api.GET('/api/v1/facilities/{facility_id}/sisrute/lists', {
			params: { path: { facility_id }, query: { list, q: about ?? words } }
		});
		busy = false;
		failure = error ? errorText(error) : undefined;
		found = data?.items ?? null;
	}
</script>

{#if value}
	<div class="grid content-start gap-1 text-sm">
		<span class="font-medium">{label}</span>
		<div class="flex items-center justify-between gap-2">
			<span>{value.name} <span class="font-mono text-xs">{value.code}</span></span>
			<Button size="sm" variant="ghost" aria-label="Ganti {label}" onclick={() => (value = null)}>
				Ganti
			</Button>
		</div>
	</div>
{:else}
	<div class="grid content-start gap-2">
		<div class="flex items-end gap-2">
			<Field {label} {id} error={failure}>
				<Input
					{id}
					bind:value={words}
					disabled={about !== undefined}
					placeholder={searched ? 'Paling sedikit 3 huruf' : 'Kosongkan untuk melihat semua'}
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
				disabled={searched && words.trim().length < 3}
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
								value = x;
								found = null;
							}}
						>
							<span class="font-mono text-xs">{x.code}</span>
							{x.name}
						</Button>
					</li>
				{:else}
					<li class="text-sm text-muted-foreground">Tidak ada yang cocok di Sisrute.</li>
				{/each}
			</ul>
		{/if}
	</div>
{/if}
