<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- A search box with a short result list, for ICD codes and drugs. -->
<script lang="ts" generics="T">
	import type { Snippet } from 'svelte';
	import { Button, Input } from '@rosela/ui';

	let {
		id,
		label,
		placeholder = '',
		search,
		pick,
		item,
		key,
		inline = false
	}: {
		id: string;
		label: string;
		placeholder?: string;
		search: (q: string) => Promise<T[]>;
		pick: (value: T) => void;
		item: Snippet<[T]>;
		key: (value: T) => string;
		/** Lists the results below the box instead of over the page. */
		inline?: boolean;
	} = $props();

	let q = $state('');
	let results = $state<T[]>([]);
	/** A search has finished for the text in the box. */
	let searched = $state(false);
	let timer: ReturnType<typeof setTimeout> | undefined;

	function changed() {
		clearTimeout(timer);
		searched = false;
		const text = q.trim();
		if (text.length < 2) {
			results = [];
			return;
		}
		timer = setTimeout(async () => {
			const found = await search(text);
			// A slower answer to an earlier text must not replace this one.
			if (text !== q.trim()) return;
			results = found;
			searched = true;
		}, 250);
	}

	function choose(value: T) {
		pick(value);
		q = '';
		results = [];
		searched = false;
	}
</script>

<div class="relative grid gap-1.5">
	<label for={id} class="text-sm font-medium">{label}</label>
	<Input {id} bind:value={q} oninput={changed} {placeholder} autocomplete="off" />
	{#if results.length}
		<ul
			class="max-h-72 overflow-y-auto rounded-md border bg-card {inline
				? ''
				: 'absolute top-full right-0 left-0 z-20 mt-1 shadow-lg'}"
			role="listbox"
			aria-label={label}
		>
			{#each results as r (key(r))}
				<li>
					<Button
						variant="ghost"
						type="button"
						role="option"
						aria-selected="false"
						class="ROW rounded-none w-full px-3 py-2 text-left text-sm hover:bg-muted"
						onclick={() => choose(r)}
					>
						{@render item(r)}
					</Button>
				</li>
			{/each}
		</ul>
	{:else if searched}
		<p class="text-xs text-muted-foreground" role="status">Tidak ada hasil untuk “{q.trim()}”.</p>
	{/if}
</div>
