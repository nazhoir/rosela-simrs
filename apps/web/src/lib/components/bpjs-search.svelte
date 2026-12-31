<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Finds a code in a reference of BPJS: a facility, a diagnosis of the
     back-referral programme or its medicine. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText } from '@rosela/i18n';
	import { Button, Field, Input } from '@rosela/ui';
	import { askTerms, type Query } from '#lib/bpjs.js';
	import type { Term } from '#lib/bpjs-terms.js';

	let {
		id,
		label,
		lookup,
		query = {},
		whole = false,
		onpick
	}: {
		id: string;
		label: string;
		lookup: Schemas['BpjsLookup'];
		/** What else the question needs. */
		query?: Query;
		/** The reference is short and comes whole: no keyword is needed. */
		whole?: boolean;
		onpick: (found: Term) => void;
	} = $props();
	let keyword = $state('');
	let found = $state<Term[] | null>(null);
	let failure = $state<string | undefined>();
	let busy = $state(false);

	async function search() {
		busy = true;
		const wanted = keyword.trim().toLowerCase();
		const { terms, error } = await askTerms(lookup, whole ? query : { ...query, keyword });
		busy = false;
		failure = error ? errorText(error) : undefined;
		found = (terms ?? [])
			.filter((x) => !whole || x.name.toLowerCase().includes(wanted) || x.code === keyword.trim())
			.slice(0, 20);
	}
</script>

<div class="grid gap-2">
	<div class="flex items-end gap-2">
		<Field {label} {id} error={failure}>
			<Input
				{id}
				bind:value={keyword}
				placeholder={whole ? 'Kosongkan untuk melihat semua' : 'Paling sedikit 3 huruf'}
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
			disabled={!whole && keyword.trim().length < 3}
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
							keyword = '';
						}}
					>
						<span class="font-mono text-xs">{x.code}</span>
						{x.name}
					</Button>
				</li>
			{:else}
				<li class="text-sm text-muted-foreground">Tidak ada yang cocok di BPJS.</li>
			{/each}
		</ul>
	{/if}
</div>
