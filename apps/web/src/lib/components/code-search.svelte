<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- A search box with a short result list, for ICD codes and drugs. -->
<script lang="ts" generics="T">
	import type { Snippet } from 'svelte';
	import { Input } from '@rosela/ui';

	let {
		id,
		label,
		placeholder = '',
		search,
		pick,
		item,
		key
	}: {
		id: string;
		label: string;
		placeholder?: string;
		search: (q: string) => Promise<T[]>;
		pick: (value: T) => void;
		item: Snippet<[T]>;
		key: (value: T) => string;
	} = $props();

	let q = $state('');
	let results = $state<T[]>([]);
	let timer: ReturnType<typeof setTimeout> | undefined;

	function changed() {
		clearTimeout(timer);
		const text = q.trim();
		if (text.length < 2) {
			results = [];
			return;
		}
		timer = setTimeout(async () => {
			results = await search(text);
		}, 250);
	}

	function choose(value: T) {
		pick(value);
		q = '';
		results = [];
	}
</script>

<div class="relative grid gap-1.5">
	<label for={id} class="text-sm font-medium">{label}</label>
	<Input {id} bind:value={q} oninput={changed} {placeholder} autocomplete="off" />
	{#if results.length}
		<ul
			class="absolute top-full right-0 left-0 z-20 mt-1 max-h-72 overflow-y-auto rounded-md border bg-card shadow-lg"
			role="listbox"
			aria-label={label}
		>
			{#each results as r (key(r))}
				<li>
					<button
						type="button"
						role="option"
						aria-selected="false"
						class="w-full px-3 py-2 text-left text-sm hover:bg-muted"
						onclick={() => choose(r)}
					>
						{@render item(r)}
					</button>
				</li>
			{/each}
		</ul>
	{/if}
</div>
